module GenericPatterns
// Patterns with type parameters.
import IO;
data E[&T] = leaf(&T v) | pair(E[&T] l, E[&T] r);
&T h1([&T x, *&T _]) = x;
default &T h1(list[&T] _) { throw "none"; }
&T h2(<&T x, &T y>) = y;
&T h3(<&T x, int _>, list[&T] l) = l == [] ? x : l[0];
&T h4([*_, &T x, *_], &T y) { if (x == y) return x; fail; }
default str h4(value _, value _) = "none";
&T h5(leaf(&T v)) = v;
&T h5(pair(E[&T] l, _)) = h5(l);
list[&T] h6(list[&T] l) = [x | &T x <- l];
list[&T] h7(list[&T] l) = [x | <&T x, _> <- [<a, 1> | a <- l]];
int h8(&T x, list[value] l) { int n = 0; for (&T y <- l) n += 1; return n; }
int h9(&T x, value v) { switch (v) { case &T _: return 1; case list[&T] _: return 2; default: return 3; } }
bool h10(&T x, value v) = &T _ := v;
int h11(&T x, value v) { int n = 0; visit (v) { case &T _: n += 1; } return n; }
list[&T] h12([&T a, *&T b]) { &T c = a; return [c, *b]; }
&T h13(&T x, [&T y]) = y;
&T <: num h14([&T <: num x, *_]) = x + x;
list[value] h15(&T x, list[value] l) = [y | y:&T _ <- l];
bool h16(&T x, value v) = all(&T _ <- [v], true);
bool h17(&T x, value v) = any(&T _ <- [v]);
&T h18(set[&T] s) { if ({&T x, *_} := s, x == x) return x; throw "empty"; }
tuple[&A, &B] h19(<&A a, &B b>) { &A c = a; &B d = b; return <c, d>; }
&S h20(&T x, &S (&T) f) { if (&S y := f(x)) return y; throw "no"; }
// > h1([1,2]);
// > h1(["a"]);
// > h1([1,"a"]);
// > h1([]);
// > h2(<1,2>);
// > h2(<1,"a">);
// > h2(<"a",1>);
// > h3(<1,2>, []);
// > h3(<"a",2>, ["b"]);
// > h3(<"a",2>, [1]);
// > h4([1,2,3], 2);
// > h4([1,2,3], 4);
// > h4(["a",2,3], 3);
// > h5(leaf(3));
// > h5(pair(leaf("a"), leaf("b")));
// > h6([1,2]);
// > h6([1,"a"]);
// > h7([1,2]);
// > h8(1, [1,"a",2]);
// > h8("a", [1,"a",2]);
// > h9(1, 2);
// > h9(1, "a");
// > h9(1, [2]);
// > h9(1, ["a"]);
// > h10(1, 2);
// > h10(1, "a");
// > h11(1, [1,"a",<2,"b">]);
// > h11("a", [1,"a",<2,"b">]);
// > h12([1,2,3]);
// > h12(["a"]);
// > h13(1, [2]);
// > h13(1, ["a"]);
// > h13("a", [1]);
// > h14([2, 3]);
// > h14([1.5]);
// > h14(["a"]);
// > h15(1, [1,"a",2]);
// > h16(1, 2);
// > h16(1, "a");
// > h17(1, 2);
// > h17(1, "a");
// > h18({1});
// > h18({});
// > h19(<1,"a">);
// > h20(1, str(int x) { return "<x>"; });
// > h20(1, int(int x) { return x; });
// > h2(<1,2>) + 1;
