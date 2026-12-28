module Nested
// The value of a nested function also has the alternatives of the outer scopes, of the
// module, and of its imports.
import NestedBase;
import IO;
import List;
int same(str s) = 100;
int constant = 5;
value a1(int n) { int f(int x) = x + n; return [f(i) | i <- [1, 2, 3]]; }
value a2(int n) { int f(int x) = x + n; int f(str s) = 7; return <f(1), f("a")>; }
value a3(int n) { int f(int x) = x + n; { int f(str s) = 7; return <f(1), f("a")>; } }
value a4(int n) { int f(int x) = x + n; value h() { int f(str s) = n; return <f(1), f("a")>; } return <h(), f(2)>; }
value a5(int n) { int f(int x) = x + n; int h() { int f(str s) = n; return f("a"); } h(); return f("a"); }
value b1(int n) { int same(int x) = x + n; return <same(1), same("a")>; }
value b2(int n) { int twice(str s) = n; return <twice("a"), twice(4)>; }
value b3(int n) { str shared(int x) = "own"; return <shared(1), shared("b")>; }
value b4(int n) { int size(int x) = x + n; return <size(1), size([1, 2])>; }
value b5(int n) { int constant(int x) = x + n; return constant(1); }
value b6(int n) { int hiding(int x) = x + n; return hiding(1); }
value c1(int n) { int f(int x) = x + n; r = f(1); f = 3; return <r, f>; }
value c2(int n) { int f(int x) = x + n; g = f; int f(str s) = 1; return <g(1), f("a"), f(1)>; }
value c3(int n) { int f(int x) = x + n; g = f; int f(str s) = 1; return g("a"); }
value c4(int n) { f = int(int x) { return x + n; }; r = f(1); f = int(int x) { return x * n; }; return <r, f(3)>; }
value c5(int(int) f) { r = f(1); { int f(str s) = 2; r += f("a"); } return r; }
value c6(int n) { int f(int x) = x <= 0 ? n : f(x - 1) + 1; return f(5); }
value c7(int n) { bool even(int x) = x == 0 ? true : odd(x - 1); bool odd(int x) = x == 0 ? false : even(x - 1); return even(n); }
value d1(int n) { int f(int x) { n += x; return n; } f(1); f(2); return n; }
value d2(int n) { int f(int x) = x + n when x > 1; default int f(int x) = -1; return <f(1), f(2)>; }
value d3(int n) { int f(int x) = x + n when x > 1; return f(1); }
value d4(int n) { r = []; for (i <- [1, 2]) { int f(int x) = x + i; r += f(n); } return r; }
value d5(int n) { r = []; for (i <- [1, 2]) { if (i == 2) { int f(str s) = i; } int f(int x) = x + i; r += f(n); } return r; }
value d6(int n) { int f(int x, int k = n) = x + k; return <f(1), f(1, k = 5)>; }
value d7(int n) { int f(int xs...) = n + sum([0, *xs]); return <f(), f(1, 2)>; }
value e1(int n) { &T id(&T x) = x; r = id(n); s = id("a"); return <r + 1, s + "b">; }
value e2(int n) { int f(int x) = f; return f(1); }
value e3(int n) { int f(int x) { throw "e"; } try f(1); catch str s: return s; return 0; }
value e4(list[int] l) { int f(int a, int b) = a + b; return (0 | f(it, x) | x <- l); }
value e5(list[int] l) { bool less(int a, int b) = a > b; return sort(l, less); }
// > a1(10)
// > a2(10)
// > a3(10)
// > a4(10)
// > a5(10)
// > b1(10)
// > b2(10)
// > b3(10)
// > b4(10)
// > b5(10)
// > b6(10)
// > c1(10)
// > c2(10)
// > c3(10)
// > c4(10)
// > c5(int(int x) { return x + 1; })
// > c6(10)
// > c7(10)
// > d1(10)
// > d2(10)
// > d3(10)
// > d4(10)
// > d5(10)
// > d6(10)
// > d7(10)
// > e1(10)
// > e2(10)
// > e3(10)
// > e4([1, 2, 3])
// > e5([1, 3, 2])
// > int f(str s) = 1000;
// > a1(10)
// > a5(10)
// > b2(10)
// > b3(10)
// > b6(10)
