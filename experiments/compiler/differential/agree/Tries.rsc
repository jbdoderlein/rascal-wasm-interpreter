module Tries

import Exception;

data T = leaf(int v) | branch(T l, T r);
data E = mine(int n) | other(str s);
public T t0 = branch(leaf(1), branch(leaf(2), leaf(3)));

int simple(int n) { try { if (n > 0) throw mine(n); return -1; } catch mine(int k): return k * 2; }
int order(int n) { r = 0; try { r += 1; if (n == 1) throw mine(1); if (n == 2) throw other("x"); r += 10; } catch mine(_): r += 100; catch other(str s): { r += 1000; } finally { r += 10000; } return r; }
list[int] keeps() { xs = [1]; try { xs += 2; xs += [3, 4 / 0]; } catch ArithmeticException(_): xs += 5; return xs; }
int keeps2() { int x = 6; try { x /= 0; } catch ArithmeticException(_): x += 1; return x; }
map[str, int] keeps3() { m = ("a": 1); try { m["b"] = 2; m["c"] = [1][5]; } catch IndexOutOfBounds(int i): m["i"] = i; return m; }
str keeps4() { value v = "a"; s = "x"; try { s += "y"; throw s; } catch str q: { s += q; } return s; }
set[int] keeps5() { set[int] s = {1}; try { s += 2; s += {3, 1}; s -= {1 / 0}; } catch: s += 9; return s; }
int fails(int n) { try throw [1, 2, 3]; catch [*int x, int y, *int z]: { if (y < n) fail fails; return y; } catch list[int] q: return 100; }
int fin(int n) { try { return 1; } catch mine(_): ; finally { if (n == 0) return 2; } }
list[int] loops() { r = []; for (i <- [0 .. 6]) { try { if (i == 1) continue; if (i == 4) break; if (i == 2) throw i; r += i; } catch int j: { r += 100 + j; if (j == 2) continue; } finally r += 50; r += 7; } return r; }
T inVisit(T t) = visit (t) { case leaf(int v): { try { if (v == 2) insert leaf(20); if (v == 3) throw 3; if (v == 1) fail; } catch int k: insert leaf(k * 100); } case leaf(1) => leaf(-1) };
int visitIn(T t) { n = 0; try { visit (t) { case leaf(int v): { n += v; if (v == 2) throw "stop"; if (v == 1) n += 5; } } } catch str s: n += size(s); return n; }
int visitRet(T t) { try { visit (t) { case leaf(int v): if (v == 2) return v; } } catch: return 5; finally { visit (t) { case leaf(3): return 33; } } return 9; }
int size(str s) = 40;
int nested(int n) { r = 0; try { try { if (n == 0) throw mine(0); if (n == 1) throw 5; r += 1; } catch mine(_): { r += 10; throw other("again"); } finally r += 100; } catch other(_): r += 1000; catch int i: r += 10000 * i; return r; }
int uncaught() { try throw mine(4); catch other(_): return 1; }
int failing(int n) { try { if (n == 1) fail failing; } catch: return 0; return 1; }
default int failing(int n) = 77;
int fromFin() { for (i <- [1, 2, 3]) { try { throw i; } catch int j: return j; finally { if (i < 3) continue; } } return 9; }
int thrownIn() { try { throw 1; } catch int i: throw i + 1; }
int outer() { try { return thrownIn(); } catch int i: return i; }
int callFail() { try { return simple(0) + noSuch(-1); } catch CallFailed(list[value] a): return -5; }
int noSuch(0) = 1;
int insFn(T t) { return size("<visit (t) { case leaf(int v): { try helper(v); catch int i: insert leaf(i); } }>"); }
T insFn2(T t) = visit (t) { case leaf(int v): { try helper(v); catch int i: insert leaf(i); } };
void helper(int v) { if (v == 2) insert leaf(22); if (v == 3) throw 333; }
int badReturn() { try { value v = "s"; return v; } catch: return 3; }
int decl() { try x = 1; catch: ; return x; }
int retry() { int n = 0; int tries = 0; while (n < 3) { try { tries += 1; if (tries % 2 == 0) throw "odd"; n += 1; } catch str s: n += 0; } return tries; }

