module spacetime::eval::Variants

// Program variants for the replay experiment: `count` variants of each benchmark program,
// made once and written to programs/<dir>/variants/<program>/vNN.<ext>, with what was
// changed in programs/<dir>/variants/<program>/manifest.csv. run-variants.sh makes them.
//
// A variant is one grammar-preserving mutation of the program's parse tree, on a subtree
// of one of the DSL's `mutable` sorts:
//   replace: the subtree is replaced by the text of another subtree of the same sort from
//            the same program (an expression by another expression, a type by another type);
//   delete:  the subtree, an element of a list (a question, a statement, a cell), is removed.
// A candidate is kept if
//   - the DSL's parser accepts it (b.st.parser), and its type checker too (b.st.typeCheck:
//     Spacetime refuses an edit that does not type check);
//   - its replay works: on a pilot trace of the reference program (`prefix` inputs, then
//     `pilot` more), the draft from the state after the prefix is built (buildDraft);
//   - some state of the replay differs from the old branch (b.observe): a variant that
//     these inputs cannot tell apart from the program changes nothing worth replaying.
// Candidates are drawn in a fixed pseudo-random order (rnd), so every call makes the same
// variants.

import spacetime::eval::Perf;
import spacetime::core::Contract;
import spacetime::core::Replay;
import spacetime::core::Trace;
import spacetime::VM;
import spacetime::view::View;

import salix::Core;
import salix::App;
import salix::Index;

import IO;
import util::Benchmark;
import util::Maybe;
import List;
import Map;
import Node;
import Set;
import String;
import ParseTree;

data Candidate
  = replacement(str sort, int offset, int length, str before, str after)
  | deletion(str sort, int offset, int length, str before);

// ------------------------------------------------------------------ the parse tree

str sortName(label(_, Symbol s)) = sortName(s);
str sortName(sort(str n)) = n;
str sortName(lex(str n)) = n;
str sortName(\start(Symbol s)) = sortName(s);
str sortName(conditional(Symbol s, _)) = sortName(s);
default str sortName(Symbol _) = "";

Symbol elementOf(\iter(Symbol s)) = s;
Symbol elementOf(\iter-star(Symbol s)) = s;
Symbol elementOf(\iter-seps(Symbol s, _)) = s;
Symbol elementOf(\iter-star-seps(Symbol s, _)) = s;
default Symbol elementOf(Symbol s) = s;

alias Place = tuple[str sort, int offset, int length, str text];

@synopsis{The subtrees of the given sorts: sort, place in the source, text.}
list[Place] subtrees(Tree pt, set[str] sorts)
  = [ <s, t.src.offset, t.src.length, "<t>"> | /Tree t := pt, appl(prod(Symbol d, _, _), _) := t,
      str s := sortName(d), s in sorts, t.src? ];

@synopsis{The elements of the lists of the given sorts.}
list[Place] listElements(Tree pt, set[str] sorts)
  = [ <s, e.src.offset, e.src.length, "<e>"> | /appl(regular(Symbol r), list[Tree] args) := pt,
      str s := sortName(elementOf(r)), s in sorts,
      Tree e <- args, appl(prod(Symbol d, _, _), _) := e, sortName(d) == s, e.src? ];

@synopsis{All the mutations of a program, on its subtrees of the given sorts.}
list[Candidate] candidates(Tree pt, set[str] sorts) {
  list[Place] ns = subtrees(pt, sorts);
  list[Candidate] cs = [ replacement(s, off, len, txt, donor)
                       | <str s, int off, int len, str txt> <- ns,
                         <s, int off2, _, str donor> <- ns, off2 != off, donor != txt ];
  cs += [ deletion(s, off, len, txt) | <str s, int off, int len, str txt> <- listElements(pt, sorts) ];
  return cs;
}

str applyTo(str src, replacement(_, int off, int len, _, str after))
  = substring(src, 0, off) + after + substring(src, off + len);
str applyTo(str src, deletion(_, int off, int len, _))
  = substring(src, 0, off) + substring(src, off + len);

// ------------------------------------------------------------------ behaviour

@synopsis{The pilot trace: `prefix` inputs, then `pilot` more on the reference program; its state after the prefix is where a variant is replayed from.}
tuple[STModel[&RTS, &Code] m, int base] pilotTrace(Bench[&RTS, &Code] b, int prefix, int pilot) {
  STModel[&RTS, &Code] m = stInit(b);
  m = stRun(b, prefix, m);
  int base = m.trace.head;
  for (int i <- [prefix..prefix + pilot]) m = stStep(b, b.input(b.code, headOf(m), rnd(i)), m);
  return <m, base>;
}

