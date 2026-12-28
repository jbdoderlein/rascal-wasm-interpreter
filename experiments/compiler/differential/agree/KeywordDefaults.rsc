module KeywordDefaults
// Constant defaults of keyword parameters, and the defaults that need an evaluation.
import KeywordBase;
import IO;
data C(int added = 13);
data L = own(int a = 21, str b = "own") | own(str s, int a = 22);
value a1(K x) = <x.a, x.s, x.l, x.t, x.m, x.b>;
value a2(K x) { list[value] r = []; for (_ <- [1, 2]) r += [x.a, x.s]; return r; }
value a3(K x) { r = x.a; r += 0.5; return r; }
value a4(K x) { r = x.l; r += [1]; return r; }
value b1(K x) = x.a;
value b2(K x) = x.b;
value b3(K x) = x.c;
value b4(K x) = <x.v, x.w, x.q>;
value b5(K x) { r = x.v; return r + 1; }
value b6(K x) = x.missing;
value c1(G[int] x) = <x.xs, x.size>;
value c2(G[value] x) { r = x.xs; return r + ["a"]; }
value d1(C x) = <x.common, x.label>;
value d2(C x) = x.own;
value d3(C x) = x.added;
value e1(L x) = <x.a, x.a ? 0, x has a, x.b ? "none">;
value e2(L x) = x.b;
value f1(K x) { x.a += 1; x.s += "y"; x.l += [x.a]; return <x, x.a>; }
value f2(K x) { try return x.a; catch e: return "caught"; }
value g1(value x) { switch (x) { case K y: return y.a; case L y: return y.a; } return 0; }
value h1() { data1 = own(); return own(a = 3).a + data1.a; }
value h2(int n) { r = 0; for (i <- [0 .. n]) r += k(i).a + make(i).a + sizeOf(k(i, a = i)); return r; }
// > a1(k(1))
// > a1(k(1, a = 5, s = "z", b = false))
// > a1(make(1))
// > a2(k(1))
// > a3(k(1))
// > a4(k(1))
// > b1(first())
// > b2(first())
// > b2(first(a = 9))
// > b1(second())
// > b2(second())
// > b3(second())
// > b3(second(b = 4))
// > b1(uses(4))
// > b2(uses(4))
// > b2(uses(4, a = 7))
// > b1(wrong())
// > b2(wrong())
// > b2(wrong(a = 1))
// > b2(later())
// > b1(later())
// > b4(open())
// > b5(open())
// > b6(k(1))
// > c1(g(1))
// > c2(g(1))
// > c2(g("b", xs = ["c"]))
// > d1(c(1))
// > d1(plain())
// > d1(c(1, common = 3))
// > d2(c(1))
// > d2(plain())
// > d3(c(1))
// > d3(plain())
// > [e1(own()), e1(own("a")), e1(own(b = "q"))]
// > e2(own())
// > e2(own("a"))
// > f1(k(1))
// > f2(wrong())
// > g1(k(1))
// > g1(own("s"))
// > h1()
// > h2(4)
// > k(1).a
// > data K(int a = 99);
// > k(1).a
// > b1(k(1))
// > data C(int common = 77);
// > d1(c(1))
// > d1(plain())
// > data L(int a = 5);
// > e1(own())
// > data Fresh = fresh(int a = 1);
// > fresh().a
// > data Fresh = fresh(int a = 2);
// > fresh().a
// > b1(k(1))
// > d1(c(1))
// > h2(4)
