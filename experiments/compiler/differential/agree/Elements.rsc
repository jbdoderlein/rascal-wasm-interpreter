module Elements
import List;
import Map;
import Set;
data E = lit(int n) | pair(E l, E r);
syntax W = word: "w" [0-9]+ digits;
// Elements of lists.
value a1(int i) = [10, 20, 30][i];
value a2(int i) = [10, 20, 30][i] ? "no";
value a3(int i) { list[value] l = [1, "a", [2]]; return l[i]; }
value a4(int i) { list[int] l = []; return l[i] ? 7; }
value a5(value i) { l = [10, 20]; return l[i]; }
value a6(num i) { l = [10, 20]; return l[i]; }
value a7(value l, int i) = l[i];
value a8(value l, int i) = l[i] ? "no";
// A list relation uses an integer as a position, and another key as a selection.
value b1(int i) { lrel[int, str] r = [<1, "a">, <2, "b">]; return r[i]; }
value b2(int i) { lrel[int, str] r = [<1, "a">, <2, "b">]; return r[i] ? "no"; }
value b3(str s) { lrel[str, int] r = [<"a", 1>, <"b", 2>, <"a", 3>]; return r[s]; }
value b4(str s) { lrel[str, int] r = [<"a", 1>, <"b", 2>]; return r[s] ? "no"; }
value b5(int i) { list[tuple[int]] r = [<1>, <2>]; return r[i]; }
value b6(int i) { list[tuple[int]] r = [<1>, <2>]; return r[i] ? "no"; }
value b7(int i) { list[tuple[int]] r = []; return r[i] ? "no"; }
value b8(int i) { rel[int, str] r = {<1, "a">, <1, "b">, <2, "c">}; return r[i]; }
value b9(int i) { rel[int, str] r = {<1, "a">}; return r[i] ? "no"; }
// Elements of tuples keep the type of the field without its label.
value c1(int i) = <1, "a", [2]>[i];
value c2(int i) = <1, "a">[i] ? "no";
value c3(int i) { tuple[int x, str y] t = <1, "a">; r = t[i]; return r; }
value c4() { tuple[int x, str y] t = <1, "a">; r = t[0]; r += 1; return r; }
value c5(value i) = <1, "a">[i];
// Maps check the type of the key before the search.
value d1(str k) = ("a": 1, "b": 2)[k];
value d2(str k) = ("a": 1, "b": 2)[k] ? "no";
value d3(value k) { map[str, int] m = ("a": 1); return m[k]; }
value d4(value k) { map[str, int] m = ("a": 1); return m[k] ? "no"; }
value d5(int k) { map[value, int] m = ("a": 1, 3: 4); return m[k]; }
value d6(num k) { map[int, int] m = (1: 2, 3: 4); return m[k]; }
value d7(real k) { map[num, int] m = (1: 2, 3.0: 4); return m[k]; }
value d8() { map[int, int] m = (1: 2); return m["a"]; }
value d9() { map[int, int] m = (1: 2); return m["a"] ? 3; }
value d10() { m = (); return m[1]; }
value d11() { m = (); return m[1] ? "no"; }
value d12(int k) { map[int key, str text] m = (1: "x"); r = m[k]; return r + "y"; }
value d13(E e) { m = (lit(1): "one", pair(lit(1), lit(2)): "two"); return m[e] ? m[lit(1)]; }
// Other receivers.
value e1(str s, int i) = s[i];
value e2(str s, int i) = s[i] ? "no";
value e3(E e, int i) = e[i];
value e4(E e, int i) = e[i] ? "no";
value e5(node n, int i) = n[i];
value e6(int i) = (W) `w12`[i];
value e7(int x, int i) = x[i];
// Membership.
value f1(int x) = <x in [1, 2], x notin [1, 2], x in {1, 2}, x notin {1, 2}, x in (1: 3), x notin (1: 3)>;
value f2(value x) = <x in [1, 2], x notin {1, 2}, x in (1: 3)>;
value f3(num x) = <x in [1, 2], x in {1.0, 2}, x in (1r2: 3)>;
value f4(int x, value c) = x in c;
value f5(int x, value c) = x notin c;
value f6(int x) = x in "abc";
int g(int x) = x;
value f7() = g in [g];
value f8() = g notin {g};
value f9() = g in (g: 1);
value f10() { value v = g; return <v in [v], v in {v}, v in (v: 1)>; }
value f11(E e) = <e in [lit(1)], e in {lit(1), lit(2)}, e in (lit(2): 1)>;
value f12() = [] in [[]] && {} in {{}} && () in [()];
value f13() { int x; return x in [1]; }
value f14(int i) { l = [3, 4]; if (l[i] in l && 5 notin l) return l[l[i] - 3]; return "no"; }
// Slices.
value s1(list[int] l, int a, int b) = <l[a..b], l[a..], l[..b]>;
value s2(list[int] l) { list[value] r = []; for (a <- [-5 .. 6], b <- [-5 .. 6]) r += [l[a..b]]; return r; }
value s3(list[int] l) { list[value] r = []; for (a <- [-5 .. 6]) r += [l[a..], l[..a], l[..]]; return r; }
value s4(list[int] l, int a, int s, int b) = <l[a,s..b], l[,s..], l[a,s..]>;
value s5(value v, int a) = v[a..];
value s6(list[int] l, value a) = l[a..];
value s7(list[int] l, value a) = l[..a];
value s8() { r = [1, 2, 3][1..]; return r + ["a"]; }
value s9() { lrel[int x, str y] r = [<1, "a">, <2, "b">]; return r[1..].y; }
value s10(str s, int a, int b) = s[a..b];
value s11(node n, int a, int b) = n[a..b];
// > for (i <- [0, 2, 1]) println(a1(i));
// > [a1(0), a1(1), a1(2), a1(-1), a1(-3)]
// > a1(3)
// > a1(-4)
// > a1(99999999999999999999)
// > a1(-99999999999999999999)
// > [a2(0), a2(3), a2(-1), a2(-4), a2(99999999999999999999)]
// > [a3(0), a3(1), a3(2)]
// > a3(3)
// > [a4(0), a4(-1)]
// > a5(1)
// > a5("a")
// > a6(1)
// > a6(1.0)
// > a7([1, 2], 0)
// > a7((1: 2), 1)
// > a7(3, 1)
// > a8([1, 2], 0)
// > a8([1, 2], 9)
// > [b1(0), b1(1), b1(-1)]
// > b1(2)
// > [b2(0), b2(1), b2(5)]
// > [b3("a"), b3("c")]
// > [b4("a"), b4("c")]
// > [b5(0), b5(1)]
// > b5(2)
// > b6(0)
// > b6(4)
// > b7(0)
// > [b8(1), b8(3)]
// > [b9(1), b9(3)]
// > [c1(0), c1(1), c1(2), c1(-1)]
// > c1(3)
// > [c2(0), c2(1), c2(2), c2(-3)]
// > [c3(0), c3(1)]
// > c4()
// > c5(0)
// > [d1("a"), d1("b")]
// > d1("c")
// > [d2("a"), d2("c")]
// > d3("a")
// > d3("b")
// > d3(1)
// > [d4("a"), d4("b"), d4(1)]
// > d5(3)
// > d5(4)
// > d6(1)
// > d6(1.0)
// > d7(3.0)
// > d7(1.0)
// > d8()
// > d9()
// > d10()
// > d11()
// > d12(1)
// > d12(2)
// > [d13(lit(1)), d13(pair(lit(1), lit(2))), d13(lit(3))]
// > [e1("añb", 1), e1("abc", -1)]
// > e1("abc", 3)
// > [e2("abc", 1), e2("abc", 3)]
// > [e3(lit(1), 0), e3(pair(lit(1), lit(2)), -1)]
// > e3(lit(1), 1)
// > [e4(lit(1), 0), e4(lit(1), 1)]
// > e5("x"(1, 2), 1)
// > e5("x"(1, 2), 2)
// > e6(0)
// > e6(5)
// > e7(1, 0)
// > [f1(1), f1(3)]
// > [f2(1), f2("a"), f2(1.0)]
// > [f3(1), f3(1.0), f3(1r2)]
// > f4(1, [1])
// > f5(1, {1})
// > f6(1)
// > f7()
// > f8()
// > f9()
// > f10()
// > [f11(lit(1)), f11(lit(2)), f11(lit(3))]
// > f12()
// > f13()
// > [f14(0), f14(1)]
// > s1([1, 2, 3], 1, 2)
// > s1([1, 2, 3], 0, 99999999999999999999)
// > s2([1, 2, 3])
// > s2([])
// > s3([1, 2, 3])
// > s3([])
// > s4([1, 2, 3, 4], 0, 2, 4)
// > s4([1, 2, 3, 4], 3, 1, 0)
// > s5([1, 2], 1)
// > s6([1, 2], 1)
// > s6([1, 2], "a")
// > s7([1, 2], 1.0)
// > s8()
// > s9()
// > s10("abc", 1, 2)
// > s11("f"(1, 2, 3), 1, 2)
