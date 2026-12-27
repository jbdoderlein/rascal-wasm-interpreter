module Functions
import IO;
import List;
data E = add(E l, E r) | lit(int n) | neg(E x) | mul(E l, E r, int w = 1);
int g = 0;
list[str] log = [];
int ev(add(E l, E r)) = ev(l) + ev(r);
int ev(lit(int n)) = n;
int ev(neg(E x)) = -ev(x);
default int ev(E x) = 999;
int ov(int x) { print("a<x>"); if (x > 2) fail; return 1; }
int ov(int x) { print("b<x>"); if (x > 4) fail ov; return 2; }
default int ov(int x) { print("c"); return 3; }
int ovs(int x) { g += 1; if (x > 0) fail; return g; }
default int ovs(int x) { g += 10; return g; }
int mix(int x) { try { g += 1; } catch: ; if (x > 1) fail; return 1; }
int mix(num x) = 2 when x > 2;
int mix(str s) = 3;
int noAlt(int x) = 1 when x > 5;
int whens(int x) = y when int y := x + 1, y > 3;
int whens(int x) = 0 when x < 0;
int whens2(list[int] l) = a * 10 + b when [*_, int a, *_, int b, *_] := l, a > b;
int whens3([*_, int a, *_, int b, *_]) { if (a + b < 7) fail; return a * 10 + b; }
default int whens3(list[int] l) = -1;
int lp([]) = 0;
int lp([int x]) = x;
int lp([int x, *int xs]) = x * lp(xs);
int lpat([*int a, int x, *int b]) { print(x); if (x < 3) fail; return size(a); }
default int lpat(list[int] l) = -1;
int two([*int a, *int b], [*int c, *int d]) { print(size(a) * 10 + size(c)); if (size(a) + size(c) < 3) fail; return 1; }
int strs("a") = 1;
int strs("b") = 2;
default int strs(str s) = 3;
int tup(<int a, str b>) = a;
int tup(<int a, int b>) = a + b;
int va(int x, int xs...) = x + size(xs);
int va2(str xs...) { r = 0; for (x <- xs) r += size2(x); return r; }
int size2(str s) = 1;
value va3(value xs...) = xs;
int kw(int x, int y = x + 1, int z = y * 2) = x * 100 + y * 10 + z;
int kw2(int x, int y = 1) { y += 1; return y? ? y : -y; }
int kw3(int x = 1) = x when x > 1;
default int kw3(int x = 7) = x * 10;
int kw4(int x, int y = eff()) { if (x > 0) fail; return y; }
default int kw4(int x, int y = eff()) = y;
int eff() { print("eff"); return 5; }
int kw5(int x, str s = 3) = x;
int kw6(int x = x) = x;
int kw7(int y = g) = y;
int kw8([*int a, int b], int c = b) = c;
int kw9(int x, bool b = x > 1 && int q := 3) = b ? 1 : 0;
int kwOut(int x = 1) = kwIn(x = x) + (x? ? 1 : 0);
int kwIn(int x = 5) = x? ? 100 : 0;
@memo int memo(int x) { print("m"); return x * 2; }
@memo
int fib(int n) = n < 2 ? n : fib(n - 1) + fib(n - 2);
int hof(int(int) f, int x) = f(f(x));
int inc(int x) = x + 1;
int useHof() = hof(inc, 3) * 100 + hof(int(int x) { return x * x; }, 3);
int comp() = (inc o inc)(3);
int choice() { f = inc; f = f + inc; return f(3); }
int varFun() { f = inc; g2 = f; return g2(1) + f(2); }
int varOv() { f = ov; return f(5); }
int cons() { f = lit; return ev(f(4)); }
value consNode(str s) = s(1, "a");
value locCall(loc l) = l(1, 2);
int gInc() { g += 1; return g; }
int gOrder() { g = 1; return g + gInc() * 10 + g * 100; }
int gOrder2() { g = 1; g += gInc() + gInc(); return g; }
int gOrder3() { g = 1; int x = g; gInc(); return x * 10 + g; }
int gThrow() { g = 50; log += ["x"]; throw "stop"; }
int gThrow2() { g = 60; return 1 / (g - g); }
int gTuple() { g = 0; <g, x> = <5, 6>; return g + x; }
int gTuple2() { g = 0; <g, x, g> = <5, 6, 7>; return g; }
int gTuple3() { g = 0; <g, log> = <5, 6>; return g; }
int gWrong() { g = "a"; return g; }
int gLoop() { for (g <- [1,2,3]) print(g); return g; }
int gMatch() { g = 3; if (g := 3) return 1; return 0; }
int gMatch2() { g = 3; if (int g := 4) return g; return 0; }
int gMatch3() { g = 3; if ([g, *_] := [3,4]) return 1; return 0; }
int gLocal() { int g = 9; g += 1; return g; }
int gShadowCall() { int g = 9; return gInc() * 100 + g; }
int gList() { log = []; log += ["a"]; log += ["b"]; log[0] = "c"; print(log); return size(log); }
int even(int n) = n == 0 ? 1 : odd(n - 1);
int odd(int n) = n == 0 ? 0 : even(n - 1);
int deep(int n) = n == 0 ? 0 : 1 + deep(n - 1);
int forever(int n) = 1 + forever(n + 1);
int catchDeep() { try { return forever(0); } catch: return -1; }
int listArg(list[int] l) { l += 1; return size(l); }
int listKeep() { l = [1]; listArg(l); return size(l); }
int listAlias() { l = [1]; m = l; m += 2; m[0] = 9; return size(l) * 10 + l[0]; }
int setAlias() { s = {1}; t = s; t += 1; t += 2; return size([*t]) * 10 + size([*s]); }
int selfAdd2() { int x = 2; x += x; x *= x; x -= x; return x; }
str selfAdd3() { str s = "a"; s += s; s = s; return s; }
void tst() { print("tst"); }
// > ev(add(lit(1), neg(lit(2))));
// > ev(mul(lit(1), lit(2)));
// > ov(1);
// > ov(3);
// > ov(5);
// > ovs(1);
// > g;
// > mix(1);
// > mix(3);
// > mix(2);
// > mix("a");
// > mix(true);
// > noAlt(1);
// > whens(1);
// > whens(3);
// > whens(-9);
// > whens2([1,2,3,2]);
// > whens2([1,2,3]);
// > whens3([1,2,3,5]);
// > whens3([1,2]);
// > lp([2,3,4]);
// > lp([]);
// > lpat([1,2,3]);
// > lpat([1,2]);
// > two([1,2],[3,4]);
// > strs("b");
// > strs("c");
// > tup(<1,"a">);
// > tup(<1,2>);
// > tup(<1,2.5>);
// > va(1);
// > va(1,2,3);
// > va(1,[2,3,4]);
// > va(1,"a");
// > va2("a","b");
// > va3(1,"a");
// > va3([1]);
// > kw(1);
// > kw(1, y=5);
// > kw(1, z=5);
// > kw(1, q=5);
// > kw(1, y="s");
// > kw2(1);
// > kw2(1, y=4);
// > kw3();
// > kw3(x=3);
// > kw3(x=1);
// > kw4(1);
// > kw4(0);
// > kw4(0, y=2);
// > kw5(1);
// > kw6();
// > kw6(x=3);
// > kw7();
// > kw8([1,2]);
// > kw9(1);
// > kw9(2);
// > kwOut();
// > kwOut(x=3);
// > memo(2);
// > memo(2);
// > fib(40);
// > useHof();
// > comp();
// > choice();
// > varFun();
// > varOv();
// > cons();
// > consNode("k");
// > locCall(|test:///a|);
// > gOrder();
// > gOrder2();
// > gOrder3();
// > gThrow();
// > <g, log>;
// > gThrow2();
// > g;
// > gTuple();
// > gTuple2();
// > gTuple3();
// > <g, log>;
// > gWrong();
// > gLoop();
// > g;
// > gMatch();
// > gMatch2();
// > gMatch3();
// > gLocal();
// > gShadowCall();
// > gList();
// > even(101);
// > deep(100);
// > forever(0);
// > catchDeep();
// > listKeep();
// > listAlias();
// > setAlias();
// > selfAdd2();
// > selfAdd3();
// > tst();