int asserts(int n) { assert n > 0; assert n < 5 : "too <n>"; assert int k := n; assert k == n : 3; return n; }
int asserts2(value v) { assert v : "x"; return 1; }
int asserts3(int n) { assert n == 1 : n; return 1; }
int asserts4(int n) { assert [int k] := [n] && k > 1; return k; }
loc locs(int n) { str s = "abc"; return |file:///tmp/<s>/x<n>.txt|(n, 2, <1, 2>, <3, 4>); }
loc locs2() = |project://foo/bar.rsc|;
loc locs3(str s) = |<s>:///a|;
int solves() { int x = 1; solve (x) { if (x < 50) x *= 2; } return x; }
tuple[int, int] solves2(int k) { x = 1; int y = 100; solve (x, y; k) { x += 1; y -= x; } return <x, y>; }
rel[int, int] closure(rel[int, int] r) { t = r; solve (t) t = t + (t o r); return t; }
int solves3() { x = 0; for (i <- [1 .. 4]) { solve (x) { x += 1; if (x > 5) break; if (x == 2) continue; if (x > 20) return 21; } } return x; }
int solves4() { int x; solve (x) { x = 1; } return x; }
int glob = 0;
int solves5() { glob = 0; solve (glob) { if (glob < 7) glob += 1; } return glob; }
int solves6(value k) { x = 0; if (int n := k) solve (x; n) x += 1; return x; }
int freq(list[int] xs) { map[int, int] c = (); for (x <- xs) c[x % 3] ? 0 += 1; return c[0] * 100 + c[1]; }
map[str, list[int]] groups() { m = (); for (int i <- [0 .. 7]) { m["k<i % 3>"] ? [] += [i]; m["n"] = [i]; } return m; }
list[list[int]] mats() { l = [[1, 2], [3]]; l[0][1] = 7; l[1] += [4]; l[1][0] += 5; return l; }
value upd1() { map[str, int] m = (); m["a"] = "x"; return m; }
value upd2() { map[str, int] m = (); m[1] = 2; return m; }
value upd3() { list[int] m = [1]; m[1] = 2; return m; }
value upd4() { m = (); m["a"] += 2; return m; }
value upd5() { m = ("a": 1); m["a"] ? 5 += 2; m["b"] ? 5 += 2; m["c"] ?= 9; m["c"] ?= 10; m["d"] ? 1 = 4; return m; }
value upd6() { m = [1, 2]; m[0] ? 7 += 5; m[5] ? 7 = 5; return m; }
value upd7() { t = <1, "a">; t[0] = 5; t[1] += "z"; return t; }
value upd8() { t = leaf(4); t[0] = 5; t[0] += 1; return t; }
value upd9() { s = "abc"; s[0] = "x"; return s; }
value upd10() { m = [1]; m["a"] = 2; return m; }
value upd11() { int i = 0; m = (); m[{ i += 1; i; }] ? 0 += 1; return <m, i>; }
value upd12() { map[int, int] m; m[1] = 3; return m; }
value upd13() { m = [1]; m[0] = "a"; m += 1.5; n = m; n[0] = 2; return <m, n>; }
value upd14() { map[int, list[int]] m = (); try { m[1] ? [] += [1 / 0]; } catch: ; m[1] ? [] += 1; try { m[1] += 1 / 0; m[1] += "s"; } catch: ; return m; }
value upd15() { value v = (1: 2); v[1] = 3; return v; }

// > [simple(0), simple(4)];
// > [order(0), order(1), order(2)];
// > keeps();
// > keeps2();
// > keeps3();
// > keeps4();
// > keeps5();
// > [fails(1), fails(2), fails(3), fails(4)];
// > [fin(0), fin(1)];
// > loops();
// > inVisit(t0);
// > visitIn(t0);
// > visitRet(t0);
// > [nested(0), nested(1), nested(2)];
// > uncaught();
// > [failing(0), failing(1)];
// > fromFin();
// > thrownIn();
// > outer();
// > callFail();
// > insFn2(t0);
// > badReturn();
// > decl();
// > retry();
// > asserts(3);
// > asserts(0);
// > asserts(6);
// > asserts2(true);
// > asserts2(1);
// > asserts2(false);
// > asserts3(1);
// > asserts3(2);
// > asserts4(5);
// > asserts4(1);
// > locs(3);
// > locs2();
// > locs3("a b");
// > locs3("http");
// > solves();
// > solves2(3);
// > solves2(0);
// > closure({<1, 2>, <2, 3>, <3, 4>});
// > solves3();
// > solves4();
// > solves5();
// > solves6(4);
// > solves6(100000000000);
// > freq([1, 2, 3, 4, 5, 6, 7]);
// > groups();
// > mats();
// > upd1();
// > upd2();
// > upd3();
// > upd4();
// > upd5();
// > upd6();
// > upd7();
// > upd8();
// > upd9();
// > upd10();
// > upd11();
// > upd12();
// > upd13();
// > upd14();
// > upd15();
