module spacetime::core::Trace

import spacetime::core::Exception;

import analysis::graphs::Graph;
import analysis::graphs::LabeledGraph;
import Map;
import Set;
import List;
import util::Maybe;

@synopsis{A state: the runtime state, the code it ran under, and the state of an earlier branch it is aligned with.}
data RState[&RTS,&Code] = rstate(&RTS rts, &Code code, Maybe[int] align = nothing());

@synopsis{A step of the trace: a message, a code migration, or a state edit (the user replaced the model).}
@description{
  `sent`: the program sent the message itself. A replay does not run it again; the
  replayed program sends it (see buildDraft in core::Replay).

  `inline`: the migration or state edit was made at the leaf of the head's branch, so
  it continues the branch instead of starting a new one.

  A state edit is not a `migration(c, c)`, so that `inlineMigrate` never merges a code
  edit into it.
}
data ModelStep[&IO,&Code] = modelInteraction(&IO interaction, &Code code, bool sent = false)
                          | migration(&Code oldCode, &Code newCode, bool inline = false)
                          | stateEdit(&Code code, bool inline = false);

bool isBranchMigration(ModelStep[&IO,&Code] s) = migration(_,_) := s && !s.inline;

bool isInlineMigration(ModelStep[&IO,&Code] s) = migration(_,_) := s && s.inline;

bool isBranchStateEdit(ModelStep[&IO,&Code] s) = stateEdit(_) := s && !s.inline;

bool isInlineStateEdit(ModelStep[&IO,&Code] s) = stateEdit(_) := s && s.inline;

bool isBranchEdge(ModelStep[&IO,&Code] s) = isBranchMigration(s) || isBranchStateEdit(s);

@synopsis{An execution trace: a tree of states with int ids.}
@description{
  `head` is where the program runs; new steps are added after it. `fresh` is the next
  unused id. (An ADT rather than an alias, because of a vallang bug in `expandAliases`.)
}
data Trace[&RTS,&IO,&Code] = trace(
    LGraph[int, ModelStep[&IO,&Code]] graph,
    map[int, RState[&RTS,&Code]] states,
    int head,
    int fresh);

@synopsis{An uncommitted branch from `base`: the branch replayed under `code`.}
@description{
  A draft is never executed. It is rebuilt when the code is edited and when the branch
  it replays grows. Its ids start at the trace's `fresh` counter, so a rebuild gives
  the same ids; only a commit advances the counter.
}
data Draft[&RTS,&IO,&Code]
  = draft(int base, &Code code,
          LGraph[int, ModelStep[&IO,&Code]] graph,
          map[int, RState[&RTS,&Code]] states,
          int leaf);


Trace[&RTS,&IO,&Code] initTrace(type[&IO] _, &RTS initModel, &Code initCode)
    = trace({}, (0: rstate(initModel, initCode)), 0, 1);

&RTS headRTS(Trace[&RTS,&IO,&Code] t) = t.states[t.head].rts;

&RTS rtsAt(Trace[&RTS,&IO,&Code] t, int id) = t.states[id].rts;

&Code headCode(Trace[&RTS,&IO,&Code] t) = t.states[t.head].code;

bool isLeaf(Trace[&RTS,&IO,&Code] t, int id) = t.graph[id] == {};

Trace[&RTS,&IO,&Code] moveHead(Trace[&RTS,&IO,&Code] t, int i)
    = i in t.states ? t[head = i] : t;

@synopsis{The states following `from` on its branch, up to its leaf.}
@description{
  The branch replayed by a draft. It goes on across inline steps, but not across a
  branch edge. Where a state has several successors, it takes the oldest (lowest id).
}
list[int] branchFuture(Trace[&RTS,&IO,&Code] t, int from){
    // the successors of each state, in one pass over the graph: a pattern on `t.graph`
    // with a bound state still scans all of it, so a lookup per state is quadratic
    map[int, int] next = ();
    for(<int p, ModelStep[&IO,&Code] s, int n> <- t.graph, !isBranchEdge(s)){
        next[p] = p in next ? min(next[p], n) : n;
    }
    list[int] l = [];
    int cur = from;
    while(cur in next){
        cur = next[cur];
        l += [cur];
    }
    return l;
}

