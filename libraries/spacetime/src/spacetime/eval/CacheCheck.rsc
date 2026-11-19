module spacetime::eval::CacheCheck

// Check of the trace cache (TraceCache.rsc): after every update of a random session, what
// the cache says (steps, folding, positions, classes, ...) must be what the original
// functions derive from the whole trace (computeSteps, layoutSteps, displaySkeleton,
// displayPositions, and the classes STView used to compute), and what a cache derived
// from scratch says. Run: java ... RascalShell spacetime::eval::CacheCheck [--ops 300]

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::view::View;
import spacetime::core::Trace;
import spacetime::view::Step;
import spacetime::view::TraceCache;
import spacetime::eval::Perf;
import spacetime::eval::PerfLogo;
import spacetime::eval::PerfQL;
import spacetime::eval::PerfSmallStepLogo;

import IO;
import List;
import Map;
import Set;
import String;
import util::Maybe;

alias View = tuple[map[int, list[OpenStep]] stacks, StepLayout drawn, rel[str,str,str] edges,
                   rel[str,str] classes, rel[str,int,int] positions, rel[str,str] labels,
                   rel[str,str,str] boxes, rel[str,str] parents];

@synopsis{What STView drew before the cache: everything derived from the whole trace.}
View reference(STModel[&RTS,&Code] m) {
  <g, ss> = shownTrace(m);
  set[int] opens = {};
  set[int] closes = {};
  for (<_, modelInteraction(Msg msg, _), int i> <- g, i in ss) {
    NestedWord w = m.dslContract.nesting(msg, ss[i].code, ss[i].rts);
    if (w == open()) opens += {i};
    else if (w == close()) closes += {i};
  }
  StepInfo info = computeSteps(g, domain(ss), opens, closes);
  StepLayout sl = layoutSteps(g, domain(ss), info, m.expanded);
  str shownAs(int i) = "<sl.shownAs[i] ? i>";
  str shownAsId(str i) = shownAs(toInt(i));
  return <info.stacks, sl,
          { <shownAs(p), "", shownAs(n)> | <int p, bool _, int n> <- displaySkeleton(g, sl) },
          { <shownAsId(n), "migrated"> | n <- migratedNodes(m.trace) }
          + { <shownAsId(n), "inlinemigrated"> | n <- inlineMigratedNodes(m.trace) }
          + { <"<d>", "group"> | int d <- sl.group }
          + { <"<d>", "safe"> | int d <- range(sl.shownAs), isSafe(m, ss[d]) },
          displayPositions(g, ss, sl),
          { <"<d>", sl.group[d].label> | int d <- sl.group },
          { <boxName(b), sl.boxes[b].label, parentBox(sl.boxes[b].parent)> | StepId b <- sl.boxes },
          { <"<d>", boxName(sl.boxOf[d])> | int d <- sl.boxOf }>;
}

View fromCache(TraceCache[&RTS,Msg,&Code] c)
  = <c.stacks, stepLayout(c.shownAs, c.groupLast, c.boxes, c.boxOf), c.edges, c.classes, c.positions, c.labels,
     { <boxName(b), c.boxes[b].label, parentBox(c.boxes[b].parent)> | StepId b <- c.boxes }, c.parents>;

list[str] parts = ["stacks", "layout", "edges", "classes", "positions", "labels", "boxes", "parents"];

@synopsis{The differences between two views, one line for each part that differs.}
list[str] diff(View a, View b) {
  list[str] r = [];
  for (int i <- index(parts), a[i] != b[i]) {
    value x = a[i];
    value y = b[i];
    if (set[value] sx := x, set[value] sy := y) {
      r += ["<parts[i]>: only in cache <sx - sy>, only in reference <sy - sx>"];
    } else if (map[value, value] mx := x, map[value, value] my := y) {
      r += ["<parts[i]>: differ on <{ k | k <- domain(mx) + domain(my), (mx[k] ? "-") != (my[k] ? "-") }>"];
    } else {
      r += ["<parts[i]>: <x> vs <y>"];
    }
  }
  return r;
}

@synopsis{A random session on `b`, checked after every update; the number of updates whose cache was wrong.}
int session(Bench[&RTS, &Code] b, int ops, int seed) {
  STModel[&RTS, &Code] m = stInit(b);
  str src0 = "<b.code>";
  str src1 = b.edit(b.code, headOf(m));
  int errors = 0;
  map[str, int] count = ();
  for (int k <- [0..ops]) {
    int r = rnd(seed * 100003 + k) % 100;
    int x = rnd(seed * 7919 + k);
    list[int] committed = sort(toList(domain(m.trace.states)));
    str op;
    if (m.paused && r % 2 == 0) {
      op = "pause"; m = stSend(pause(), m);
    } else if (r < 45) {
      op = "message"; m = stStep(b, b.input(b.code, headOf(m), x), m);
    } else if (r < 55) {
      // what it sends itself is dropped: a run left halfway
      op = "message, run left halfway"; m = stSend(subMessage(b.input(b.code, headOf(m), x)), m);
    } else if (r < 62) {
      op = "resume"; m = stSend(selectState("<committed[x % size(committed)]>"), m); m = stSend(resumeHere(), m);
    } else if (r < 70) {
      op = "select, step in"; m = stSend(selectState("<committed[x % size(committed)]>"), m); m = stSend(stepIn(), m);
    } else if (r < 74) {
      op = "step out"; m = stSend(stepOut(), m);
    } else if (r < 77) {
      op = "step prev/next"; m = stSend(x % 2 == 0 ? stepPrev() : stepNext(), m);
    } else if (r < 84) {
      op = "edit in the past"; m = stSend(selectState("<committed[x % size(committed)]>"), m);
      m = stSend(sourceEdit(x % 2 == 0 ? src1 : src0), m);
    } else if (r < 88) {
      op = "commit"; m = stSend(commitDraft(), m);
    } else if (r < 91) {
      op = "discard"; m = stSend(discardDraft(), m);
    } else if (r < 96) {
      op = "edit at the head"; m = stSend(goLive(), m); m = stSend(sourceEdit(x % 2 == 0 ? src1 : src0), m);
    } else {
      op = "discard branch";
      list[int] mig = sort(toList(m.cache.migrated));
      if (mig != []) m = stSend(discardBranch("<mig[x % size(mig)]>"), m);
    }
    count[op] = (count[op] ? 0) + 1;

    View ref = reference(m);
    list[str] incremental = diff(fromCache(m.cache), ref);
    list[str] fromScratch = diff(fromCache(currentCache(m[cache = noCache()])), ref);
    if (incremental != [] || fromScratch != []) {
      errors += 1;
      if (errors <= 3) {
        println("  ERROR after update <k> (<op>), <size(m.trace.states)> states, draft <m.draft != nothing()>:");
        for (str l <- incremental) println("    incremental <l>");
        for (str l <- fromScratch) println("    from scratch <l>");
      }
    }
  }
  println("  <b.name>: <ops> updates, <size(m.trace.states)> states at the end, <errors> wrong; <count>");
  return errors;
}

int main(int ops = 300, int seeds = 2) {
  int errors = 0;
  for (int seed <- [1..seeds + 1]) {
    println("seed <seed>");
    errors += session(logoBench(), ops, seed);
    errors += session(qlBench(), ops, seed);
    errors += session(smallStepLogoBench(), ops, seed);
  }
  println(errors == 0 ? "OK: the cache agrees with the reference after every update" : "FAILED: <errors> wrong updates");
  return errors == 0 ? 0 : 1;
}
