module spacetime::view::Step

// Steps are presentation only: the trace always records every message, and the step
// structure is derived from it. The DSL's `nesting` (see core::Contract) says, for every state, if
// the message into it opens a step, closes one, or neither: the states of the trace are
// read as a nested word.

import spacetime::core::Trace;
import spacetime::view::Layout;

import analysis::graphs::LabeledGraph;
import List;
import Set;
import Map;
import util::Maybe;

@synopsis{One step: an occurrence of a nested segment of the trace.}
@description{
  A step is identified by the state that opened it, and its rank among the steps opened
  there (see ((continuing)): a branch opens again the steps it starts in).
}
alias StepId = tuple[int at, int nth];

@synopsis{A step on the stack, named after the message that opened it.}
alias OpenStep = tuple[str label, StepId id];

@synopsis{The step structure of a trace: the steps open at every state, outermost first.}
data StepInfo = stepInfo(map[int, list[OpenStep]] stacks);

@synopsis{The states whose incoming step continues the line of their parent, rather than starting a branch next to it.}
@description{
  The same rule as the lane layout: a branch migration or state edit starts a branch, and of the other
  steps leaving a state the oldest one continues it. A step never spans a branch: the
  steps on the stack where a branch starts are opened again as new steps in that branch.
}
set[int] continuing(LGraph[int, ModelStep[&IO,&Code]] g) {
  map[int, int] first = ();
  for (<int p, ModelStep[&IO,&Code] s, int c> <- g, !isBranchEdge(s)) {
    if (p notin first || c < first[p]) {
      first[p] = c;
    }
  }
  return range(first);
}

str stepLabel(modelInteraction(&IO msg, _)) = "<msg>";
str stepLabel(stateEdit(_)) = "state edit";
default str stepLabel(ModelStep[&IO,&Code] _) = "migration";

@synopsis{The steps open at every state of a trace (and of its draft).}
@description{
  A state in `opens` is the first state of a new step; a state in `closes` is the last
  one of the innermost step, which is closed for its children. Closing with no step open
  does nothing. Only messages open and close steps: the root and a state reached by a
  migration keep the stack as it is, whatever they are in `opens` or `closes`, so a code
  change in the middle of a step stays in it. States are visited in id order, which puts
  a parent before its children.
}
StepInfo computeSteps(LGraph[int, ModelStep[&IO,&Code]] g, set[int] states, set[int] opens, set[int] closes) {
  map[int, list[OpenStep]] stacks = (0: []);
  map[int, tuple[int, ModelStep[&IO,&Code]]] parent = ( n: <p, s> | <int p, ModelStep[&IO,&Code] s, int n> <- g );
  set[int] cont = continuing(g);
  set[int] byMessage = { n | <_, ModelStep[&IO,&Code] s, int n> <- g, modelInteraction(_, _) := s };
  opens &= byMessage;
  closes &= byMessage;

  for (int n <- sort(toList(states)), n in parent) {
    <p, into> = parent[n];
    if (p notin stacks) {
      continue;
    }
    list[OpenStep] cur = stacks[p];
    if (p in closes, cur != []) {
      cur = cur[..-1];
    }
    int nth = 0;
    if (n notin cont) {
      cur = for (<str l, _> <- cur) {
        append <l, <n, nth>>;
        nth += 1;
      }
    }
    if (n in opens) {
      cur += [<stepLabel(into), <n, nth>>];
    }
    stacks[n] = cur;
  }
  return stepInfo(stacks);
}

@synopsis{How the trace is drawn once steps are collapsed.}
@description{
  Every state is drawn as a display node, `shownAs`, which is a state id itself: the
  last state of what it stands for, so that selecting it shows the effect of all its
  messages. `group` gives, for the display nodes that stand for a collapsed step, that
  step. `boxes` are the expanded steps, drawn around their content: each one with its
  label and the expanded step it is in (if any); `boxOf` the box each display node is
  directly in.
}
data StepLayout = stepLayout(
  map[int, int] shownAs,
  map[int, OpenStep] group,
  map[StepId, tuple[str label, Maybe[StepId] parent]] boxes,
  map[int, StepId] boxOf
);

@synopsis{The first step of `stack` that is not expanded: the one a state is folded into.}
Maybe[OpenStep] collapsedStep(list[OpenStep] stack, set[StepId] expanded) {
  for (OpenStep s <- stack, s.id notin expanded) {
    return just(s);
  }
  return nothing();
}

@synopsis{The expanded steps a state is directly shown in: those before its first collapsed one.}
list[OpenStep] expandedSteps(list[OpenStep] stack, set[StepId] expanded) {
  list[OpenStep] r = [];
  for (OpenStep s <- stack) {
    if (s.id notin expanded) {
      return r;
    }
    r += [s];
  }
  return r;
}

