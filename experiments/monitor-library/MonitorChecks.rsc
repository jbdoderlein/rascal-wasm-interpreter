module MonitorChecks
import util::Monitor;
import List;

bool valueBlock() = job("value", int(){ return 42; }) == 42;
bool messageStepper() = job("message", int(void(str,int) step){ step("first",2); return 42; },totalWork=2) == 42;
bool workStepper() = job("work", int(void(int) step){ step(2); return 42; },totalWork=2) == 42;
bool unitStepper() = job("unit", int(void() step){ step(); return 42; }) == 42;
bool voidBlocks() {
  int calls=0;
  voidJob("plain",void(){ calls += 1; });
  voidJob("message",void(void(str,int) step){ step("first",1); calls += 1; });
  voidJob("work",void(void(int) step){ step(1); calls += 1; });
  voidJob("unit",void(void() step){ step(); calls += 1; });
  return calls == 4;
}
bool listLoop() = loopJob([1,2,3],int(int x){ return x*2; }) == [2,4,6];
bool setLoop() = toSet(loopJob({1,2,3},int(int x){ return x*2; })) == {2,4,6};
bool voidLoops() {
  int total=0;
  loopVoidJob([1,2,3],void(int x){ total += x; });
  loopVoidJob({1,2,3},void(int x){ total += x; });
  return total == 12;
}
bool failure() {
  try { voidJob("failure",void(){ throw 7; }); }
  catch int n: { return n == 7 && jobEnd("failure") == 0; }
  return false;
}
