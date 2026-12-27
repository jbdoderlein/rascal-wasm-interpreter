module Loose
import IO;
import List;
data E = lit(int n) | add(E l, E r) | neg(E e);
value l1() { for (i <- [1,2,3]) x = i; return 1; }
value l2() { for (i <- [1,2,3]) int x = i; return 1; }
value l3() { for (i <- [1]) int x = i; return 1; }
value l4() { for (i <- [1,2,3], x := i) println(x); return 1; }
value l5() { if (true) x = 1; return x; }
value l6() { if (false) x = 1; else x = 2; return x; }
value l7() { if (true) x = 1; else x = 2; return x; }
value l12() { try x = 1; catch: x = 2; return x; }
value l13() { try throw 3; catch: x = 2; return x; }
value l14() { try throw 3; catch int y: x = y; return x; }
value l15() { try x = 1; catch: ; finally y = 2; return x + y; }
value l16() { int x = 1; solve (x) y = x; return y; }
value l18() { int x = 1; solve (x) { if (x < 5) x += 1; int y = x; } return x; }
value l19(list[int] l) { switch (l) { case [*_, int a, *_]: { b = a * 2; if (b < 5) fail; return b; } } return 0; }
value l20(list[int] l) { switch (l) { case [*_, int a, *_]: b = a * 2; } return 0; }
value l21(list[int] l) { switch (l) { case [*_, int a, *_]: if (a < 3) { fail; } else { return a; } } return 0; }
value l22(list[int] l) { r = []; switch (l) { case [*_, int a, *_]: { ; } } switch (l) { case [*_, int a, *_]: int b = a; case []: return 5; } return r; }
value l24(E e) { r = []; visit (e) { case lit(int n): { m = n + 1; r += m; } case add(lit(a), b): c = a; } return r; }
value l25(E e) { r = []; visit (e) { case /lit(int n): { m = n + 1; r += m; if (n < 2) fail; } } return r; }
value l26() { x = 1; x = "a"; x = 2.5; return x; }
value l27() { if ([*_, int a, *_] := [1,2,3]) y = a; else y = 0; return y; }
value l28() { for (_ <- [1,2]) { x = 1; } for (_ <- [1,2]) x = 1; return 0; }
value l29() { x += 1; return x; }
value l30() { x -= 1; return x; }
value l31() { x ?= 1; return x; }
value l32() { x[1] = 1; return x; }
value l33() { x.a = 1; return x; }
value l34() { int x; x += 1; return x; }
value l35() { int x; x ?= 1; return x; }
value l36() { int x = 1; int x = 2; return x; }
value l37() { x = 1; int x = 2; return x; }
value l38(int x) { int x = 2; return x; }
value l39(int x) { { int x = 2; } return x; }
value l40() { int f() = 1; f = 5; return f; }
value l41() { int f() = 1; { f = 5; println(f); } return f(); }
value l42() { int f() = 1; f += 5; return f; }
value l43() { int f() = 1; int f = 3; return f; }
value l44() { <a, b> = <1, 2>; <a, c> = <b, a>; return [a, b, c]; }
value l45() { <a, <b, c>> = <1, <2, 3>>; return a + b + c; }
value l46() { lit(n) = lit(4); return n; }
value l47() { add(lit(n), r) = add(lit(4), lit(5)); return <n, r>; }
value l48() { neg(r) = lit(4); return r; }
value l49() { m = (1: [1,2,3]); m[1][0] = 9; m[2] ? [] += [7]; <m[3], z> = <[1], 2>; return <m, z>; }
value l50() { list[int] l = [1,2,3,4]; l[1..3] = [9]; return l; }
value l51() { int i = 1; list[int] l = [1,2,3,4]; <l[i], i, y> = <7, 2, 5>; return <l, i, y>; }
value l52() { int d = 4; x ? d = 6; return x; }
value l53() { int d = 4; x ? d += 6; return x; }
value l54() { m = (); int k = 1; m[k] ? 0 += 1; m[k] ? 0 += 1; m[k + 1] ?= 5; m[k] ?= 8; return m; }
value l55() { <x, x> = <1, 2>; return x; }
value l56() { try { y = 1; throw 2; } catch int z: { y = z; } return y; }
value l57() { t = <1, "a">; t[0] = 5; t[1] += "b"; return t; }
data D = d(int a = 1, list[int] b = []);
value l58() { D x = d(); x.a = 5; x.b += [1]; x.a ?= 9; y = d(); y.a ?= 9; return <x, y>; }
value l59() { loc x = |file:///a/b.txt|; x.path = "/c"; x.scheme = "http"; return x; }
// > l1();
// > l2();
// > l3();
// > l4();
// > l5();
// > l6();
// > l7();
// > l12();
// > l13();
// > l14();
// > l15();
// > l16();
// > l18();
// > l19([1,2,3]);
// > l20([1,2,3]);
// > l21([1,2,3]);
// > l22([1,2,3]);
// > l24(add(lit(1), lit(2)));
// > l25(add(lit(1), add(lit(1), lit(2))));
// > l26();
// > l27();
// > l28();
// > l29();
// > l30();
// > l31();
// > l32();
// > l33();
// > l34();
// > l35();
// > l36();
// > l37();
// > l38(1);
// > l39(1);
// > l40();
// > l41();
// > l42();
// > l43();
// > l44();
// > l45();
// > l46();
// > l47();
// > l48();
// > l49();
// > l50();
// > l51();
// > l52();
// > l53();
// > l54();
// > l55();
// > l56();
// > l57();
// > l58();
// > l59();
