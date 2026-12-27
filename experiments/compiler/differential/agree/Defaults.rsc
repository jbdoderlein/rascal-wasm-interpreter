module Defaults
import IO;
import List;
import Map;
data E = lit(int n) | add(E l, E r) | neg(E e);
data K = k(int a = 1, map[str, int] m = ());
int say(int n) { println(n); return n; }
int bad(int n) { println(n); if (n > 0) throw "bad"; return n; }
int divide(int a, int b) = a / b;
value d1(map[int,map[int,int]] m, int a, int b) = m[a][b] ? 7;
value d2(list[int] l) = l[say(1)] ? say(9);
value d3(int n) = bad(n) ? 5;
value d4(int n) = divide(4, n) ? "none";
value d5(list[list[int]] l) = head(l)[0] ? 100;
value d6(map[str,int] m) = (m["a"] + m["b"]) ? 0;
value d7(value v) = (((x := v) ? x : 1)) ? 0;
value d8(map[int,int] m, int a) = m[a + 1] ? (m[a] ? 0);
value d9() { int x; return x ? 4; }
value d10() = y ? 4;
value d11(int x) = x ? 4;
value d12(int x = 3) = x ? 4;
value d13(int x = 3) = <x?, x>;
value d14(K v) = <v.a ? 5, v.m["x"] ? 6>;
value d15(K v) = <v.a?, v.m["x"]?, v.m?>;
value d16(list[int] l) = <l[0]?, l[1]?, (l[0] + l[1])?, bad(1)?, bad(0)?>;
value d17() { int x; b = x?; x = 1; return <b, x?>; }
value d18(map[int,int] m) { m[1] ? 0 += 1; m[1] ?= 9; m[2] ?= 9; m[say(3)] ? say(4) += say(5); return m; }
value d19(int n) { for (i <- [1,2,3]) { x = { if (i == n) break; bad(i); } ? 0; println(x); } return n; }
value d20(int n) { x = { return 8; } ? 0; return n; }
value d21(map[int,list[int]] m) = [ *(m[i] ? []) | i <- [0,1,2] ];
value d22(map[int,int] m) { int s = 0; for (i <- [0..4]) s += (m[i]*2) ? i; return s; }
value d23(E e) = e.l.n ? 0;
value d24(rel[int,int] r) = <r[1] ? 0, r[4] ? 0>;
value d25(rel[int,int,int] r) = <r[1,2] ? 0, r[4,_] ? 0>;
value d26(str s) = s[1] ? "e";
value d27(list[int] l) { r = []; r[0] ? 3 += 1; return r; }
value d28(int n) { int c = 0; int step() { c += 1; if (c < n) throw "x"; return c; } v = step() ? 100; return <v, c>; }
value d29(node nd) = nd.kw ? 3;
value d30(int n) { v = (n / 0) ? { n += 1; n; }; return <v, n>; }
// > d1((1:(2:3)), 1, 2);
// > d1((1:(2:3)), 1, 3);
// > d1((1:(2:3)), 2, 2);
// > d2([1,2]);
// > d2([1]);
// > d3(0);
// > d3(1);
// > d4(2);
// > d4(0);
// > d5([[3]]);
// > d5([[]]);
// > d5([]);
// > d6(("a":1,"b":2));
// > d6(("a":1));
// > d7(3);
// > d8((1:1), 0);
// > d8((1:1), 1);
// > d8((1:1), 5);
// > d9();
// > d10();
// > d11(1);
// > d12();
// > d12(x=9);
// > d13();
// > d13(x=9);
// > d14(k());
// > d14(k(a=2, m=("x":1)));
// > d15(k());
// > d15(k(a=2, m=("x":1)));
// > d16([1]);
// > d16([1,2]);
// > d17();
// > d18(());
// > d18((1:5,3:1));
// > d19(2);
// > d20(2);
// > d21((1:[5,6]));
// > d22((1:10,3:5));
// > d23(add(lit(1),lit(2)));
// > d23(lit(1));
// > d23(add(neg(lit(1)),lit(2)));
// > d24({<1,2>});
// > d25({<1,2,3>});
// > d26("ab");
// > d26("a");
// > d27([]);
// > d28(0);
// > d28(5);
// > d29("f"(1, kw=8));
// > d29("f"(1));
// > d30(1);
