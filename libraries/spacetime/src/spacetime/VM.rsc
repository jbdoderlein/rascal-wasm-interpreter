module spacetime::VM

import salix::Core;

import IO;
import String;
import List;
import util::Maybe;
import analysis::graphs::LabeledGraph;
import ParseTree;
import ValueIO;

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::core::Replay;
import spacetime::core::Exception;
import spacetime::view::Step;
import spacetime::view::TraceCache;

data STModel[&RTS,&Code] = stmodel(
  Trace[&RTS,Msg,&Code] trace,
  DSLContract[&RTS, &Code] dslContract,
  bool paused,
  Maybe[Draft[&RTS,Msg,&Code]] draft,
  int selected, // the state shown; the program runs at `trace.head`
  list[str] status,
  Maybe[&Code] pendingCode, // a code edit at the head, waiting for a safe point (see applyPending)
  set[StepId] expanded, // the steps opened in the trace view
  bool autoDraft, // false: a code edit waits for `runMigration()`
  Maybe[tuple[int at, &Code code]] unapplied, // without autoDraft: the edit made on state `at`
  Maybe[tuple[int at, str source]] stateSource, // the model being typed for state `at`
  bool stateEditor,
  // the image settings should be keyword fields, but a vallang bug prevents it
  loc imageDir,
  str imageName,
  str imageToLoad,
  TraceCache[&RTS,Msg,&Code] cache
);

@synopsis{A saved session: the model without the contract (functions cannot be serialized) and the image settings.}
data Image[&RTS,&Code] = image(
  Trace[&RTS,Msg,&Code] trace,
  Maybe[Draft[&RTS,Msg,&Code]] draft,
  int selected,
  bool paused
);

// sourceEdit and codeEdit are in core::Contract
// subMessage: from outside the running program (the user, a subscription)
// selfMessage: sent by the program itself (a `send` command of its init, update or migration)
// snapshotMessage: from the view of a past state; it reaches no program
data Msg = selectState(str n)
         | pause() | subMessage(Msg msg) | selfMessage(Msg msg)
         | snapshotMessage(Msg msg)
         | goLive() | resumeHere()
         | commitDraft() | discardDraft() | discardBranch(str n)
         | setImageName(str name) | saveImage() | selectImage(str name) | loadImage()
         | stepIn() | stepOut() | stepPrev() | stepNext()
         | runMigration()
         | toggleStateEditor() | stateSourceEdit(str source) | setState(str source);

@synopsis{The commands the running program sent during the current STUpdate, sent to salix at its end.}
@description{
  DSL code runs in salix's `execute`, which starts with an empty command list, so the
  commands cannot wait in salix's list. A Spacetime inside Spacetime nests STUpdates:
  each one saves and restores the outer list.
}
private list[Cmd] outgoing = [];

@synopsis{Run `block` with its commands mapped to `selfMessage`, even if it throws.}
@description{
  salix's `mapCmds` pushes the mapper on a global stack and pops it after the block,
  without `finally`: if the block throws, `selfMessage` stays on the stack and wraps
  every handler encoded afterwards (view events, subscriptions). So the exception is
  caught inside the mapped block and rethrown once the mapper is popped.
}
&T asSelf(&T() block){
  value err = 0;
  Maybe[&T] r = mapCmds(Msg::selfMessage, Maybe[&T]() {
    try {
      return just(block());
    } catch value e: {
      err = e;
      return nothing();
    }
  });
  if(just(&T v) := r){
    return v;
  }
  throw err;
}

@synopsis{Run DSL code at the head: what it sends comes back as `selfMessage`.}
&T atHead(&T() block){
  tuple[list[Cmd] cmds, &T val] r = execute(&T() { return asSelf(block); });
  outgoing += r.cmds;
  return r.val;
}

@synopsis{Any state by id, committed or draft.}
RState[&RTS,&Code] stateAt(STModel[&RTS,&Code] m, int i){
  if(i in m.trace.states){
    return m.trace.states[i];
  }
  if(just(Draft[&RTS,Msg,&Code] d) := m.draft, i in d.states){
    return d.states[i];
  }
  throw "No state <i>";
}

RState[&RTS,&Code] selectedState(STModel[&RTS,&Code] m) = stateAt(m, m.selected);

