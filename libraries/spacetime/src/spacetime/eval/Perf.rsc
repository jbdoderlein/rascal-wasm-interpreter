module spacetime::eval::Perf

// Headless: the same DSL functions and scripted inputs (fixed seed), in two modes.
//   plain: the DSL alone, as plainApp builds it.
//   st:    the DSL in Spacetime, as App.rsc's `spacetime` builds it.
//
// loop: the salix app's request handler (makeApp's `rr`), driven as webApp and the
//   browser drive it. One action is the input's /msg request and every `send` command of
//   the responses sent back, first in first out (small-step QL: an answer and its doSteps
//   until the form is stable). Each request: parse the JSON payload, decode, update,
//   subs, render the whole view, diff it, write the response as JSON. Not included: the
//   HTTP server and the browser. Every action is timed with the trace size it ran on.
//   The input's message is encoded in the app's table as a `send` command is (the
//   browser would send the handle of a view handler instead); this is not timed.
//   Memory (st mode): the size of the trace, as the session image saved to disk, every
//   n/10 actions.
// p2: n inputs, then an edit on the state before them (headless STUpdate, no view).
//
// The rows are appended to results/perf-{loop,mem,p2}-<DSL>.csv; run-perf.sh writes the headers
// and machine.txt, and runs one JVM for each DSL.

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::core::Replay;
import spacetime::view::View;
import spacetime::core::Trace;

import salix::Core;
import salix::App;
import salix::Index;

import lang::json::IO;
import IO;
import List;
import Map;
import String;
import ValueIO;
import util::Benchmark;
import util::Maybe;
import util::Math;

public loc results = |project://spacetime/src/main/rascal/spacetime/eval/results/|;

@synopsis{The benchmark programs: programs/<dsl>/<program>.<ext>, written by programs/gen_programs.py.}
public loc programDir = |project://spacetime/src/main/rascal/spacetime/eval/programs/|;

list[str] programList(str s) = [ trim(x) | str x <- split(",", s), trim(x) != "" ];

@synopsis{What the harness needs to know of one DSL.}
data Bench[&RTS, &Code] = bench(
  str name,
  DSLContract[&RTS, &Code] plain,     // the DSL alone (its plainContract)
  DSLContract[&RTS, &Code] st,        // the DSL with its Spacetime contract
  &Code code,
  // the next input, from the current model and a pseudo-random number (fixed seed)
  Msg(&Code code, &RTS model, int rnd) input,
  // the edit of P2: the new source, from the code and the model where it is made
  str(&Code code, &RTS model) edit,
  // free what a model holds outside the JVM (Callysto: the python kernel)
  void(&RTS model) dispose = void(&RTS _) { return; },
  // which program of the DSL `code` is (the program column of the CSV files)
  str program = "example",
  // for the variants (Variants.rsc): the program's folder under programs/ and its file
  // extension, the sorts whose subtrees may be mutated, and what of a state tells two
  // runs apart (the whole state, unless it holds what differs on every run)
  str dir = "",
  str ext = "",
  set[str] mutable = {},
  value(&RTS model) observe = value(&RTS m) { return m; }
);

data Config = config(str commit, int warmup, int runs, int n, list[int] p2Sizes, set[str] parts,
                     int variants = 10);

Config parseConfig(str commit, int warmup, int runs, int n, str p2, str parts, int variants = 10)
  = config(commit, warmup, runs, n, [ toInt(trim(s)) | str s <- split(",", p2), trim(s) != "" ],
           { trim(s) | str s <- split(",", parts) }, variants = variants);

// ------------------------------------------------------------------ random numbers

@synopsis{The i-th number of a fixed linear congruential sequence: the same inputs on every run.}
int rnd(int i) = (((i + 1) * 1103515245 + 12345) % 2147483648) / 65536;

// ------------------------------------------------------------------ salix runtime

@synopsis{Run init or update as the salix runtime does, and drop the commands it sends.}
&T exec(&T() init) = execute(init)[1];
&T exec(Msg msg, &T(Msg, &T) update, &T model) = execute(msg, update, model)[1];

