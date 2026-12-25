module ClosuresDiffer
import IO;
int selfCall() { int(int) fac = int(int k) { return k == 0 ? 1 : k * fac(k - 1); }; return fac(5); }
int selfGlobal() { shadowed2 = int(int k) { return k == 0 ? 1 : k * shadowed2(k - 1); }; return shadowed2(5); }
int later() { g = int() { return y; }; int y = 3; return g(); }
int laterInferred() { g = int() { return y; }; y = 3; return g(); }
list[int] loopCapture() { list[int()] fs = []; for (x <- [1,2,3]) { fs += [int() { return x; }]; } return [f() | f <- fs]; }
list[int] loopCapture2() { fs = [int() { return x; } | x <- [1,2,3]]; return [f() | f <- fs]; }
list[int] loopCapture3() { fs = for (int x <- [1,2,3]) append int() { return x; }; return [f() | f <- fs]; }
list[int] loopCapture4() { fs = for (<x, _> <- [<1,2>,<2,3>]) append int() { return x; }; return [f() | f <- fs]; }
list[int] loopCapture5() { list[int()] fs = []; z: if ([*_, int x, *_] := [1,2,3]) { fs += [int() { return x; }]; if (x < 3) fail z; } return [f() | f <- fs]; }
list[int] loopCapture9() { fs = [int() { return x + y; } | x <- [1,2], y <- [10,20]]; return [f() | f <- fs]; }
list[int] loopRange() { fs = [int() { return x; } | x <- [1..4]]; return [f() | f <- fs]; }
int kwClosure(int x = 1) { f = bool(int x) { return x?; }; return f(5) ? 1 : 0; }
// > selfCall();
// > selfGlobal();
// > later();
// > laterInferred();
// > loopCapture();
// > loopCapture2();
// > loopCapture3();
// > loopCapture4();
// > loopCapture5();
// > loopCapture9();
// > loopRange();
// > kwClosure();