bool isLive(STModel[&RTS,&Code] m) = m.selected == m.trace.head;

@synopsis{Whether the selection is the draft state aligned with the head.}
bool onLiveCounterpart(STModel[&RTS,&Code] m)
  = m.selected in draftAlignedWith(m.draft, m.trace.head);

@synopsis{Whether messages from the shown state reach the program: on the head, or on its draft counterpart (they then run at the head and the draft follows).}
bool acceptsInput(STModel[&RTS,&Code] m) = isLive(m) || onLiveCounterpart(m);

@synopsis{The committed trace plus the draft, if any.}
tuple[LGraph[int, ModelStep[Msg,&Code]] graph, map[int, RState[&RTS,&Code]] states] shownTrace(STModel[&RTS,&Code] m){
  LGraph[int, ModelStep[Msg,&Code]] g = m.trace.graph;
  map[int, RState[&RTS,&Code]] ss = m.trace.states;
  if(just(Draft[&RTS,Msg,&Code] d) := m.draft){
    g = g + d.graph;
    ss = ss + d.states;
  }
  return <g, ss>;
}

tuple[StepInfo info, StepLayout drawn] stepsOf(STModel[&RTS,&Code] m){
  TraceCache[&RTS,Msg,&Code] c = currentCache(m);
  return <stepInfo(c.stacks), stepLayout(c.shownAs, c.groupLast, c.boxes, c.boxOf)>;
}

TraceCache[&RTS,Msg,&Code] currentCache(STModel[&RTS,&Code] m){
  <g, ss> = shownTrace(m);
  DSLContract[&RTS,&Code] c = m.dslContract;
  int nest(Msg msg, &Code code, &RTS rts){
    NestedWord w = c.nesting(msg, code, rts);
    if(w == open()){
      return 1;
    }
    if(w == close()){
      return -1;
    }
    return 0;
  }
  return refresh(m.cache, g, ss, draftNodes(m.draft), m.expanded, m.trace.fresh, nest, c.safePoint);
}

