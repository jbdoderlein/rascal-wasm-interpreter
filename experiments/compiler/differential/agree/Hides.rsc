module Hides
import IO;
import List;
data E = lit(int n) | add(E l, E r) | neg(E e);
int g = 7;
int say(int n) { println(n); return n; }
bool h1(int x) = x := 3;
bool h2() { int x = 3; return x := 3; }
value h3() { int x = 3; b = (int x := 5); return <x, b>; }
value h4() { int x = 3; b = (int x := "a"); return <x, b>; }
value h5() { x = 3; if (int x := 5) { x += 1; } return x; }
value h6() { b = (x := 5); return <x, b>; }
value h7() { b = (x := 5); c = (x := 6); return <x, b, c>; }
value h8() { b = (x := 5); x = 8; return <x, b>; }
value h9() { b = (x := 5); int x = 8; return <x, b>; }
value h10() { b = [x, y] := [1, 2]; return x + y; }
value h11() { b = [x, y, 3] := [1, 2, 4]; return x; }
value h12() { b = any(x <- [1,2,3], x > 1); return <x, b>; }
value h13() { b = any(x <- [1,2,3], x > 5); return <x, b>; }
value h14() { assert x := 3; return x; }
value h15(list[int] l) { int p = 2; if ([*a, p, *b] := l) return <a, b>; return "none"; }
value h16(value v) { int p = 2; switch (v) { case <p, int q>: return q; case p: return "p"; case [p, p, int z]: return z; default: return v; } }
value h17(E e) { int p = 2; int n = 0; visit (e) { case lit(p): n += 1; case add(lit(p), r): n += 10; } return n; }
value h18(E e) { int p = 2; return top-down visit (e) { case lit(p) => lit(p + 1) }; }
value h19(list[int] l) { int p = 1; for ([a, p] <- [[x, 1] | x <- l]) { p += 1; } return p; }
value h20(list[int] l) { int p = 1; r = []; for (p <- l) r += p; return r; }
value h21(list[int] l) = [p | p <- l, p := 1];
value h22(int x, list[tuple[int,int]] l) = [y | <x, y> <- l];
value h23(int x, rel[int,int] l) = {y | <x, y> <- l};
set[int] closure(rel[int,int] r, int s) { set[int] todo = {s}; set[int] done = {}; while (int x <- todo) { todo -= x; done += x; todo += {y | <x, y> <- r, y notin done}; } return done; }
value h24() = g := 7;
value h25() = (g := 8);
value h26() { if (g := 7) return g; return 0; }
value h27() { if (int g := 8) return g; return 0; }
value h28(list[int] l) { for (g <- l) return g; return 0; }
value h29() { int x; b = x := 3; return <x, b>; }
value h30() { int x; if (x := 3) { return x; } return 0; }
value h31() { int x; if (x := 3) { x = 4; } return x; }
value h32(value v) { b = <int x, int y> := v; return b ? x + y : 0; }
value h33(value v) { b = <int x, int y> := v && x > 1; if (b) return y; return x; }
value h34(value v) { b = <int x, 5> := v || x := v; return x; }
value h35(value v) { b = int x := v || true; int x = 1; return x; }
value h36(value v) { if (int x := v || <x, _> := v) return x; return 0; }
value h37(value v) { b = !(int x := v); return x; }
value h38(value v) { b = (int x := v) ==> (int y := v); return <y, b>; }
value h39(value v) { b = int x !:= v; return x; }
int h40(int x, int y) { for (y <- [1..4]) { if (x := y) return y * 10; } return y; }
value h41(list[value] l) { r = []; for (v <- l, int x := v, x > 1) { x = x * 2; r += x; } return r; }
int h42(int n) { if (n > 0) { b = x := n; n = x + 1; } return n; }
value h43() { b = (int x := 5 && int y := x + 1); return <x, y>; }
value h44() { int y = 1; b = (int x := 5 && int y := x + 1); return <x, y>; }
value h45(int a) { return [a, b] := [1, 2] ? b : 0; }
value h46(str s) { if (/<s:[a-z]>/ := "xyz") return s; return ""; }
value h47(value v) { if (value w: <int a, int b> := v) return <w, a>; return 0; }
value h48(value w) { if (w: <int a, int b> := <1,2>) return a; return 0; }
value h49() { x = 1; for (i <- [1,2]) { b = (int x := i * 10); x += 1; println(x); } return x; }
value h50() { do { b = (x := 5); println(b); } while (x != 5); return 1; }
value h51() { int i = 0; do { i += 1; b = (z := i); println(z); } while (i < 3 && z := i); return i; }
value h52(list[int] l) { int c = 0; for (x <- l, x <- [2,3]) c += x; return c; }
value h53(list[int] xs) { list[int] ys = xs; if ([a, *xs] := [0, *ys]) return a; return 5; }
value h54(int x) { switch (3) { case int x: { x += 1; return x; } } return x; }
value h55(int x) { switch (3) { case x: return "same"; case int x: x += 1; } return x; }
value h56(int x) { try { throw 3; } catch int x: { x += 1; println(x); } return x; }
value h57(int x) { try { throw 3; } catch x: { println("same"); } return x; }
value h58() { x = 1; { x = 2; int y = 5; b = y := 5; println(b); } b = y := 6; return y; }
int f1(int x, x) = 1; default int f1(int x, int y) = 2;
int f2(E e, lit(int n)) = n when lit(n) := e; default int f2(E e, E f) = -1;
int f3([int x, *int r]) = x when x in r; default int f3(list[int] l) = -1;
value h59(int x) = {x} := {1};
value h60(set[int] a) = {*a, int z} := {1,2,3} ? z : 0;
value h61(int a) = [ b | int b <- [1,2,3], a := b ];
// > h1(3);
// > h1(4);
// > h2();
// > h3();
// > h4();
// > h5();
// > h6();
// > h7();
// > h8();
// > h9();
// > h10();
// > h11();
// > h12();
// > h13();
// > h14();
// > h15([1,2,3]);
// > h15([1,3]);
// > h16(<2,3>);
// > h16(<3,3>);
// > h16(2);
// > h16([2,2,9]);
// > h16([2,3,9]);
// > h17(add(lit(2), add(lit(2), lit(3))));
// > h18(add(lit(2), add(lit(2), lit(3))));
// > h19([3,4]);
// > h20([3,1,4,1]);
// > h21([3,1,4,1]);
// > h22(1, [<1,2>,<2,3>,<1,4>]);
// > h23(1, {<1,2>,<2,3>,<1,4>});
// > closure({<1,2>,<2,3>,<3,1>,<4,5>}, 1);
// > h24();
// > h25();
// > h26();
// > h27();
// > h28([1,7]);
// > h28([1]);
// > h29();
// > h30();
// > h31();
// > h32(<1,2>);
// > h32(1);
// > h33(<1,2>);
// > h33(<2,3>);
// > h33("a");
// > h34(<1,5>);
// > h34(3);
// > h35(3);
// > h35("a");
// > h36(3);
// > h36(<4,5>);
// > h36("a");
// > h37(3);
// > h38(3);
// > h38("a");
// > h39(3);
// > h39("a");
// > h40(2, 9);
// > h40(9, 9);
// > h41([1,2,"a",3]);
// > h42(4);
// > h43();
// > h44();
// > h45(1);
// > h45(2);
// > h46("q");
// > h47(<1,2>);
// > h48(<1,2>);
// > h48(<1,3>);
// > h49();
// > h50();
// > h51();
// > h52([1,2,3]);
// > h53([1,2]);
// > h54(1);
// > h55(1);
// > h55(3);
// > h56(1);
// > h57(3);
// > h57(1);
// > h58();
// > f1(1, 1);
// > f1(1, 2);
// > f2(lit(1), lit(1));
// > f2(lit(1), lit(2));
// > f3([1,2,1]);
// > f3([1,2]);
// > h59(1);
// > h59(2);
// > h60({1,2});
// > h60({4});
// > h61(2);
