module BenchmarkChecks
import util::Benchmark;

bool wallEpoch() = realTime() > 1700000000000 && getMilliTime() > 1700000000000;
bool monotonic() {
    int before = getNanoTime();
    return getNanoTime() >= before;
}
int calls = 0;
void action() { calls += 1; }
int measured(void() block) { block(); return 7; }
bool wallHelper() = realTimeOf(action) >= 0 && calls == 1;
bool customBenchmark() = benchmark(("first":action,"second":action),measured)
    == ("first":7,"second":7) && calls == 3;
bool defaultBenchmark() {
    map[str,num] result = benchmark(("third":action));
    return result["third"] >= 0 && calls == 4;
}
bool threadCpu() = cpuTimeOf(action) >= 0 && calls == 5;
bool threadUser() = userTimeOf(action) >= 0 && calls == 6;
bool threadSystem() = systemTimeOf(action) >= 0 && calls == 7;
bool cpuNonnegative() = cpuTime() >= 0 && userTime() >= 0 && systemTime() >= 0;