@synopsis{The messages along ((branchFuture)), without the inline migrations and state edits.}
lrel[int from, &IO event, &Code code, int to, bool sent] branchFutureEvents(Trace[&RTS,&IO,&Code] t, int from){
    // the interactions reaching each state, in one pass (see branchFuture)
    map[int, lrel[int, &IO, &Code, bool]] into = ();
    for(<int p, ModelStep[&IO,&Code] s:modelInteraction(&IO e, &Code c), int n> <- t.graph){
        into[n] = (into[n] ? []) + [<p, e, c, s.sent>];
    }
    lrel[int from, &IO event, &Code code, int to, bool sent] l = [];
    int prev = from;
    for(int next <- branchFuture(t, from)){
        for(<prev, &IO e, &Code c, bool sent> <- (into[next] ? [])){
            l += [<prev, e, c, next, sent>];
        }
        prev = next;
    }
    return l;
}

list[int] branchFrom(Trace[&RTS,&IO,&Code] t, int from)
    = [from] + branchFuture(t, from);

@synopsis{The messages from the root to `to`, oldest first.}
list[&IO] eventsTo(Trace[&RTS,&IO,&Code] t, int to){
    list[&IO] l = [];
    int cur = to;
    while(<int p, ModelStep[&IO,&Code] step, cur> <- t.graph){
        if(modelInteraction(&IO e, _) := step){
            l = [e] + l;
        }
        cur = p;
    }
    return l;
}

@synopsis{Add a step from `head` to a new state with id `id`, which becomes the head.}
Trace[&RTS,&IO,&Code] addStepAs(Trace[&RTS,&IO,&Code] t, int id,
                                ModelStep[&IO,&Code] step, &RTS newState, &Code newCode){
    // a branch edge's state is aligned with the state it starts from
    RState[&RTS,&Code] s = isBranchEdge(step)
        ? rstate(newState, newCode, align = just(t.head))
        : rstate(newState, newCode);
    return trace(t.graph + {<t.head, step, id>},
                 t.states + (id: s),
                 id,
                 t.fresh > id ? t.fresh : id + 1);
}

Trace[&RTS,&IO,&Code] addStep(Trace[&RTS,&IO,&Code] t, ModelStep[&IO,&Code] step,
                              &RTS newState, &Code newCode)
    = addStepAs(t, t.fresh, step, newState, newCode);

@synopsis{Migrate the head to `newCode`, as an inline step.}
@description{
  If the head is itself a leaf inline migration (an edit being typed), it is replaced
  instead of adding a step, or removed if `newCode` reverts it.
}
Trace[&RTS,&IO,&Code] inlineMigrate(Trace[&RTS,&IO,&Code] t, &Code newCode,
                                    &RTS(int, &Code, &Code) migrateState){
    int cur = t.head;
    for(<int p, ModelStep[&IO,&Code] step, cur> <- t.graph, isInlineMigration(step), isLeaf(t, cur)){
        &Code before = step.oldCode;
        if(newCode == before){
            return dropBranch(t, cur);
        }
        try {
            &RTS migrated = migrateState(p, before, newCode);
            // typed local: the bare constructor would be ModelStep[void,&Code], which trace(...) rejects
            ModelStep[&IO,&Code] replaced = migration(before, newCode, inline = true);
            return trace(t.graph - {<p, step, cur>} + {<p, replaced, cur>},
                        t.states + (cur: rstate(migrated, newCode)),
                        cur,
                        t.fresh);
        } catch: throw ModelMigrationFail();
    }
    &Code oldCode = headCode(t);
    return addStep(t, migration(oldCode, newCode, inline = true),
                   migrateState(t.head, oldCode, newCode), newCode);
}

