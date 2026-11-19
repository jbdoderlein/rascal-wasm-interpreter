module spacetime::view::TraceCache

// What the trace view draws, kept from one update to the next.
//
// The trace view is derived from the whole trace: its steps (`computeSteps`), how they
// are folded (`layoutSteps`), the grid positions of the display nodes (`displayPositions`)
// and the classes of the nodes, which ask the DSL's `nesting` and `safePoint` about every
// state. Deriving all of it again on every render makes each render linear in the
// length of the history. This module keeps it instead.
//
// All of it can be built by adding the states one at a time, in id order (a parent
// before its children), with ((addState)): what a state gets depends on its parent only.
// The exception is the columns, which are solved over the alignments (`columnLayout`);
// but a new state with no alignment goes one column right of its parent (or on the same
// column, after a branch migration), as the longest path gives.
//
// So ((refresh)) has two ways:
//   - the trace only grew at its end (a message at the head, an inline migration), with
//     no draft and nothing aligned: only the new states are added, and what the view
//     draws is patched;
//   - anything else (a draft, a dropped branch, an edit being typed at the head, a loaded
//     image, a step opened or folded): everything is derived again, as before, from the
//     root. The facts of the states that did not change (their `nesting` and whether they
//     are safe points) are kept, so the DSL is only asked about new states.
//
// The cache knows what it was derived from (graph, states, draft, opened steps), so it is
// never stale: whoever changes the trace does not have to keep it up to date, and
// `refresh` on an up-to-date cache returns it as it is.

import spacetime::core::Trace;
import spacetime::view::Layout;
import spacetime::view::Step;

import analysis::graphs::LabeledGraph;
import List;
import Map;
import Set;
import util::Maybe;

data TraceCache[&RTS,&IO,&Code]
  = noCache()
  | traceCache(
      // what it was derived from
      LGraph[int, ModelStep[&IO,&Code]] graph,
      map[int, RState[&RTS,&Code]] states,
      set[int] draftIds,
      set[StepId] expanded,
      int fresh,                   // the trace's next id then: the states added since have this id or more
      // facts of each state, asked once
      map[int, int] word,          // the state's `nesting`: 1 opens, -1 closes, 0 neither (or not reached by a message)
      set[int] safe,               // the safe points
      set[int] migrated,           // committed states reached by a branch migration
      set[int] inlineMigrated,     // committed states reached by an inline migration
      set[int] stateEdited,        // committed states reached by a branch state edit
      set[int] inlineStateEdited,  // committed states reached by an inline state edit
      // steps (see computeSteps)
      map[int, list[OpenStep]] stacks,
      set[int] hasChild,           // states with a child that is not a branch migration
      // folding (see layoutSteps)
      map[int, int] cls,           // state -> first state of its display node
      map[int, int] last,          // first state of a display node -> its last state
      map[int, int] shownAs,       // state -> last state of its display node
      map[int, set[int]] members,  // first state of a display node -> its states
      map[int, OpenStep] groupLast,                                // display node -> the folded step it stands for
      map[StepId, tuple[str label, Maybe[StepId] parent]] boxes,   // the opened steps
      map[int, StepId] boxOf,      // display node -> the opened step it is directly in
      // the display graph and its grid (see laneLayout), on first states
      rel[int from, bool branch, int to] skeleton,
      map[int, set[int]] ins,
      map[int, set[int]] outs,
      map[int, int] lane,
      set[int] continued,          // display nodes whose lane a child already continues
      int nextLane,
      map[int, int] col,
      // what the view draws, on display nodes (named after their last state)
      rel[str, str, str] edges,
      rel[str, int, int] positions,
      rel[str, str] classes,       // migrated, inlinemigrated, stateedited, inlinestateedited, group, safe
      rel[str, str] labels,
      rel[str, str] parents
    );