@synopsis{The messages that commands send back, as the browser would (with their mappings).}
list[Msg] sentBy(list[Cmd] cmds) = [ applyMaps(c.handle, decode(c.handle, #Msg)) | Cmd c <- cmds, c.name == "send" ];

@synopsis{Run `msgs`, then what they send, first in first out, until nothing is sent any more.}
&T drain(list[Msg] msgs, &T(Msg, &T) update, &T model) {
  while (msgs != []) {
    <cmds, model> = execute(msgs[0], update, model);
    msgs = msgs[1..] + sentBy(cmds);
  }
  return model;
}

// ------------------------------------------------------------------ st mode, headless (p2)

alias ST[&RTS, &Code] = STModel[&RTS, &Code];

&RTS headOf(STModel[&RTS, &Code] m) = m.trace.states[m.trace.head].rts;

STModel[&RTS, &Code] stInit(Bench[&RTS, &Code] b) {
  <cmds, m> = execute(wrapModel(b.code, b.st));
  return drain(sentBy(cmds), STUpdate, m);
}

@synopsis{One message to Spacetime; what it sends is dropped (a paused program, or a test of a run left halfway).}
STModel[&RTS, &Code] stSend(Msg msg, STModel[&RTS, &Code] m) {
  m = exec(msg, STUpdate, m);
  return m;
}

@synopsis{One input to the running program, and all that it sends itself (selfMessage), as in the browser.}
STModel[&RTS, &Code] stStep(Bench[&RTS, &Code] _, Msg msg, STModel[&RTS, &Code] m)
  = drain([subMessage(msg)], STUpdate, m);

STModel[&RTS, &Code] stRun(Bench[&RTS, &Code] b, int n, STModel[&RTS, &Code] m) {
  for (int i <- [0..n]) m = stStep(b, b.input(b.code, headOf(m), rnd(i)), m);
  return m;
}

void stDispose(Bench[&RTS, &Code] b, STModel[&RTS, &Code] m) {
  for (int i <- m.trace.states) b.dispose(m.trace.states[i].rts);
  if (just(Draft[&RTS, Msg, &Code] d) := m.draft) {
    for (int i <- d.states) b.dispose(d.states[i].rts);
  }
}

// ------------------------------------------------------------------ measures

@synopsis{The size of the session image, as `saveImage` writes it.}
int imageSize(STModel[&RTS, &Code] m, str appId) {
  loc f = results + "tmp-session-<appId>.img";
  writeBinaryValueFile(f, image(m.trace, m.draft, m.selected, m.paused));
  int s = getFileLength(f);
  remove(f);
  return s;
}

// ------------------------------------------------------------------ the salix loop

@synopsis{The JSON payload the browser sends back for a handle (salix.js, sendMessage).}
str payload(Handle h) = asJSON(("type": "nothing", "id": h.id, "maps": intercalate(";", h.maps)));

@synopsis{The payload of a message encoded in the app's table, as a `send` command encodes it.}
str encodeMsg(str appId, Msg msg) {
  switchTo(appId);
  Handle h = encode(msg);
  switchFrom(appId);
  return payload(h);
}

@synopsis{What webApp does for a response: write it as JSON. Returns the payloads its `send` commands make the browser send back.}
list[str] respond(SalixResponse r) {
  asJSON(("commands": r.cmds, "subs": r.subs, "patch": r.patch));
  return [ payload(c.handle) | Cmd c <- r.cmds, c.name == "send" ];
}

@synopsis{Requests to /msg, first in first out, with what each one sends back, until nothing is sent any more. Returns how many there were.}
int requests(SalixApp[&T] app, list[str] todo) {
  int count = 0;
  while (todo != []) {
    SalixResponse r = app.rr(message(parseJSON(#map[str,value], todo[0])));
    todo = todo[1..] + respond(r);
    count += 1;
  }
  return count;
}

@synopsis{The page load: GET / (boot), then /init (begin), then what init sends.}
void startApp(SalixApp[&T] app) {
  app.rr(boot());
  requests(app, respond(app.rr(begin())));
}

alias Sample = tuple[int step, int nodes, int requests, int ns];
alias MemSample = tuple[int step, int nodes, int image];
alias LoopRun = tuple[list[Sample] samples, list[MemSample] mem];

@synopsis{n actions on a fresh app, each one timed; the memory every `memEvery` actions.}
@description{
  `makeApp` keeps its model to itself: the init and update given to it also keep it in
  `cur`, to draw the next input from it and to measure the trace. The app id is new for
  each run, so that each run starts with an empty encoding table.
}
LoopRun loopRun(Bench[&RTS, &Code] b, str mode, int n, int memEvery, str appId) {
  if (mode == "plain") {
    Maybe[&RTS] cur = nothing();
    SalixApp[&RTS] app = makeApp(appId,
      &RTS() { &RTS m = b.plain.init(b.code); cur = just(m); return m; },
      withIndex(appId, appId, partial(b.plain.view, b.code)),
      &RTS(Msg msg, &RTS m) { &RTS r = b.plain.update(msg, b.code, m); cur = just(r); return r; });
    startApp(app);
    list[Sample] samples = [];
    for (int i <- [0..n]) {
      str json = encodeMsg(appId, b.input(b.code, cur.val, rnd(i)));
      int t0 = getNanoTime();
      int reqs = requests(app, [json]);
      samples += [<i, -1, reqs, getNanoTime() - t0>];
    }
    b.dispose(cur.val);
    return <samples, []>;
  }
  Maybe[STModel[&RTS, &Code]] cur = nothing();
  STModel[&RTS, &Code]() init = wrapModel(b.code, b.st);
  SalixApp[STModel[&RTS, &Code]] app = makeApp(appId,
    STModel[&RTS, &Code]() { STModel[&RTS, &Code] m = init(); cur = just(m); return m; },
    withIndex("SpaceTime", appId, STView, css = ["/spacetime/spacetime.css"], scripts = ["/spacetime/layout.js"]),
    STModel[&RTS, &Code](Msg msg, STModel[&RTS, &Code] m) {
      STModel[&RTS, &Code] r = STUpdate(msg, m); cur = just(r); return r;
    });

  startApp(app);
  list[Sample] samples = [];
  list[MemSample] mem = [<0, size(cur.val.trace.states), imageSize(cur.val, appId)>];
  for (int i <- [0..n]) {
    int nodes = size(cur.val.trace.states);
    str json = encodeMsg(appId, subMessage(b.input(b.code, headOf(cur.val), rnd(i))));
    int t0 = getNanoTime();
    int reqs = requests(app, [json]);
    samples += [<i, nodes, reqs, getNanoTime() - t0>];
    if ((i + 1) % memEvery == 0) {
      mem += [<i + 1, size(cur.val.trace.states), imageSize(cur.val, appId)>];
    }
  }
  stDispose(b, cur.val);
  return <samples, mem>;
}

@synopsis{P2: n inputs, then an edit on the state before them: the time of the replay of their future in a draft.}
int p2(Bench[&RTS, &Code] b, int n) {
  STModel[&RTS, &Code] m = stInit(b);
  int base = m.trace.head;
  str newSource = b.edit(b.code, headOf(m));
  m = stRun(b, n, m);
  m = stSend(selectState("<base>"), m);
  int t0 = getNanoTime();
  m = stSend(sourceEdit(newSource), m);
  int t = getNanoTime() - t0;
  if (m.draft == nothing() || m.status != []) {
    println("  WARNING <b.name> P2 n=<n>: no draft, status <m.status>");
  }
  stDispose(b, m);
  return t;
}

// ------------------------------------------------------------------ protocol

@synopsis{W runs that are not measured, then R measured runs; returns the measured ones.}
list[&T] repeatRuns(Config cfg, &T() run) {
  for (int _ <- [0..cfg.warmup]) run();
  return [ run() | int _ <- [0..cfg.runs] ];
}

real med(list[int] xs) = pctl(xs, 50);

real pctl(list[int] xs, int p) {
  list[int] s = sort(xs);
  real pos = (size(s) - 1) * p / 100.0;
  int lo = floor(pos);
  int hi = min(lo + 1, size(s) - 1);
  return s[lo] + (s[hi] - s[lo]) * (pos - lo);
}

str stats(list[int] xs, str unit)
  = "median <round(med(xs))> <unit>, IQR <round(pctl(xs, 25))>..<round(pctl(xs, 75))>";

public str resultDSL(str name) = name == "small-step Logo" ? "SmallStepLogo" : name;

void appendRow(str file, list[value] cols) {
  appendToFile(results + file, intercalate(",", [ "<c>" | value c <- cols ]) + "\n");
}

void runBench(Bench[&RTS, &Code] b, Config cfg) {
  println("== <b.name>: warm-up <cfg.warmup>, runs <cfg.runs>");
  if ("loop" in cfg.parts) {
    int memEvery = max(1, cfg.n / 10);
    // the warm-up runs are shorter: they only have to compile the code
    int warmN = min(cfg.n, 1000);
    for (str mode <- ["plain", "st"]) {
      for (int w <- [0..cfg.warmup]) loopRun(b, mode, warmN, warmN, "<b.name>-<mode>-w<w>");
      list[int] first = [];
      list[int] last = [];
      for (int r <- [0..cfg.runs]) {
        LoopRun lr = loopRun(b, mode, cfg.n, memEvery, "<b.name>-<mode>-<r>");
        str pre = "<cfg.commit>,<b.name>,<b.program>,<mode>,<r>";
        appendToFile(results + "perf-loop-<resultDSL(b.name)>.csv",
          ( "" | it + "<pre>,<s.step>,<s.nodes>,<s.requests>,<s.ns>\n" | Sample s <- lr.samples ));
        appendToFile(results + "perf-mem-<resultDSL(b.name)>.csv",
          ( "" | it + "<pre>,<x.step>,<x.nodes>,<x.image>\n" | MemSample x <- lr.mem ));
        first += [ s.ns | Sample s <- lr.samples, s.step < memEvery ];
        last += [ s.ns | Sample s <- lr.samples, s.step >= cfg.n - memEvery ];
      }
      println("loop <mode> <b.program> n=<cfg.n>: first <memEvery> actions <stats([ x / 1000 | x <- first ], "us")>; last <memEvery> <stats([ x / 1000 | x <- last ], "us")>");
    }
  }
  if ("p2" in cfg.parts) {
    for (int n <- cfg.p2Sizes) {
      list[int] rs = repeatRuns(cfg, int() { return p2(b, n); });
      for (int r <- index(rs)) appendRow("perf-p2-<resultDSL(b.name)>.csv", [cfg.commit, b.name, b.program, n, r, rs[r] / 1000000.0]);
      println("P2 <b.program> n=<n>: <stats([ x / 1000 | x <- rs ], "us")>");
    }
  }
}