@synopsis{Add a state edit after `at`: inline at the leaf of the head's branch, a new branch elsewhere. The head moves to it.}
Trace[&RTS,&IO,&Code] addStateEdit(Trace[&RTS,&IO,&Code] t, int at, &RTS newModel){
    &Code code = t.states[at].code;
    bool inline = at == t.head && isLeaf(t, at);
    // typed local: the bare constructor would be ModelStep[void,&Code]
    ModelStep[&IO,&Code] step = stateEdit(code, inline = inline);
    return addStep(moveHead(t, at), step, newModel, code);
}

@synopsis{The state `inlineMigrate` migrates from: the head, or its parent if the head is a leaf inline migration.}
int inlineMigrationBase(Trace[&RTS,&IO,&Code] t){
    int cur = t.head;
    for(<int p, ModelStep[&IO,&Code] step, cur> <- t.graph, isInlineMigration(step), isLeaf(t, cur)){
        return p;
    }
    return cur;
}

Trace[&RTS,&IO,&Code] setAlignment(Trace[&RTS,&IO,&Code] t, rel[int,int] alignment){
    map[int, RState[&RTS,&Code]] ss = t.states;
    for(<int oldId, int newId> <- alignment, newId in ss){
        ss[newId] = ss[newId][align = just(oldId)];
    }
    return t[states = ss];
}

// 0 for the root
int parentOf(Trace[&RTS,&IO,&Code] t, int id){
    for(<int p, _, id> <- t.graph){
        return p;
    }
    return 0;
}

@synopsis{Remove a state and its subtree. The head falls back to the parent if it was inside; alignments into it are cleared.}
Trace[&RTS,&IO,&Code] dropBranch(Trace[&RTS,&IO,&Code] t, int id){
    if(id == 0 || id notin t.states){
        return t;
    }
    set[int] doomed = {id} + reach(t.graph<from,to>, {id});
    int fallback = parentOf(t, id);

    LGraph[int, ModelStep[&IO,&Code]] g =
        { <f, l, to> | <int f, ModelStep[&IO,&Code] l, int to> <- t.graph,
                       f notin doomed, to notin doomed };

    map[int, RState[&RTS,&Code]] ss = ();
    for(int i <- t.states, i notin doomed){
        RState[&RTS,&Code] s = t.states[i];
        if(just(int j) := s.align, j in doomed){
            s = s[align = nothing()];
        }
        ss[i] = s;
    }

    return trace(g, ss, t.head in doomed ? fallback : t.head, t.fresh);
}

int draftStart(Draft[&RTS,&IO,&Code] d) = min(domain(d.states));

@synopsis{Renumber a draft by `delta`, when the trace took the ids it started at.}
Draft[&RTS,&IO,&Code] shiftDraft(Draft[&RTS,&IO,&Code] d, int delta){
    set[int] mine = domain(d.states);
    return draft(d.base, d.code,
                 { <f in mine ? f + delta : f, l, to + delta>
                 | <int f, ModelStep[&IO,&Code] l, int to> <- d.graph },
                 ( i + delta : d.states[i] | int i <- d.states ),
                 d.leaf + delta);
}

// the head does not move
Trace[&RTS,&IO,&Code] mergeDraft(Trace[&RTS,&IO,&Code] t, Draft[&RTS,&IO,&Code] d){
    int next = t.fresh;
    for(int i <- d.states, i >= next){
        next = i + 1;
    }
    return trace(t.graph + d.graph, t.states + d.states, t.head, next);
}

set[str] migratedNodes(Trace[&RTS,&IO,&Code] t)
    = { "<to>" | <_, ModelStep[&IO,&Code] step, int to> <- t.graph, isBranchMigration(step) };

set[str] inlineMigratedNodes(Trace[&RTS,&IO,&Code] t)
    = { "<to>" | <_, ModelStep[&IO,&Code] step, int to> <- t.graph, isInlineMigration(step) };

// Draft queries: no draft answers as an empty draft

set[int] draftNodes(Maybe[Draft[&RTS,&IO,&Code]] md){
    if(just(Draft[&RTS,&IO,&Code] d) := md){
        return domain(d.states);
    }
    return {};
}

@synopsis{The draft states aligned with committed state `target`.}
set[int] draftAlignedWith(Maybe[Draft[&RTS,&IO,&Code]] md, int target){
    if(just(Draft[&RTS,&IO,&Code] d) := md){
        return { i | int i <- d.states, just(target) := d.states[i].align };
    }
    return {};
}

set[str] draftMigratedNodes(Maybe[Draft[&RTS,&IO,&Code]] md){
    if(just(Draft[&RTS,&IO,&Code] d) := md){
        return { "<to>" | <_, ModelStep[&IO,&Code] step, int to> <- d.graph, isBranchMigration(step) };
    }
    return {};
}
