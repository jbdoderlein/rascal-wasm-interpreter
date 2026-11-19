module spacetime::eval::ProfileP2

// P2 of Perf, cut in two so that only the replay is profiled. In the REPL:
//   import spacetime::eval::ProfileP2;
//   p = prepare(10000);          // the n inputs (not profiled; ~40 s at 10000)
//   :set profiling true
//   replay(p);                   // the edit on the first state: the whole sourceEdit
//   draftOnly(p);                // or buildDraft alone, without the VM around it
//   :set profiling false
// `p` can be reused: replay and draftOnly do not change it.

import spacetime::eval::Perf;
import spacetime::eval::PerfQL;
import spacetime::demo::ql::Env;
import spacetime::VM;
import spacetime::core::Replay;
import spacetime::core::Trace;
import spacetime::core::Contract;

import IO;
import List;
import Map;
import util::Maybe;
import util::Benchmark;

alias QLModel = STModel[Model, start[Form]];
alias Prep = tuple[QLModel m, int base, str newSource];

@synopsis{n inputs from a fresh model, then the first state selected, as in P2 before the timed edit.}
Prep prepare(int n) {
  b = qlBench();
  QLModel m = stInit(b);
  int base = m.trace.head;
  str newSource = b.edit(b.code, headOf(m));
  m = stRun(b, n, m);
  m = stSend(selectState("<base>"), m);
  println("prepared: <size(m.trace.states)> states");
  return <m, base, newSource>;
}

@synopsis{The timed part of P2: the edit, through the VM.}
void replay(Prep p) {
  int t0 = getNanoTime();
  QLModel m = stSend(sourceEdit(p.newSource), p.m);
  println("sourceEdit: <(getNanoTime() - t0) / 1000000> ms, draft <m.draft != nothing()>, status <m.status>");
}

@synopsis{buildDraft alone (parse included).}
void draftOnly(Prep p) {
  b = qlBench();
  int t0 = getNanoTime();
  d = buildDraft(b.st, p.m.trace, p.base, b.st.parser(p.newSource));
  println("buildDraft: <(getNanoTime() - t0) / 1000000> ms, <size(d.states)> draft states, <size(branchFuture(p.m.trace, p.base))> on the old branch");
}