@synopsis{The cache for this trace (and draft), from the previous one: as it is, grown at the end, or derived again.}
TraceCache[&RTS,&IO,&Code] refresh(TraceCache[&RTS,&IO,&Code] old,
                                   LGraph[int, ModelStep[&IO,&Code]] g,
                                   map[int, RState[&RTS,&Code]] ss,
                                   set[int] draftIds,
                                   set[StepId] expanded,
                                   int fresh,
                                   int(&IO, &Code, &RTS) nest,
                                   bool(&Code, &RTS) safePoint) {
  if (old is traceCache, old.graph == g, old.states == ss, old.draftIds == draftIds, old.expanded == expanded) {
    return old;
  }
  if (old is traceCache, just(LGraph[int, ModelStep[&IO,&Code]] steps) := grewAtEnd(old, g, ss, draftIds, expanded, fresh)) {
    TraceCache[&RTS,&IO,&Code] c = old;
    map[int, tuple[int, ModelStep[&IO,&Code]]] parent = ( n: <p, s> | <int p, ModelStep[&IO,&Code] s, int n> <- steps );
    for (int n <- sort(toList(domain(parent)))) {
      <p, s> = parent[n];
      c = addState(c, n, p, s, fact(nest, s, ss[n]), safePoint(ss[n].code, ss[n].rts), true, true);
    }
    c.graph = g;
    c.states = ss;
    c.fresh = fresh;
    return c;
  }
  return derive(old, g, ss, draftIds, expanded, fresh, nest, safePoint);
}

@synopsis{The steps added to the trace since `old`, if it only grew at its end: new states (ids from `old.fresh` on), each with one step into it and no alignment, nothing else changed, and no draft.}
@description{
  Only checks that cost little on a long trace: sizes, the new ids, and that the old
  graph and states are still there (vallang compares the shared parts by reference).
}
Maybe[LGraph[int, ModelStep[&IO,&Code]]] grewAtEnd(TraceCache[&RTS,&IO,&Code] old, LGraph[int, ModelStep[&IO,&Code]] g,
                                                  map[int, RState[&RTS,&Code]] ss, set[int] draftIds,
                                                  set[StepId] expanded, int fresh) {
  if (draftIds != {} || old.draftIds != {} || expanded != old.expanded || fresh <= old.fresh) {
    return nothing();
  }
  set[int] added = { i | int i <- [old.fresh .. fresh], i in ss };
  if (added == {} || size(ss) != size(old.states) + size(added)) {
    return nothing();
  }
  LGraph[int, ModelStep[&IO,&Code]] steps = g - old.graph;
  if (size(steps) != size(added) || size(g) != size(old.graph) + size(steps) || steps<to> != added) {
    return nothing();
  }
  if (!(old.states <= ss) || any(int n <- added, ss[n].align != nothing())) {
    return nothing();
  }
  return just(steps);
}

@synopsis{The nesting word of a state: what `nesting` says of the message into it, 0 if a migration led to it.}
int fact(int(&IO, &Code, &RTS) nest, ModelStep[&IO,&Code] s, RState[&RTS,&Code] st)
  = modelInteraction(&IO msg, _) := s ? nest(msg, st.code, st.rts) : 0;

TraceCache[&RTS,&IO,&Code] emptyCache(LGraph[int, ModelStep[&IO,&Code]] g, map[int, RState[&RTS,&Code]] ss,
                                      set[int] draftIds, set[StepId] expanded, int fresh)
  = traceCache(g, ss, draftIds, expanded, fresh,
               (0: 0), {}, {}, {}, {}, {},
               (0: []), {},
               (0: 0), (0: 0), (0: 0), (0: {0}), (), (), (),
               {}, (), (), (0: 0), {}, 1, (0: 0),
               {}, {}, {}, {}, {});