@synopsis{What b.observe sees of the states of the old branch from `base`.}
list[value] observeBranch(Bench[&RTS, &Code] b, Trace[&RTS, Msg, &Code] t, int base)
  = [ b.observe(rtsAt(t, i)) | int i <- branchFrom(t, base) ];

@synopsis{What b.observe sees of the states of the replay of that branch under `code`, in replay order.}
list[value] observeReplay(Bench[&RTS, &Code] b, Trace[&RTS, Msg, &Code] t, int base, &Code code) {
  Draft[&RTS, Msg, &Code] d = buildDraft(b.st, t, base, code);
  // not disposed: a draft shares what its states hold outside the JVM with the trace it
  // replays (Callysto: the python kernel), which the next candidates replay too
  return [ b.observe(d.states[i].rts) | int i <- sort(toList(domain(d.states))) ];
}

// ------------------------------------------------------------------ generation

str csvField(value v) = "\"" + replaceAll("<v>", "\"", "\"\"") + "\"";

str manifestRow(str name, replacement(str s, int off, int len, str before, str after))
  = intercalate(",", [name, "replace", s, off, len, csvField(before), csvField(after)]);
str manifestRow(str name, deletion(str s, int off, int len, str before))
  = intercalate(",", [name, "delete", s, off, len, csvField(before), "\"\""]);