@synopsis{The code in the editor: the unapplied or pending edit if there is one, else the selected state's code.}
&Code shownCode(STModel[&RTS,&Code] m){
  if(just(<int at, &Code edited>) := m.unapplied, at == m.selected){
    return edited;
  }
  if(isLive(m), just(&Code pending) := m.pendingCode){
    return pending;
  }
  return selectedState(m).code;
}

@synopsis{Migrate the head to the pending code, if the state the migration starts from is a safe point.}
@description{
  Called on every edit and after every step at the head. Consecutive edits migrate
  from the state before the previous edit (see `inlineMigrationBase`), so that is the
  state checked.
}
STModel[&RTS,&Code] applyPending(STModel[&RTS,&Code] m){
  if(just(&Code newCode) := m.pendingCode){
    RState[&RTS,&Code] from = m.trace.states[inlineMigrationBase(m.trace)];
    if(m.dslContract.safePoint(from.code, from.rts)){
      bool live = isLive(m);
      try {
        Trace[&RTS,Msg,&Code] t = m.trace;
        DSLContract[&RTS,&Code] c = m.dslContract;
        m.trace = inlineMigrate(t, newCode, &RTS(int at, &Code oldCode, &Code newCode2) {
          return atHead(&RTS() { return migrateState(c, t, at, oldCode, newCode2); });
        });
        m.draft = nothing();
        if(live){
          m.selected = m.trace.head;
        }
      } catch ModelMigrationFail(): m.status = ["migration"];
      m.pendingCode = nothing();
    }
  }
  return m;
}

@synopsis{Where an edit on `sel` applies: `sel` itself or, for a folded step, the state before the step, so the whole step is replayed.}
int editStart(STModel[&RTS,&Code] m, int sel){
  <_, l> = stepsOf(m);
  int d = l.shownAs[sel] ? sel;
  if(d in l.group, l.group[d].id.at in m.trace.states){
    return parentOf(m.trace, l.group[d].id.at);
  }
  return sel;
}

bool isSafe(STModel[&RTS,&Code] m, RState[&RTS,&Code] s) = isSafePoint(m.dslContract, s);

@synopsis{Run one message at the head, keeping the selection and the draft in step.}
@description{
  A selection on the head follows it. The new step takes the trace's `fresh` id, where
  the draft's ids start, so the draft is renumbered, or rebuilt if the step extends
  the branch it replays. A selection inside the draft keeps its position; one on the
  head's counterpart moves to the new head's counterpart.
}
STModel[&RTS,&Code] stepHead(STModel[&RTS,&Code] m, Msg s, bool sent = false){
  Trace[&RTS,Msg,&Code] before = m.trace;
  bool followCounterpart = onLiveCounterpart(m);
  RState[&RTS,&Code] here = before.states[before.head];
  &RTS next = atHead(&RTS() {
    return m.dslContract.update(s, here.code, here.rts);
  });
  Trace[&RTS,Msg,&Code] after = addStep(before, modelInteraction(s, here.code, sent = sent), next, here.code);

  int sel = m.selected == before.head ? after.head : m.selected;
  Maybe[tuple[int at, &Code code]] unapplied = m.unapplied;
  if(just(<int at, &Code edited>) := m.unapplied, at == before.head){
    unapplied = just(<after.head, edited>);
  }
  Maybe[Draft[&RTS,Msg,&Code]] md = m.draft;
  if(just(Draft[&RTS,Msg,&Code] d) := m.draft){
    int delta = after.fresh - draftStart(d);
    Draft[&RTS,Msg,&Code] nd = branchFrom(before, d.base) != branchFrom(after, d.base)
          ? buildDraft(m.dslContract, after, d.base, d.code)
          : shiftDraft(d, delta);
    md = just(nd);
    if(m.selected in d.states){
      sel = (m.selected + delta) in nd.states ? m.selected + delta : nd.leaf;
    }
    if(just(<int at, &Code edited>) := m.unapplied, at in d.states){
      unapplied = (at + delta) in nd.states ? just(<at + delta, edited>) : nothing();
    }
    if(followCounterpart, {int counterpart, *_} := draftAlignedWith(md, after.head)){
      sel = counterpart;
    }
  }
  m.trace = after;
  m.draft = md;
  m.selected = sel;
  m.unapplied = unapplied;
  m.status = [];
  return m;
}

@synopsis{Apply a code edit made on the selected state.}
@description{
  On the head, the program is migrated now or at its next safe point (see
  `applyPending`); on any other state, the edit starts a draft from a safe point.
}
STModel[&RTS,&Code] applyEdit(STModel[&RTS,&Code] m, &Code newCode){
  try {
    int sel = m.selected;
    if(sel == m.trace.head){
      m.pendingCode = newCode == headCode(m.trace) ? nothing() : just(newCode);
      m = applyPending(m);
    } else {
      bool sameDraft = false;
      int base = 0;
      if(just(Draft[&RTS,Msg,&Code] old) := m.draft, sel in old.states){
        sameDraft = true;
        base = old.base;
      } else {
        base = safeBase(m.dslContract, m.trace, editStart(m, sel));
        sameDraft = just(Draft[&RTS,Msg,&Code] old) := m.draft && old.base == base;
      }
      Draft[&RTS,Msg,&Code] d = buildDraft(m.dslContract, m.trace, base, newCode);

      // a new draft shows its leaf; a rebuilt one keeps the selection if it still exists
      int newSel = sameDraft && sel in d.states ? sel : d.leaf;

      m.paused = true;
      m.draft = just(d);
      m.selected = newSel;
    }
  }
  catch ModelMigrationFail(): m.status = ["migration"];
  catch NoSafePoint(): m.status = ["unsafe"];
  return m;
}

@synopsis{Parse an edit of `region` of the shown code, and apply it (or keep it, without autoDraft).}
STModel[&RTS,&Code] editSource(STModel[&RTS,&Code] m, str region, str source){
  try{
    &Code newCode = m.dslContract.parseRegion(shownCode(m), region, source);
    if(!m.dslContract.typeCheck(newCode)){
      throw TypeCheckFail("The program does not typecheck");
    }
    m.status = [];
    if(m.autoDraft){
      m = applyEdit(m, newCode);
    } else {
      m.unapplied = just(<m.selected, newCode>);
    }
  }
  catch ParseError(loc _): m.status = ["parse"];
  catch TypeCheckFail(str _): m.status = ["typecheck"];
  catch x: throw "Unexpected error in code change: <x>";
  return m;
}

@synopsis{Replace the model of the selected state by `source` (rule SetState).}
@description{
  Pauses the program. Refused on a draft state, while a draft is open (the new state
  would take the id where the draft's ids start), on a state that is not a safe point,
  or if `source` is not a model. The head and the selection move to the new state.
}
STModel[&RTS,&Code] editState(STModel[&RTS,&Code] m, str source){
  m.paused = true;
  if(just(_) := m.draft || m.selected notin m.trace.states){
    m.status = ["draft"];
    return m;
  }
  RState[&RTS,&Code] st = m.trace.states[m.selected];
  if(!isSafe(m, st)){
    m.status = ["unsafe state"];
    return m;
  }
  value v = 0;
  try {
    v = readTextValueString(m.dslContract.modelType, source);
  } catch: {
    m.status = ["state parse"];
    return m;
  }
  if(&RTS newModel := v){
    int oldHead = m.trace.head;
    m.trace = addStateEdit(m.trace, m.selected, newModel);
    if(parentOf(m.trace, m.trace.head) != oldHead){
      m.pendingCode = nothing(); // the pending edit was for the old head
    }
    m.selected = m.trace.head;
    m.stateSource = nothing();
    m.status = [];
  } else {
    m.status = ["invalid state"];
  }
  return m;
}

STModel[&RTS,&Code] STUpdate(Msg msg, STModel[&RTS,&Code] m) {
  // see `outgoing`: save the outer STUpdate's commands
  list[Cmd] outer = outgoing;
  outgoing = [];
  switch (msg) {
    // Selecting never moves the head, commits or discards
    case selectState(str n): {
      int i = toInt(n);
      if(i in m.trace.states || i in draftNodes(m.draft)){
        m.selected = i;
      }
    }
    case goLive():
      m.selected = m.trace.head;
    // The only way to move the head, and only to a committed state
    case resumeHere(): {
      if(m.selected in m.trace.states){
        m.trace = moveHead(m.trace, m.selected);
        m.pendingCode = nothing(); // the pending edit was for the old head
      }
    }
    case edit:sourceEdit(str source):
      m = editSource(m, edit.region, source);
    case runMigration(): {
      if(just(<int at, &Code newCode>) := m.unapplied){
        m.unapplied = nothing();
        if(at in m.trace.states || at in draftNodes(m.draft)){
          m.selected = at;
          m.status = [];
          m = applyEdit(m, newCode);
        }
      }
    }
    case toggleStateEditor():
      m.stateEditor = !m.stateEditor;
    case stateSourceEdit(str source): {
      m.stateSource = just(<m.selected, source>);
      m.status -= ["draft", "unsafe state", "state parse", "invalid state"];
    }
    case setState(str source):
      m = editState(m, source);
    case commitDraft(): {
      if(just(Draft[&RTS,Msg,&Code] d) := m.draft){
        m.trace = mergeDraft(m.trace, d);
        m.draft = nothing();
      }
    }
    case discardDraft(): {
      if(just(Draft[&RTS,Msg,&Code] d) := m.draft){
        int sel = m.selected in d.states ? d.base : m.selected;
        m.draft = nothing();
        m.selected = sel;
      }
    }
    case discardBranch(str n): {
      int doomed = toInt(n);
      Trace[&RTS,Msg,&Code] pruned = dropBranch(m.trace, doomed);
      // a draft rooted in the removed branch would commit dangling edges
      Maybe[Draft[&RTS,Msg,&Code]] kept = m.draft;
      if(just(Draft[&RTS,Msg,&Code] d) := m.draft, d.base notin pruned.states){
        kept = nothing();
      }
      int sel = m.selected in pruned.states || m.selected in draftNodes(kept)
                  ? m.selected
                  : parentOf(m.trace, doomed);
      m.trace = pruned;
      m.draft = kept;
      m.selected = sel;
    }
    // Messages of the program run at the head whatever is selected, and are dropped
    // while paused. A code edit from the view edits the selected state's code instead.
    case subMessage(Msg s): {
      if(codeEdit(str region, str source) := s){
        m = editSource(m, region, source);
      } else if(!m.paused){
        m = applyPending(stepHead(m, s));
      }
    }
    // recorded as sent, so a replay does not run it again (the replayed program sends it)
    case selfMessage(Msg s): {
      if(codeEdit(str region, str source) := s){
        m = editSource(m, region, source);
      } else if(!m.paused){
        m = applyPending(stepHead(m, s, sent = true));
      }
    }
    case snapshotMessage(Msg s): {
      if(codeEdit(str region, str source) := s){
        m = editSource(m, region, source);
      }
    }
    // Step navigation changes the view and the selection, never the trace.
    // In and out also open/fold the aligned steps, so a draft and the branch it
    // replays are shown at the same level.
    case stepIn(): {
      <st, l> = stepsOf(m);
      int d = l.shownAs[m.selected] ? m.selected;
      if(d in l.group){
        StepId s = l.group[d].id;
        m.expanded = m.expanded + {s} + alignedSteps(st, shownTrace(m).states, s);
        <_, l2> = stepsOf(m);
        m.selected = l2.shownAs[s.at] ? m.selected;
      }
    }
    case stepOut(): {
      <st, _> = stepsOf(m);
      list[OpenStep] open = expandedSteps(st.stacks[m.selected] ? [], m.expanded);
      if(open != []){
        StepId s = open[-1].id;
        m.expanded = m.expanded - {s} - alignedSteps(st, shownTrace(m).states, s);
        <_, l2> = stepsOf(m);
        m.selected = l2.shownAs[m.selected] ? m.selected;
      }
    }
    case stepPrev(): {
      <_, l> = stepsOf(m);
      if(m.selected in l.shownAs){
        m.selected = stepAlong(shownTrace(m).graph, l, m.selected, false);
      }
    }
    case stepNext(): {
      <_, l> = stepsOf(m);
      if(m.selected in l.shownAs){
        m.selected = stepAlong(shownTrace(m).graph, l, m.selected, true);
      }
    }
    case pause(): m.paused = !m.paused;
    case setImageName(str name): m.imageName = name;
    case saveImage(): {
      m.status -= ["save"];
      try {
        if(!exists(m.imageDir)){
          mkDirectory(m.imageDir);
        }
        writeBinaryValueFile(m.imageDir + m.imageName, image(m.trace, m.draft, m.selected, m.paused));
      }
      catch e: {
        println("Could not save image <m.imageDir + m.imageName>: <e>");
        m.status += ["save"];
      }
    }
    case selectImage(str name): m.imageToLoad = name;
    case loadImage(): {
      m.status -= ["load"];
      if(m.imageToLoad != ""){
        try {
          if(image(t, d, int sel, bool p) := readBinaryValueFile(#value, m.imageDir + m.imageToLoad)){
            m.trace = t;
            m.draft = d;
            m.selected = sel;
            m.paused = p;
            m.pendingCode = nothing();
            m.expanded = {};
            m.unapplied = nothing();
            m.stateSource = nothing();
          } else {
            throw "not a session image";
          }
        }
        catch e: {
          println("Could not load image <m.imageDir + m.imageToLoad>: <e>");
          m.status += ["load"];
        }
      }
    }
  }
  m.cache = currentCache(m);
  // Send this update's commands. salix's list still holds what the last `execute`
  // collected (it is emptied before, not after): empty it first, or they are sent twice.
  list[Cmd] mine = outgoing;
  outgoing = outer;
  execute(int() { return 0; });
  for(Cmd c <- mine){
    do(c);
  }
  return m;
}

STModel[&RTS,&Code]() wrapModel(
  &Code initCode,
  DSLContract[&RTS, &Code] dslContract,
  loc imageDir = |cwd:///images/|,
  bool autoDraft = true)
  = STModel[&RTS,&Code]() {
      &RTS() boundInit = &RTS(){return dslContract.init(initCode);};
      // what init sends (e.g. small-step QL's startForm) is sent by the program itself
      &RTS m = asSelf(boundInit);
      STModel[&RTS,&Code] st = stmodel(initTrace(#Msg, m, initCode), dslContract, false, nothing(), 0, [], nothing(), {},
                     autoDraft, nothing(), nothing(), false,
                     imageDir, "session.img", "", noCache());
      st.cache = currentCache(st);
      return st;
    };
