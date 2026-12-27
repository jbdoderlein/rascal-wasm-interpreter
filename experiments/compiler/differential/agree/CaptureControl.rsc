module CaptureControl
import IO;
import List;
data E = lit(int n) | add(E l, E r) | neg(E e) | boom(str s);
list[int()] saved = [];
void keepIt(int() f) { saved += [f]; }
list[int] flush() { r = [f() | f <- saved]; saved = []; return r; }
E ex() = add(lit(1), add(neg(lit(2)), lit(3)));
int visitCount(E e) { int n = 0; f = void(int k) { n += k; }; visit (e) { case lit(int k): f(k); } return n; }
int visitKeep(E e) { visit (e) { case lit(int k): { int j = k * 2; keepIt(int() { return k * 100 + j; }); } } return 1; }
int visitKeep2(E e) { visit (e) { case lit(int k): keepIt(int() { return k; }); case neg(x): keepIt(int() { return lit(m) := x ? m : 0; }); } return 1; }
E visitRewrite(E e) { int c = 10; int next() { c += 1; return c; } return visit (e) { case lit(int k) => lit(k * next()) }; }
E visitInsert(E e) { int c = 0; f = E(int k) { c += k; return lit(c); }; return visit (e) { case lit(int k): { int z = k; g = int() { return z; }; if (z != 2) insert f(g()); fail; } }; }
int visitReturn(E e) { int q = 4; visit (e) { case lit(int k): { int q = k; g = int() { return q; }; if (k == 2) return g(); } } return q; }
int visitBreak(E e) { int q = 4; for (i <- [1,2]) { visit (e) { case lit(int k): { int q = k; g = int() { return q; }; if (g() == 2) break; } } } h = int() { return q; }; return h(); }
E visitClosureInsert(E e) { return visit (e) { case lit(int k): { f = void() { insert lit(k + 1); }; f(); } }; }
int visitList() { visit ([1,2,3]) { case [*int a, int b, *int c]: { keepIt(int() { return size(a) * 10 + b; }); if (b >= 3) return 2; fail; } } return 1; }
int nestedVisit(E e) { int s = 0; visit (e) { case add(l, r): { int d = 1; h = void() { s += d; }; visit (l) { case lit(_): { d += 1; h(); } } h(); } } return s; }
int switchKeep(value v) { switch (v) { case int x: { keepIt(int() { return x; }); x += 1; } case str s: { keepIt(int() { return size(s); }); } default: { int z = 9; keepIt(int() { return z; }); } } return 1; }
int size(str s) = s == "" ? 0 : 5;
int switchFail() { switch ([1,2,3]) { case [*int a, int b, *int c]: { int k = b; keepIt(int() { return k * 100 + b; }); if (b >= 3) return 2; fail; } } return 1; }
int switchReturn(int n) { int q = 1; switch (n) { case 1: { int q = 5; f = int() { return q; }; return f(); } case int m: { f = int() { return q + m; }; return f(); } } }
int switchFlat(value v) { switch (v) { case int x: int y = x; case str s: f = 3; } return 1; }
int switchTwice(list[int] l) { switch (l) { case [*int a, int b, *int c]: int y = b; } return 1; }
int tryCatch() { int q = 1; try { int q = 2; f = int() { return q; }; f(); throw "x"; } catch str s: { g = int() { return q; }; return g() * 10 + size(s); } return 0; }
int tryDeep() { int q = 1; int r = 0; for (i <- [1,2,3]) { try { int q = i * 10; f = int() { if (q > 10) throw q; return q; }; r += f(); } catch int n: { g = int() { return q + n; }; r += g(); } } h = int() { return q; }; return r * 10 + h(); }
int tryKeep() { for (i <- [1,2]) { try { throw i; } catch int n: { keepIt(int() { return n * 10 + i; }); } } return 1; }
int tryPattern() { try { throw [1,2,3]; } catch [*int a, int b, *int c]: { keepIt(int() { return b; }); if (b >= 3) return 2; fail; } return 1; }
int tryFinally() { int q = 1; int log = 0; try { int q = 7; f = void() { log += q; }; f(); return log; } catch int n: ; finally { g = void() { log += q * 100; }; g(); keepIt(int() { return log; }); } }
int tryBreak() { int q = 1; for (i <- [1,2,3]) { try { int q = i; f = int() { return q; }; if (f() == 2) break; else continue; } catch int n: ; finally { q += 1; } } g = int() { return q; }; return g(); }
int tryNested() { int q = 1; try { int a = 1; f = int() { return a; }; try { int b = f(); g = int() { throw b; }; g(); } catch str s: return 5; } catch int n: { h = int() { return q * 100 + n; }; return h(); } return 0; }
int tryIndex() { list[int] l = [1]; f = int(int i) { return l[i]; }; int r = 0; for (i <- [0,1,2]) { try { int w = f(i); k = int() { return w; }; r += k(); } catch IndexOutOfBounds(int n): { r += n * 10; } } l += [5]; return r + f(1); }
int throwOut() { int q = 1; f = int(int n) { if (n == 0) throw "zero"; return q / n; }; return f(0); }
int divide() { int q = 1; f = int(int n) { q += 1; return q / n; }; f(1); return f(0); }
int noMatch() { int q = 1; int(int) f = int(int n) { return n + q; }; value v = "s"; return f(v); }
int missing() { int q = 1; f = int(int n) { if (n == q) return 2; }; return f(3); }
int wrongType() { int q = 1; f = void() { q = "s"; }; f(); return q; }
int undefinedYet() { f = int() { return later1; }; int r = f(); int later1 = 3; return r; }
int unsetRead() { int u; f = int() { return u; }; return f(); }
int unsetAdd() { int u; f = void() { u += 1; }; f(); return u; }
int redeclared() { int x = 1; f = int() { return x; }; int x = 2; return f(); }
int appendIn() { r = for (x <- [1,2,3]) { f = void() { append x * 2; }; f(); append x; }; return size(r) * 100 + r[0]; }
list[int] appendOwn() { f = list[int](int n) { r = for (i <- [0..n]) { int j = i; g = int() { return j; }; append g(); } return r; }; return f(3) + f(1); }
int equality() { int c = 0; f = bool() { c += 1; return true; }; b = f() <==> f(); d = f() ==> f(); e = !f() || f(); return c; }
int scopeNot() { if (!(int x := "s"), f := int() { return 3; }) return f(); return 0; }
int ordered() { int q = 1; f = int() { q *= 2; return q; }; return q + f() + q + f() + q; }
value orderedList() { int q = 1; f = int() { q *= 2; return q; }; return [q, f(), q, f(), q]; }
value negative() { if (<int x, 3> !:= <1, 2>) { f = int() { return 3; }; return f(); } return 0; }
value otherwise1() { int q = 1; map[int,int] m = (1:2); f = int(int k) { return m[k] ? q; }; m[5] = 6; q = 9; return [f(1), f(5), f(7)]; }
value tupleTarget() { int a = 1; int b = 2; f = int() { return a * 10 + b; }; <a, b> = <b, a>; <c, d> = <7, 8>; g = int() { return c * 10 + d; }; <c, d> = <d, c>; return <f(), g()>; }
data P = p(int x, int y);
value fieldTarget() { P v = p(1, 2); f = void(int n) { v.x = n; }; f(5); v.y += 1; g = P() { return v; }; return g(); }
value nestedIndex() { map[str, list[int]] m = ("a" : [1,2]); f = void(int i) { m["a"][i] = 7; }; f(1); m["a"][0] += 1; m["b"] = []; return m; }
// > visitCount(ex());
// > visitKeep(ex());
// > flush();
// > visitKeep2(ex());
// > flush();
// > visitRewrite(ex());
// > visitInsert(ex());
// > visitReturn(ex());
// > visitBreak(ex());
// > visitClosureInsert(ex());
// > visitList();
// > flush();
// > nestedVisit(ex());
// > switchKeep(3);
// > switchKeep("abc");
// > switchKeep(true);
// > flush();
// > switchFail();
// > flush();
// > switchReturn(1);
// > switchReturn(8);
// > switchFlat(3);
// > switchTwice([1,2]);
// > tryCatch();
// > tryDeep();
// > tryKeep();
// > flush();
// > tryPattern();
// > flush();
// > tryFinally();
// > flush();
// > tryBreak();
// > tryNested();
// > tryIndex();
// > throwOut();
// > divide();
// > noMatch();
// > missing();
// > wrongType();
// > undefinedYet();
// > unsetRead();
// > unsetAdd();
// > redeclared();
// > appendIn();
// > appendOwn();
// > equality();
// > scopeNot();
// > ordered();
// > orderedList();
// > negative();
// > otherwise1();
// > tupleTarget();
// > fieldTarget();
// > nestedIndex();
