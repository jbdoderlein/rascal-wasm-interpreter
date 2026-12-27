module CaptureFunctions
import IO;
import List;
int global1 = 5;
int helper(int n) = n * 1000;
int over(str s) = 1;
int simple(int a) { int h(int b) = a + b; return h(1) * 10 + h(2); }
int recursive(int a) { int fac(int n) { if (n <= 1) return a; return n * fac(n - 1); } return fac(5); }
bool mutual(int n) { bool ev(int k) = k == 0 ? true : od(k - 1); bool od(int k) = k == 0 ? false : ev(k - 1); return ev(n); }
int tooEarly(int n) { int a(int k) = b(k) + 1; int r = a(n); int b(int k) = k; return r; }
int overloads(value v) { int h(int n) = 1; int h(str s) = 2; default int h(value x) = 3; return h(v); }
int patterns(list[int] l) { int len([]) = 0; int len([int x, *int xs]) = 1 + len(xs); return len(l); }
int overGlobal() { int over(int n) = 2; return over("s") * 10 + over(4); }
int hideGlobal() { int helper(int n) = n; return helper(3); }
int hideAfter() { { int helper(int n) = n; helper(3); } return helper(3); }
int blocks(bool b) { if (b) { int h() = 1; return h(); } else { int h() = 2; return h(); } }
list[int] inLoop() { list[int()] fs = []; for (x <- [1,2,3]) { int h() = x; int y = x; int k() = y; fs += [h, k]; } return [f() | f <- fs]; }
int loopRepeats() { int r = 0; for (x <- [1,2,3]) { int h(int n) { if (n == 0) return x; return h(n - 1); } r += h(3); } return r; }
int defaults(int a) { int h(int b, int k = a + b) { a += 1; return b * k; } return h(2) * 100 + h(2) * 10 + h(2, k = 1); }
int defaults2() { int h(int k = 3) = k? ? 1 : 0; return h() * 10 + h(k = 3); }
int mutates() { int c = 0; void up() { c += 1; } void up(int n) { c += n; } up(); up(5); c *= 2; up(); return c; }
int guards(int a) { int h(int n) = 1 when n > a; default int h(int n) = 2; a += 1; return h(3) * 10 + h(4); }
int failing() { int h(int n) { if (n <= 2) return 1; fail; } int h(int n) { if (n > 3) fail h; return 2; } default int h(int n) = 3; return h(1) * 100 + h(3) * 10 + h(9); }
int memos() { int c = 0; @memo int h(int n) { c += 1; return n; } h(1); h(1); h(2); return c; }
int asValue() { int h(int n) = n + 1; int(int) f = h; g = h; return f(1) + g(2) + ([5,6] | it | 1 := 1)[0]; }
list[int] sorted(bool up) { bool less(int a, int b) = up ? a < b : a > b; return sort([3,1,2], less); }
list[int] sorted2(bool up) = sort([3,1,2], bool(int a, int b) { return up ? a < b : a > b; });
int(int) returned(int a) { int h(int n) { a += n; return a; } return h; }
int useReturned() { f = returned(10); g = returned(100); f(1); g(1); return f(1) * 1000 + g(1); }
int nestedDeep(int a) { int f1(int b) { int f2(int c) { int f3(int d) { a += 1; return a + b + c + d; } return f3(c) + f3(b); } return f2(b) + a; } return f1(2) + a; }
int parameterName(int h) { { int h(int n) = n; h(3); } return h; }
int shadowed3(int h) { int h(int n) = n; return h(3); }
int variableFirst() { int h = 3; int h(int n) = n; return 1; }
int functionFirst() { int h(int n) = n; int h = 3; return h; }
int assignFunction() { int h(int n) = n; h = 3; return h; }
int globals() { int g() { global1 += 1; return global1; } g(); return g(); }
value generic(&T v) { list[&T] h(&T a) = [a, v]; return h(v); }
&T generic2(&T v, &T(&T) f) { &T twice(&T a) = f(f(a)); return twice(v); }
int constructors() { data1 = 3; int h(<int a, int b>) = a * data1 + b; return h(<4, 5>); }
int conditional(bool b) { if (b) int h() = 1; return 2; }
int typedPattern(value v) { int h(list[int] l) = 1; int h(list[value] l) = 2; return h([1]) * 10 + h(["a"]); }
int throwing() { int h(int n) { throw n; } int r = 0; for (i <- [1,2]) { try { int z = i; int k() = h(z); k(); } catch int n: r += n; } return r; }
str overStr() { str h(int n) = "<n>"; str h(str s) { str r = ""; for (i <- [0..2]) { r += s + h(i); } return r; } return h("a"); }
int unknownArg() { int h(int n) = n; return h("s"); }
int own(int n) { int own(int k) = k + n; return own(1); }
int visitIn(value v) { int c = 0; void tick(int n) { c += n; } visit (v) { case int n: tick(n); } return c; }
int many() { int c = 0; int step(int n) { int d = n; void inner() { c += d; } inner(); return c; } for (i <- [0..2000]) step(i); return c; }
// > simple(3);
// > recursive(2);
// > mutual(10);
// > mutual(7);
// > tooEarly(1);
// > overloads(1);
// > overloads("s");
// > overloads(true);
// > patterns([1,2,3]);
// > overGlobal();
// > hideGlobal();
// > hideAfter();
// > blocks(true);
// > blocks(false);
// > inLoop();
// > loopRepeats();
// > defaults(1);
// > defaults2();
// > mutates();
// > guards(2);
// > failing();
// > memos();
// > asValue();
// > sorted(true);
// > sorted(false);
// > sorted2(true);
// > sorted2(false);
// > useReturned();
// > nestedDeep(1);
// > parameterName(4);
// > shadowed3(4);
// > variableFirst();
// > functionFirst();
// > assignFunction();
// > globals();
// > global1;
// > generic(3);
// > generic("x");
// > generic2(3, int(int n) { return n * 2; });
// > constructors();
// > conditional(true);
// > typedPattern(1);
// > throwing();
// > overStr();
// > unknownArg();
// > own(4);
// > visitIn([1,[2,3]]);
// > many();