@synopsis{Derive the whole cache again, from the root, in id order; the facts of unchanged states are kept.}
TraceCache[&RTS,&IO,&Code] derive(TraceCache[&RTS,&IO,&Code] old,
                                  LGraph[int, ModelStep[&IO,&Code]] g,
                                  map[int, RState[&RTS,&Code]] ss,
                                  set[int] draftIds,
                                  set[StepId] expanded,
                                  int fresh,
                                  int(&IO, &Code, &RTS) nest,
                                  bool(&Code, &RTS) safePoint) {
  // a state with the same id and the same RState has the same facts (a replaced or
  // renumbered state has not)
  set[int] same = {};
  if (old is traceCache) {
    map[int, RState[&RTS,&Code]] before = old.states;
    same = { i | int i <- ss, i in before, before[i] == ss[i] };
  }
  map[int, int] oldWord = old is traceCache ? old.word : ();
  set[int] oldSafe = old is traceCache ? old.safe : {};

  TraceCache[&RTS,&IO,&Code] c = emptyCache(g, ss, draftIds, expanded, fresh);
  if (0 in ss && (0 in same ? 0 in oldSafe : safePoint(ss[0].code, ss[0].rts))) {
    c.safe += {0};
  }
  map[int, tuple[int, ModelStep[&IO,&Code]]] parent = ( n: <p, s> | <int p, ModelStep[&IO,&Code] s, int n> <- g );
  for (int n <- sort(toList(domain(ss))), n != 0, n in parent) {
    <p, s> = parent[n];
    int w = n in same ? (oldWord[n] ? 0) : fact(nest, s, ss[n]);
    bool sf = n in same ? n in oldSafe : safePoint(ss[n].code, ss[n].rts);
    c = addState(c, n, p, s, w, sf, n notin draftIds, false);
  }

  // columns: solved with the alignments, as displayPositions does
  map[int, int] aligns = ();
  for (int i <- ss, i in c.cls, just(int j) := ss[i].align, j in c.cls, c.cls[i] != c.cls[j]) {
    aligns[c.cls[i]] = c.cls[j];
  }
  c.col = columnLayout(c.skeleton, aligns, domain(c.lane));

  // what the view draws
  c.shownAs = c.cls o c.last;
  c.edges = { <"<c.last[a]>", "", "<c.last[b]>"> | <int a, _, int b> <- c.skeleton };
  c.positions = { <"<c.last[f]>", c.col[f], c.lane[f]> | int f <- c.lane };
  c.classes = { <"<c.shownAs[n] ? n>", "migrated"> | int n <- c.migrated }
            + { <"<c.shownAs[n] ? n>", "inlinemigrated"> | int n <- c.inlineMigrated }
            + { <"<c.shownAs[n] ? n>", "stateedited"> | int n <- c.stateEdited }
            + { <"<c.shownAs[n] ? n>", "inlinestateedited"> | int n <- c.inlineStateEdited }
            + { <"<d>", "group"> | int d <- c.groupLast }
            + { <"<d>", "safe"> | int d <- range(c.shownAs), d in c.safe };
  c.labels = { <"<d>", c.groupLast[d].label> | int d <- c.groupLast };
  c.parents = { <"<d>", boxName(c.boxOf[d])> | int d <- c.boxOf };
  return c;
}

