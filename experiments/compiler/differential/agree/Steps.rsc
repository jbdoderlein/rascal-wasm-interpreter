module Steps
import IO;
import List;
data E = lit(int n) | add(E l, E r) | neg(E e);
bool saw(bool b, str s) { println(s); return b; }
value shown(value v) { println(v); return v; }
bool e1(value a, value b) = (int x := a) <==> (int y := b);
value e2(value a, value b) { r = (int x := a) <==> (int y := b); return r; }
value e3(value a, value b) = (int x := shown(a)) <==> (int y := shown(b));
bool e4(list[int] l) = ([*_, 3, *_] := l) <==> any(x <- l, x == 3);
value e5(list[int] l, list[int] m) { int n = 0; for (([*_, int x, *_] := l) <==> ([*_, int y, *_] := m)) { n += 1; } return n; }
value e6(list[int] l, list[int] m) { int n = 0; for ((int x <- l) <==> (int y <- m)) { n += 1; } return n; }
value e7(bool a, bool b, list[int] m) { int n = 0; for ((a || b) <==> (int y <- m)) { n += 1; } return n; }
value e8(bool a, bool b, list[int] m) { int n = 0; for ((int y <- m) <==> (a || b)) { n += 1; } return n; }
value e9(bool a, bool b, value v) { int n = 0; for ((a ==> int x := v) <==> (!b && int y := v)) { n += 1; } return n; }
value e10(value a) = ((int x := a) <==> (int x := a)) <==> true;
value e11(list[int] l) = all(x <- l, (int y <- [1,2]) <==> x > 0);
value e12(list[int] l, list[int] m) = [ 1 | x <- l, ([*_, x, *_] := m) <==> x > 2 ];
value e13(bool a, bool b) = (saw(a,"a") || saw(b,"b")) <==> (saw(b,"c") && saw(a,"d"));
value e14(value v) { r = []; if (int x := v || str x := v) r += [x]; return r; }
value e15(list[int] l) = [ x | [*_, int x, *_] := l || [int x, *_] := l ];
value e16(list[int] l) = [ <x, y> | [*_, int x, *_] := l, x > 1 || [*_, int y, *_] := l ];
value e17(list[value] l) { r = []; for (v <- l, int x := v || <int x, _> := v, x > 1) r += x; return r; }
value e18(list[value] l) { r = []; for (v <- l, int x := v ==> x > 1) r += [v]; return r; }
value e19(list[value] l) { r = []; for (v <- l, v == 1 ==> [*_, int x, *_] := [1,2]) r += [v]; return r; }
value e20(list[value] l) { r = []; for (v <- l, v == 1 ==> (true || false || true)) r += [v]; return r; }
value e21(value v, value w) { if (int x := v || int x := w) { return x; } else return "none"; }
value e22(value v, value w) { if (!(int x := v) || int x := w) { return x; } else return "none"; }
value e23(value v) { while (int x := v || str x := v) { if (x == 5) return "five"; v = x == "a" ? 5 : "a"; } return v; }
value e24(list[int] l) { if ([*_, int x, *_] := l || int x <- [7], x > 2) { if (x < 4) fail; return x; } return 0; }
value e25(value v) { b = (int x := v || str x := v) && true; return <b, x>; }
value e26(value v) { b = int x := v || true; { int x = 3; println(x); } int z = 2; return <b, x>; }
value e27(value v) { bool b = int x := v || true; bool c = int x := v || true; bool b = false; return <b, c, x>; }
value e28() { int c = 1; bool b = (true || false) && true; int c = 2; return <b, c>; }
value e29() { int c = 1; bool b = (false || true) && true; int c = 2; return <b, c>; }
value e30(value v) { b = (int x := v || str x := v) && (x == 1 || x == "a"); int x = 5; return <b, x>; }
value e31(bool a) { int d = 0; r = [ <c, d> | ((c := a && c) || (d := 1)) ]; return <r, d>; }
value e32(bool a) { int d = 0; int n = 0; for ({ d = d + 1; a; } || { d = d + 10; true; }) { n += 1; } return <n, d>; }
value e33(list[int] l) { int n = 0; while (([*_, int x, *_] := l) <==> (n < 3)) { n += 1; l += n; } return <n, l>; }
value e34(list[int] l) { for ((int x <- l) <==> (int y <- l)) { l[0] = 7; l += [3]; } return l; }
value e35(list[int] l) { r = for (z <- l) { for ((int x <- l) <==> { append z; true; }) { append x: z; append 5; } } return r; }
value e36(list[int] l) { r = for (z <- l) { for ((int x <- l) <==> { append z; true; }) { z += 1; } } return r; }
value e37(list[int] l) = all(z <- l, (int x <- l) <==> { l += [z]; true; }, z > 0);
// > e1(1, 2);
// > e1(1, "a");
// > e1("b", "a");
// > e2(1, 2);
// > e2("a", 2);
// > e3(1, 2);
// > e4([1,3]);
// > e4([1,2]);
// > e5([1,2], [1]);
// > e5([1,2], [1,2]);
// > e5([1], [1,2,3]);
// > e5([], []);
// > e5([], [1]);
// > e6([1,2], [1]);
// > e6([1,2], [1,2]);
// > e6([1], [1,2,3]);
// > e6([], []);
// > e6([], [1]);
// > e7(true, true, [1]);
// > e7(true, false, [1,2]);
// > e7(false, true, []);
// > e7(false, false, []);
// > e8(true, true, [1]);
// > e8(true, false, [1,2]);
// > e8(false, true, []);
// > e9(true, true, 1);
// > e9(false, false, 1);
// > e9(true, false, 1);
// > e9(true, false, "a");
// > e10(1);
// > e10("a");
// > e11([1,2]);
// > e11([0]);
// > e12([1,2,3], [3]);
// > e12([1,2,3], [1,3]);
// > e13(true, true);
// > e13(true, false);
// > e13(false, false);
// > e14(1);
// > e14("a");
// > e14(1.5);
// > e15([1,2,3]);
// > e16([1]);
// > e17([1,2,<3,4>,<1,2>,"a"]);
// > e19([1,2]);
// > e20([1,2]);
// > e21(1, 2);
// > e21("1", 2);
// > e21("1", "2");
// > e22(1, 2);
// > e22(1, "2");
// > e22("1", "2");
// > e23(3);
// > e24([1,3]);
// > e24([1,3,5]);
// > e25(1);
// > e25("s");
// > e26(1);
// > e27(1);
// > e27("a");
// > e28();
// > e29();
// > e30(1);
// > e30("a");
// > e30("b");
// > e31(true);
// > e31(false);
// > e32(true);
// > e32(false);
// > e33([1]);
// > e34([1,2]);
// > e35([1,2]);
// > e36([1,2]);
// > e37([1,2]);
