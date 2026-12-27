module Collide
import Base;
import Other;
import IO;
int shared2 = 3;
int a() = f(3);
int a2() = f(20);
int b() = state;
int c1() { state = 4; return state; }
int d() = Base::f(3);
int d2() = Other::f(3);
int d3() = Other::state;
int d6() = Other::nope(3);
int e() { shared = 4; return bump() * 10 + shared; }
int e2() { shared += 4; return bump() * 10 + shared; }
int e3() { fresh = 1; return fresh; }
int e4() { only += 1; return only; }
int l1() { int state = 8; return state; }
int l2(int f) = f + 1;
int l3() { f = 3; return f; }
int l4() { only = 8; { only += 1; } return only + Other::only; }
int m1() { if (only := 5) return 1; return 0; }
int m2() { if (int only := 9) return only; return 0; }
int m3() { if ([*_, only, *_] := [1,5,8]) return 1; return 0; }
// > a();
// > a2();
// > b();
// > c1();
// > d();
// > d2();
// > d3();
// > d6();
// > e();
// > e2();
// > e3();
// > e4();
// > l1();
// > l2(1);
// > l3();
// > l4();
// > m1();
// > m2();
// > m3();
// > only;
// > Other::shared;