@synopsis{Add state `n`, reached from `p` by step `s`; with `patch`, also patch what the view draws.}
@description{
  This is one iteration of computeSteps, of layoutSteps and of the lane layout, for `n`.
  With `patch` (the trace grew at its end), `n` is after all the other states and has no
  alignment, so its column is its parent's (plus one, unless a branch migration led to
  it), and what the view draws only changes around `n`: a new display node, or the
  display node `n` joins, renamed after `n`, its new last state.
}
TraceCache[&RTS,&IO,&Code] addState(TraceCache[&RTS,&IO,&Code] c, int n, int p, ModelStep[&IO,&Code] s,
                                    int w, bool sf, bool committed, bool patch) {
  bool branch = isBranchEdge(s);
  // facts
  c.word[n] = w;
  if (sf) c.safe += {n};
  if (committed && isBranchMigration(s)) c.migrated += {n};
  if (committed && isInlineMigration(s)) c.inlineMigrated += {n};
  if (committed && isBranchStateEdit(s)) c.stateEdited += {n};
  if (committed && isInlineStateEdit(s)) c.inlineStateEdited += {n};

  // steps: one iteration of computeSteps
  if (p notin c.stacks) {
    if (patch) c.classes += migrationClasses(c, n, "<n>");
    return c;
  }
  list[OpenStep] cur = c.stacks[p];
  if ((c.word[p] ? 0) == -1, cur != []) {
    cur = cur[..-1];
  }
  int nth = 0;
  // n continues its parent's line if it is its oldest child that is not a branch migration
  bool cont = !branch && p notin c.hasChild;
  if (!branch) c.hasChild += {p};
  if (!cont) {
    cur = [ <cur[i].label, <n, i>> | int i <- index(cur) ];
    nth = size(cur);
  }
  if (w == 1) {
    cur += [<stepLabel(s), <n, nth>>];
  }
  c.stacks[n] = cur;

  // folding: one iteration of layoutSteps
  Maybe[OpenStep] folded = collapsedStep(cur, c.expanded);
  int first = n;
  if (p in c.cls, just(_) := folded, folded == collapsedStep(c.stacks[p], c.expanded)) {
    first = c.cls[p];
  }
  c.cls[n] = first;

  if (first != n) {
    // n joins the display node of its parent, which is now named after n
    int old = c.last[first];
    c.last[first] = n;
    c.members[first] = c.members[first] + {n};
    if (patch) {
      // derive sets shownAs once at the end; here only the states of this display node move
      for (int x <- c.members[first]) c.shownAs[x] = n;
    }
    if (old in c.groupLast) { c.groupLast[n] = c.groupLast[old]; c.groupLast = delete(c.groupLast, old); }
    if (old in c.boxOf) { c.boxOf[n] = c.boxOf[old]; c.boxOf = delete(c.boxOf, old); }
    if (patch) c = rename(c, first, old, n);
    return c;
  }

  // n is a display node of its own
  c.last[n] = n;
  c.members[n] = {n};
  if (patch) c.shownAs[n] = n;
  if (just(OpenStep st) := folded) c.groupLast[n] = st;
  list[OpenStep] open = expandedSteps(cur, c.expanded);
  for (int i <- index(open)) {
    c.boxes[open[i].id] = <open[i].label, i == 0 ? nothing() : just(open[i-1].id)>;
  }
  if (open != []) c.boxOf[n] = open[-1].id;

  // the display graph and the lane layout
  bool edge = false;
  if (p in c.cls) {
    int q = c.cls[p];
    edge = true;
    c.skeleton += {<q, branch, n>};
    c.outs[q] = (c.outs[q] ? {}) + {n};
    c.ins[n] = (c.ins[n] ? {}) + {q};
    if (q in c.lane) {
      if (branch || q in c.continued) {
        c.lane[n] = c.nextLane;
        c.nextLane += 1;
      } else {
        c.continued += {q};
        c.lane[n] = c.lane[q];
      }
      if (q in c.col) c.col[n] = c.col[q] + (branch ? 0 : 1); // derive solves them all again
    }
  }

  if (patch) {
    str me = "<n>";
    if (edge) c.edges += {<"<c.last[c.cls[p]]>", "", me>};
    if (n in c.lane, n in c.col) c.positions += {<me, c.col[n], c.lane[n]>};
    c.classes += migrationClasses(c, n, me)
               + { <me, "group"> | n in c.groupLast }
               + { <me, "safe"> | n in c.safe };
    if (n in c.groupLast) c.labels += {<me, c.groupLast[n].label>};
    if (n in c.boxOf) c.parents += {<me, boxName(c.boxOf[n])>};
  }
  return c;
}

rel[str, str] migrationClasses(TraceCache[&RTS,&IO,&Code] c, int n, str shown)
  = { <shown, "migrated"> | n in c.migrated } + { <shown, "inlinemigrated"> | n in c.inlineMigrated }
  + { <shown, "stateedited"> | n in c.stateEdited } + { <shown, "inlinestateedited"> | n in c.inlineStateEdited };

@synopsis{The display node that starts at `first` was drawn as `old`, and is now drawn as `n`.}
TraceCache[&RTS,&IO,&Code] rename(TraceCache[&RTS,&IO,&Code] c, int first, int old, int n) {
  str was = "<old>";
  str me = "<n>";
  for (int a <- c.ins[first] ? {}) {
    str from = "<c.last[a]>";
    c.edges = c.edges - {<from, "", was>} + {<from, "", me>};
  }
  for (int d <- c.outs[first] ? {}) {
    str to = "<c.last[d]>";
    c.edges = c.edges - {<was, "", to>} + {<me, "", to>};
  }
  if (first in c.lane, first in c.col) {
    c.positions = c.positions - {<was, c.col[first], c.lane[first]>} + {<me, c.col[first], c.lane[first]>};
  }
  // the classes of its states move with it; whether it is a safe point is its new last state's
  set[str] ks = c.classes[was];
  c.classes = c.classes - { <was, k> | str k <- ks }
            + { <me, k> | str k <- ks - {"safe"} }
            + migrationClasses(c, n, me)
            + { <me, "safe"> | n in c.safe };
  if (n in c.groupLast) {
    c.labels = c.labels - {<was, c.groupLast[n].label>} + {<me, c.groupLast[n].label>};
  }
  if (n in c.boxOf) {
    c.parents = c.parents - {<was, boxName(c.boxOf[n])>} + {<me, boxName(c.boxOf[n])>};
  }
  return c;
}
