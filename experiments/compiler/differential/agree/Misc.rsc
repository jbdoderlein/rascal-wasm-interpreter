module Misc
import IO;
import List;
import ParseTree;
lexical Id = [a-z]+;
syntax X = Id;
data E = lit(int n) | add(E l, E r) | neg(E e);
int say(int n) { println(n); return n; }
value m1(int x, int y = say(x) + 1) = <x, y>;
value m2(int x, int y = x + 1, int z = y * 2) = <x, y, z>;
value m3(int x, list[int] y = [ i | i <- [0..x], i > 0 ]) = y;
value m4(int x, int() y = int () { x += 1; return x; }) { a = y(); return <a, x>; }
value m5(int n) { int f(int a) = a; f = int (int b) { return b + n; }; return f(1); }
value m6(int n) { int f(int a) = a + n; r = f(1); f = 3; return <r, f>; }
value m7(list[int] l) { l[0] += 5; l[1] *= 2; return l; }
value m8(map[str,list[int]] m) { m["a"][0] = 4; m["b"] = [7]; return m; }
value m9(E e) { e.l.n = 5; return e; }
value m10(list[int] l) { <l[0], b> = <8, 9>; return <l, b>; }
value m11(tuple[int a, int b] t) { t.a = 7; t[1] = 8; return t; }
value m12(int x) { add(lit(p), q) = add(lit(x), lit(2)); return <p, q>; }
value m14(list[int] l) { l[1..2] = [8,9]; return l; }
value m15(list[int] l) { l[say(0)] = say(4); return l; }
value m17(int xs...) { xs[0] = 4; return xs; }
value m18(int x, int xs...) = <x, xs>;
value m19([int x, *int r], int y, int zs...) = <x, r, y, zs>;
value m20(int n) { int g(0) = 0; int g(int k) = k + g(k - 1); return g(n); }
value m21(str s) = "<([Id] s)>";
value m22(type[&T <: Tree] t, str s) = "<parse(t, s)>";
value m23(int n) { size = n; return size; }
value m24(int n) { x = 1; x = "s"; int y = n; y = "t"; return y; }
value m25(set[int] s) { if ({3, *r} := s) return r; return s; }
value m26(int n) { int n2 = n; { int n2 = 4; println(n2); } return n2; }
value m27(value v) { if (int y := v, y > 2) { int y = 9; return y; } return v; }
// > m1(1);
// > m1(1, y=5);
// > m2(1);
// > m2(1, y=5);
// > m2(1, z=5);
// > m3(3);
// > m4(3);
// > m5(5);
// > m6(5);
// > m7([1,2]);
// > m8(("a":[1,2]));
// > m9(add(lit(1),lit(2)));
// > m10([1,2]);
// > m11(<1,2>);
// > m12(3);
// > m14([1,2,3]);
// > m15([1,2,3]);
// > m17(1,2);
// > m18(1);
// > m18(1,2,3);
// > m19([1,2], 3, 4);
// > m20(4);
// > m21("abc");
// > m21("1");
// > m22(#Id, "abc");
// > m23(3);
// > m24(3);
// > m25({3,4});
// > m25({4});
// > m26(3);
// > m27(3);
// > m27(1);
