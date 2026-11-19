module spacetime::core::Replay

import salix::Core;
import List;
import Map;
import util::Maybe;

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::core::Exception;

@synopsis{Run DSL code in a replay: returns the messages it sends, and drops its other commands (a draft is never executed).}
tuple[list[Msg] sent, &T val] replaying(&T() block){
  tuple[list[Cmd] cmds, &T val] r = execute(block);
  return <[ applyMaps(c.handle, decode(c.handle, #Msg)) | Cmd c <- r.cmds, c.name == "send" ], r.val>;
}

&RTS migrateState(DSLContract[&RTS,&Code] c, Trace[&RTS,Msg,&Code] t, int at, &Code oldCode, &Code newCode) = c.migrateModel(oldCode, newCode, t.states[at].rts);

bool isSafePoint(DSLContract[&RTS,&Code] c, RState[&RTS,&Code] s) = c.safePoint(s.code, s.rts);

@synopsis{The nearest safe point at or before `i`, where a draft for an edit on `i` starts.}
@description{
  Goes back across inline migrations but not across a branch edge: the draft would then
  start on another branch and not replay up to `i`. Throws `NoSafePoint` if there is none.
}
int safeBase(DSLContract[&RTS,&Code] c, Trace[&RTS,Msg,&Code] t, int i){
  while(!isSafePoint(c, t.states[i])){
    if(i == 0 || any(<_, ModelStep[Msg,&Code] step, i> <- t.graph, isBranchEdge(step))){
      throw NoSafePoint();
    }
    i = parentOf(t, i);
  }
  return i;
}

@synopsis{Replay `base`'s future under `newCode`, as an uncommitted branch.}
@description{
  The replay runs on a copy of the trace whose head is moved to `base`. Ids are taken
  from the trace's `fresh` counter in replay order, so a rebuild after another keystroke
  gets the same ids.

  Only messages from outside are migrated (`migrateMsg`) and replayed. Messages the
  program sent itself are not: the new code sends its own, and they run at once, first
  in first out, before the next message from outside. Inline migrations along the
  branch are dropped, since `newCode` replaces them.

  Alignment: the states reached by a migrated message are aligned with the old
  message's state; the states reached by sent messages are paired in order with the
  old ones of the same turn.
}
Draft[&RTS,Msg,&Code] buildDraft(DSLContract[&RTS,&Code] c, Trace[&RTS,Msg,&Code] trace, int base, &Code newCode){
  Trace[&RTS,Msg,&Code] t = moveHead(trace, base);
  &Code oldCode = headCode(t);

  list[int] oldIds = branchFrom(t, base);
  lrel[int from, Msg event, &Code code, int to, bool sent] oldEvents = branchFutureEvents(t, base);
  try{
    <sentByMigration, migrated> = replaying(&RTS() { return migrateState(c, t, base, oldCode, newCode); });
    int id = trace.fresh;
    Trace[&RTS,Msg,&Code] frag = addStepAs(t, id, migration(oldCode, newCode), migrated, newCode);
    list[int] newIds = [id];

    map[Msg, Maybe[list[Msg]]] msgEditScript = ();
    rel[int,int] stateConstruct = {};
    // to run: the message, the label of its step, whether the program sent it, the old state it stands for
    list[tuple[Msg msg, Msg label, bool sent, int old]] queue = [ <x, x, true, -1> | Msg x <- sentByMigration ];
    list[int] unpaired = []; // new states reached by sent messages of this turn, no counterpart yet
    int k = 0;
    while(queue != [] || k < size(oldEvents)){
      if(queue == []){
        <from, e, eCode, to, wasSent> = oldEvents[k];
        k += 1;
        if(wasSent){
          if(unpaired != []){
            stateConstruct += {<to, unpaired[0]>};
            unpaired = unpaired[1..];
          }
        } else {
          list[Msg] newMsgFromE = c.migrateMsg(eCode, newCode, rtsAt(t, from), headRTS(frag), e);
          msgEditScript[e] = just(newMsgFromE);
          queue = [ <x, e, false, to> | Msg x <- newMsgFromE ];
          unpaired = [];
        }
        continue;
      }
      <subE, label, isSent, old> = queue[0];
      queue = queue[1..];
      id = id + 1;
      <sends, stepped> = replaying(&RTS() { return c.update(subE, newCode, headRTS(frag)); });
      frag = addStepAs(frag, id, modelInteraction(label, newCode, sent = isSent), stepped, newCode);
      newIds = newIds + [id];
      if(isSent){
        unpaired += [id];
      } else {
        stateConstruct += {<old, id>};
      }
      queue += [ <x, x, true, -1> | Msg x <- sends ];
    }
    rel[int,int] finalAlign = c.align(t,frag,oldIds,newIds,stateConstruct,msgEditScript);
    frag = setAlignment(frag, finalAlign);

    set[int] fresh = domain(frag.states) - domain(trace.states);
    return draft(base, newCode,
                  { <f, l, to> | <int f, ModelStep[Msg,&Code] l, int to> <- frag.graph, to in fresh },
                  ( i: frag.states[i] | int i <- fresh ),
                  frag.head);
  } catch: throw ModelMigrationFail(); // TODO: let the migration throw ModelMigrationFail itself
}