@synopsis{Fold the trace into its display nodes.}
@description{
  A state joins the display node of its parent when both are folded into the same
  collapsed step. Otherwise it is a display node of its own.
}
StepLayout layoutSteps(LGraph[int, ModelStep[&IO,&Code]] g, set[int] nodes, StepInfo info, set[StepId] expanded) {
  map[int, int] cls = ();          // state -> first state of its display node
  map[int, int] last = ();         // first state of a display node -> its last state
  map[int, OpenStep] group = ();   // first state -> collapsed step it stands for
  map[int, int] parent = ( n: p | <int p, _, int n> <- g );

  for (int n <- sort(toList(nodes)), n in info.stacks) {
    Maybe[OpenStep] folded = collapsedStep(info.stacks[n], expanded);
    int c = n;
    if (n in parent, int p := parent[n], p in cls, just(_) := folded,
        folded == collapsedStep(info.stacks[p], expanded)) {
      c = cls[p];
    }
    cls[n] = c;
    last[c] = n;
    if (c == n, just(OpenStep s) := folded) {
      group[c] = s;
    }
  }

  map[int, int] shownAs = ( n: last[cls[n]] | int n <- cls );

  map[StepId, tuple[str, Maybe[StepId]]] boxes = ();
  map[int, StepId] boxOf = ();
  for (int c <- last) {
    list[OpenStep] open = expandedSteps(info.stacks[c], expanded);
    for (int i <- index(open)) {
      boxes[open[i].id] = <open[i].label, i == 0 ? nothing() : just(open[i-1].id)>;
    }
    if (open != []) {
      boxOf[last[c]] = open[-1].id;
    }
  }

  return stepLayout(shownAs, ( last[c]: group[c] | int c <- group ), boxes, boxOf);
}

@synopsis{The id of an expanded step as a node of the trace graph.}
str boxName(StepId id) = "s<id.at>_<id.nth>";

@synopsis{The steps of the display graph: one per step of the trace that links two display nodes.}
Skeleton displaySkeleton(LGraph[int, ModelStep[&IO,&Code]] g, StepLayout l)
  = { <l.shownAs[p], isBranchEdge(s), l.shownAs[n]>
    | <int p, ModelStep[&IO,&Code] s, int n> <- g, p in l.shownAs, n in l.shownAs,
      l.shownAs[p] != l.shownAs[n] };

@synopsis{Grid positions of the display nodes.}
@description{
  The lane layout wants the root to be 0, but the root's display node is its last state,
  which is not 0 when the root is in a folded step. So it is laid out on the first state
  of each display node, and the result renamed.
}
rel[str,int,int] displayPositions(LGraph[int, ModelStep[&IO,&Code]] g, map[int, RState[&RTS,&Code]] states, StepLayout l) {
  map[int, int] first = ();
  for (int n <- sort(toList(domain(l.shownAs)))) {
    int d = l.shownAs[n];
    if (d notin first) {
      first[d] = n;
    }
  }
  int f(int n) = first[l.shownAs[n]];
  map[int, int] aligns = ();
  for (int i <- states, i in l.shownAs, just(int j) := states[i].align, j in l.shownAs, f(i) != f(j)) {
    aligns[f(i)] = f(j);
  }
  Skeleton sk = { <f(p), b, f(n)> | <int p, bool b, int n> <- displaySkeleton(g, l) };
  map[str, str] name = ( "<first[d]>": "<d>" | int d <- first );
  return { <name[i], c, r> | <str i, int c, int r> <- skeletonPositions(range(first), sk, aligns) };
}

@synopsis{The display node before or after `n` on its line, or `n` itself at an end.}
@description{
  Going back follows parents; going forward follows the child that continues the line,
  i.e. what the lane layout draws on the same row. A folded step is passed in one go:
  this is stepping over it.
}
int stepAlong(LGraph[int, ModelStep[&IO,&Code]] g, StepLayout l, int n, bool forward) {
  int here = l.shownAs[n];
  set[int] cont = continuing(g);
  Maybe[int] next = just(n);
  while (just(int cur) := next) {
    if (l.shownAs[cur] != here) {
      return l.shownAs[cur];
    }
    next = nothing();
    if (forward) {
      for (<cur, _, int c> <- g, c in l.shownAs, c in cont) {
        next = just(c);
      }
    } else {
      for (<int p, _, cur> <- g, p in l.shownAs) {
        next = just(p);
      }
    }
  }
  return here;
}

@synopsis{The steps of other branches that correspond to step `s`, through the alignment of their states.}
@description{
  A replayed branch has steps of its own (see ((continuing))), but its states are aligned
  with those of the branch it replays, so that opening a step in one can open its
  counterpart in the other. The counterpart of `s` is the step at the same depth on a
  state aligned with one of the states of `s`, in either direction. A code change may
  have changed the steps, so a step can have no counterpart.
}
set[StepId] alignedSteps(StepInfo info, map[int, RState[&RTS,&Code]] states, StepId s) {
  set[int] mine = {};
  int depth = -1;
  for (int x <- info.stacks, int i <- index(info.stacks[x]), info.stacks[x][i].id == s) {
    mine += {x};
    depth = i;
  }
  if (depth < 0) {
    return {};
  }
  set[int] partners = { j | int x <- mine, x in states, just(int j) := states[x].align }
                    + { y | int y <- states, just(int x) := states[y].align, x in mine };
  return { other.id | int p <- partners, p in info.stacks, size(info.stacks[p]) > depth,
                      OpenStep other := info.stacks[p][depth], other.id != s };
}