@synopsis{Make `count` variants of b's program; the old ones of that program are removed first.}
void generateVariants(Bench[&RTS, &Code] b, int count, int prefix = 10, int pilot = 50) {
  if (b.dir == "" || b.mutable == {}) {
    println("<b.name> <b.program>: no variants (its bench has no dir or mutable sorts)");
    return;
  }
  Tree pt = char(0);
  if (Tree t := b.code) pt = t;
  str src = "<pt>";
  loc out = programDir + "<b.dir>/variants/<b.program>/";
  if (exists(out)) remove(out, recursive = true);
  mkDirectory(out);

  <m, base> = pilotTrace(b, prefix, pilot);
  list[value] reference = observeBranch(b, m.trace, base);
  list[Candidate] cs = candidates(pt, b.mutable);
  int total = size(cs);

  set[str] seen = {src};
  map[str, int] rejected = ("duplicate": 0, "parse": 0, "type check": 0, "replay fails": 0, "same behaviour": 0);
  str manifest = "variant,op,sort,offset,length,before,after\n";
  // the kinds of mutation (operation and sort) take turns, so that the sorts with the
  // most subtrees (and donors) do not make all the variants
  map[str, list[Candidate]] kinds = ();
  for (Candidate c <- cs) {
    str kind = "<getName(c)> <c.sort>";
    kinds[kind] = (kinds[kind] ? []) + [c];
  }
  int made = 0;
  int i = 0;
  while (made < count && kinds != ()) {
    list[str] ks = sort(toList(domain(kinds)));
    str kind = ks[i % size(ks)];
    list[Candidate] group = kinds[kind];
    int k = rnd(i) % size(group);
    i += 1;
    Candidate c = group[k];
    group = delete(group, k);
    if (group == []) kinds = delete(kinds, kind); else kinds[kind] = group;
    str text = applyTo(src, c);
    if (text in seen) {
      rejected["duplicate"] += 1;
      continue;
    }
    seen += {text};
    list[value] behaviour = [];
    try {
      &Code code = b.st.parser(text);
      // Spacetime refuses an edit that does not type check (VM.rsc, editSource)
      if (!b.st.typeCheck(code)) {
        rejected["type check"] += 1;
        continue;
      }
      behaviour = observeReplay(b, m.trace, base, code);
    }
    catch ParseError(loc _): {
      rejected["parse"] += 1;
      continue;
    }
    catch: {
      rejected["replay fails"] += 1;
      continue;
    }
    if (behaviour == reference) {
      rejected["same behaviour"] += 1;
      continue;
    }
    made += 1;
    str name = made < 10 ? "v0<made>" : "v<made>";
    writeFile(out + "<name>.<b.ext>", text);
    manifest += manifestRow(name, c) + "\n";
  }
  stDispose(b, m);
  writeFile(out + "manifest.csv", manifest);
  println("<b.name> <b.program>: <made> variants of <total> candidates, <i> tried; rejected <rejected>");
}

// ------------------------------------------------------------------ replay measurement

alias Replay = tuple[int total, int draft, int draftStates, int aligned, str status];

@synopsis{One edit with a variant on the selected base state of `sel`: buildDraft alone, then the whole edit through the salix app.}
@description{
  `total` is the /msg request of the sourceEdit and what it sends back, as `loop` times an
  action: type check, replay (buildDraft), the trace view's cache (layout, alignments),
  render of the view with the draft, diff, JSON. The app is new and starts on `sel`, so
  every run starts from the same model; its page load is not timed. All the runs use the
  same app id, so salix's encoding table (which it never empties) is shared: it holds the
  same handlers from one run to the next instead of a new table for each. `draft` is
  buildDraft alone, on the same trace, before.
}
Replay replayOnce(Bench[&RTS, &Code] b, STModel[&RTS, &Code] sel, int base, &Code code, str text, str appId) {
  int td = -1;
  int states = -1;
  int aligned = -1;
  try {
    int t0 = getNanoTime();
    Draft[&RTS, Msg, &Code] d = buildDraft(b.st, sel.trace, base, code);
    td = getNanoTime() - t0;
    states = size(d.states);
    aligned = size({ i | int i <- d.states, d.states[i].align != nothing() });
  }
  catch: return <-1, -1, -1, -1, "migration fails">;

  Maybe[STModel[&RTS, &Code]] cur = nothing();
  SalixApp[STModel[&RTS, &Code]] app = makeApp(appId,
    STModel[&RTS, &Code]() { cur = just(sel); return sel; },
    withIndex("SpaceTime", appId, STView, css = ["/spacetime/spacetime.css"], scripts = ["/spacetime/layout.js"]),
    STModel[&RTS, &Code](Msg msg, STModel[&RTS, &Code] m) {
      STModel[&RTS, &Code] r = STUpdate(msg, m); cur = just(r); return r;
    });
  startApp(app);
  str json = encodeMsg(appId, sourceEdit(text));
  int t0 = getNanoTime();
  requests(app, [json]);
  int tt = getNanoTime() - t0;
  STModel[&RTS, &Code] after = cur.val;
  str status = after.draft == nothing() ? "no draft <after.status>" : (after.status == [] ? "ok" : "<after.status>");
  return <tt, td, states, aligned, status>;
}

@synopsis{The replay experiment for b's program: for each n, a trace of `prefix` inputs then n more on the reference program; each variant is then applied on the state after the prefix.}
void runReplay(Bench[&RTS, &Code] b, Config cfg, int prefix = 10) {
  loc vdir = programDir + "<b.dir>/variants/<b.program>/";
  if (b.dir == "" || !exists(vdir)) {
    println("<b.name> <b.program>: no variants in <vdir> (run-variants.sh)");
    return;
  }
  list[str] names = sort([ f | str f <- listEntries(vdir), endsWith(f, ".<b.ext>") ]);
  for (int n <- cfg.p2Sizes) {
    <m, base> = pilotTrace(b, prefix, n);
    int old = size(branchFrom(m.trace, base));
    STModel[&RTS, &Code] sel = stSend(selectState("<base>"), m);
    list[int] totals = [];
    list[int] drafts = [];
    str rows = "";
    for (str v <- names) {
      str text = readFile(vdir + v);
      str variant = replaceLast(v, ".<b.ext>", "");
      &Code code = b.st.parser(text);
      for (int w <- [0..cfg.warmup]) replayOnce(b, sel, base, code, text, "<b.name>-replay");
      for (int r <- [0..cfg.runs]) {
        Replay x = replayOnce(b, sel, base, code, text, "<b.name>-replay");
        rows += "<cfg.commit>,<b.name>,<b.program>,<variant>,<n>,<r>,<x.total>,<x.draft>,<old>,<x.draftStates>,<x.aligned>,<x.status>\n";
        if (x.status == "ok") {
          totals += [x.total];
          drafts += [x.draft];
        }
      }
    }
    appendToFile(results + "perf-replay-<resultDSL(b.name)>.csv", rows);
    stDispose(b, m);
    str summary = totals == [] ? "no successful replay"
      : "edit <stats([ t / 1000 | t <- totals ], "us")>; buildDraft <stats([ t / 1000 | t <- drafts ], "us")>";
    println("replay <b.program> n=<n> (<size(names)> variants, <old> old states): <summary>");
  }
}

@synopsis{What a Perf<DSL> main runs for one program: the variants, the replay experiment, then the other measurements.}
void runParts(Bench[&RTS, &Code] b, Config cfg) {
  if ("variants" in cfg.parts) generateVariants(b, cfg.variants);
  if ("replay" in cfg.parts) runReplay(b, cfg);
  runBench(b, cfg);
}
