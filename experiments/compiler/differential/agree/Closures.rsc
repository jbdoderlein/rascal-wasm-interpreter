module Closures
import IO;
list[int] loopCapture6() { list[int()] fs = []; int i = 0; while (i < 3) { int j = i; fs += [int() { return j; }]; i += 1; } return [f() | f <- fs]; }
list[int] loopCapture7() { list[int()] fs = []; switch([1,2,3]) { case [*_, int x, *_]: { fs += [int() { return x; }]; if (x < 3) fail; } } return [f() | f <- fs]; }
list[int] loopCapture8() { fs = (([] | it + [int() { return x; }] | x <- [1,2,3])); return [f() | f <- fs]; }
int counter() { int c = 0; void() inc = void() { c += 1; }; inc(); inc(); return c; }
int() mk() { int c = 0; return int() { c += 1; return c; }; }
int useMk() { f = mk(); g = mk(); f(); f(); return f() * 10 + g(); }
int nested(int a) { int h(int b) { a += b; return a; } h(1); h(2); return a; }
int nestedRec(int a) { int h(int b) = b == 0 ? a : h(b - 1) + 1; return h(4); }
int kwClosure(int x = 1) { f = bool(int x) { return x?; }; return f(5) ? 1 : 0; }
int kwClosure2(int x = 1) { f = bool() { return x?; }; return f() ? 1 : 0; }
int kwShadow(int x = 1) { { int x = 5; return x? ? 1 : 0; } }
int paramCapture(int x) { f = int() { return x; }; return f() + f(); }
int curried(int x) { f = int(int)(int y) { return int(int z) { return x * 100 + y * 10 + z; }; }; return f(2)(3); }
int inClosure() { f = int(int n) { int y = n; while (y < 10) { y += 3; if (y == 8) break; } return y; }; return f(2) * 100 + f(1); }
int defClosure() { f = int(int n, int m = n + 1) { return n * m; }; return f(3) * 100 + f(3, m = 1); }
int blockShadow() { int x = 1; f = int() { int x = 9; x += 1; return x; }; return f() * 10 + x; }
int visitClosure() { int s = 0; f = int(int d) { visit([1,2,3]) { case int n: s += n * d; } return s; }; f(1); f(2); return s; }
// > loopCapture6();
// > loopCapture7();
// > loopCapture8();
// > counter();
// > useMk();
// > nested(1);
// > nestedRec(1);
// > kwClosure(x=2);
// > kwClosure2();
// > kwClosure2(x=2);
// > kwShadow();
// > kwShadow(x=2);
// > paramCapture(4);
// > curried(1);
// > inClosure();
// > defClosure();
// > blockShadow();
// > visitClosure();
