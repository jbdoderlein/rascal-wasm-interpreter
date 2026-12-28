module Growth
// `+=` on a list. A list that keeps its type grows in place.
import List;
data T = leaf(int n) | both(T l, T r);
list[int] global = [];
int same(int x) = x;
int two(int x) = x + 1;
value a1(int n) { r = []; for (i <- [0 .. n]) r += i; return r; }
value a2(int n) { r = [0]; for (i <- [0 .. n]) { r += i; r += [i, i]; } return r; }
value a3(int n) { list[int] r = []; for (i <- [0 .. n]) { r += i; r += [i]; } return r; }
value a4() { r = [1]; r += "a"; r += 2; s = r + [1.5]; return <r, s>; }
value a5() { list[int] r = [1]; r += "a"; return r; }
value a6() { list[int] r = [1]; r += ["a"]; return r; }
value a7() { list[num] r = [1]; r += 2; r += 1.5; r += [3]; return r; }
value a8() { list[value] r = [1]; r += [2]; value v = [3]; r += v; r += "a"; value i = 4; r += i; return r; }
value a9() { list[list[int]] r = [[1]]; r += [2]; return r; }
value a10() { r = [[1]]; r += [2]; return r; }
value a11() { r = [[1]]; r += [[2]]; return r; }
value a12() { r = [1, 2]; r += r; s = r; r += 3; return <r, s>; }
value a13() { r = [1]; s = r; s += 2; t = s; s += [3]; return <r, s, t>; }
value a14() { r = [same]; r += two; return size(r); }
value a15() { list[int(int)] r = [same]; r += two; return size(r); }
value a16() { r = [{1}]; r += {2}; r += {}; return r; }
value a17() { lrel[int a, str b] r = [<1, "a">]; r += <2, "b">; r += [<3, "c">]; return <r.a, r>; }
value a18() { r = [<1, "a">]; r += <2, "b">; r += <3, 4>; return r; }
value a19(T t) { r = []; visit (t) { case x:leaf(n): { r += x; r += leaf(n + 1); } } return r; }
value a20(&A x, list[&A] l) { list[&A] r = l; r += x; r += [x]; r += l; return r; }
value a21(num x) { list[num] r = []; r += x; r += [x]; return r; }
value a22() { list[int] r; r += 1; return r; }
value a23() { list[void] r = []; r += 1; return r; }
value a24() { r = [1]; r += [x | int x <- []]; return r; }
value a25() { r = [()]; r += (); r += (1: 2); return r; }
value a26(list[int] l) { l += 1; r = l; l += l; return <l, r>; }
value a27() { r = {1}; r += 1; r += 2; r += {3}; return r; }
// Shared variables.
value b1(int n) { r = []; void add(int i) { r += i; } for (i <- [0 .. n]) add(i); return r; }
value b2(int n) { list[int] r = []; void add(value i) { if (int j := i) r += j; if (list[int] j := i) r += j; } add(1); add([2]); return r; }
value b3() { r = [1]; void add() { r += "a"; } add(); r += 2; return r; }
value b4() { list[int] r = [1]; void add() { r += "a"; } add(); return r; }
value b5() { r = [1]; s = r; list[int] add() { r += 2; return r; } t = add(); add(); return <r, s, t>; }
value b6(int n) { global = []; for (i <- [0 .. n]) global += i; s = global; global += [n]; return <global, s>; }
value b7() { global = [1]; global += "a"; return global; }
value b8() { r = [1]; value add() { return r += 2; } s = add(); add(); return <r, s>; }
value b9() { r = [1]; void add() { r += r; } add(); add(); return r; }
// > a1(4)
// > a2(3)
// > a3(3)
// > a4()
// > a5()
// > a6()
// > a7()
// > a8()
// > a9()
// > a10()
// > a11()
// > a12()
// > a13()
// > a14()
// > a15()
// > a16()
// > a17()
// > a18()
// > a19(both(leaf(1), both(leaf(2), leaf(3))))
// > a20(1, [2, 3])
// > a20("a", [])
// > a21(1)
// > a21(1.5)
// > a22()
// > a23()
// > a24()
// > a25()
// > a26([1])
// > a27()
// > b1(4)
// > b2(1)
// > b3()
// > b4()
// > b5()
// > b6(3)
// > b7()
// > b8()
// > b9()
// > list[int] l = [];
// > l += 1;
// > l += [2, 3];
// > l += "a";
// > l;
// > m = [1];
// > m += "a";
// > m += 2;
