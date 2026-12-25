module Generics
// Functions with type parameters.
import IO;
import List;
data Box[&T] = box(&T content) | empty();
&T same(&T x) = x;
&T first(list[&T] l) { if ([&T h, *_] := l) return h; throw "empty"; }
&T head2(list[&T] l) { for (x <- l) return x; throw "empty"; }
&T <: num larger(&T <: num a, &T <: num b) = a > b ? a : b;
&T <: num add(&T <: num a, &T <: num b) { return a + b; }
list[&T] twice(&T x) { list[&T] r = [x]; r += x; return r; }
list[&T] twice2(&T x) { r = [x]; r += [x]; return r; }
&T local(&T x) { &T y = x; y = x; return y; }
&T wrong(&T x) { &T y = 1; return y; }
&T wrong2(&T x) { return 1; }
&T <: int bounded(&T <: int x) = x;
map[&K, list[&V]] group(rel[&K, &V] r) { map[&K, list[&V]] m = (); for (<k, v> <- r) m[k]?[] += [v]; return m; }
rel[&B, &A] inverse(rel[&A, &B] r) = {<b, a> | <a, b> <- r};
list[&U] mapped(list[&T] l, &U (&T) f) = [f(x) | x <- l];
&T folded(list[&T] l, &T z, &T (&T, &T) f) { r = z; for (x <- l) r = f(r, x); return r; }
&T unbox(Box[&T] b, &T other) = b is box ? b.content : other;
Box[&T] boxed(&T x) = box(x);
&T key(&T x, &T other = x) = other;
int key2(&T x, list[&T] others = [x]) = size(others);
&T (&T) identity() = &T(&T x) { return x; };
bool typed(value v) = int _ := v;
&T guard(&T x) = x when str _ := x;
default &T guard(&T x) = x;
&T onlyList(list[&T] l, &T x) = x;
&T varied(&T x, &T xs...) = xs == [] ? x : xs[0];
void nothing(&T x) { return; }
&T caught(&T x) { try { return 1; } catch: return x; }
value reified(&T x) { &T y = x; return same(y); }
list[&T] sorted(list[&T] l, bool (&T, &T) less) { if ([*a, x, y, *b] := l, less(y, x)) return sorted([*a, y, x, *b], less); return l; }
&T calls(&T x) = local(same(head2(twice(x))));
&T nested(list[list[&T]] l) = head2(head2(l));
&T failing(&T x) { fail; }
default &T failing(&T x) { return x; }
// > same(1);
// > same("a");
// > same([]);
// > first([1,2]);
// > first(["a"]);
// > first([]);
// > head2([1, "a"]);
// > head2([]);
// > larger(1, 2);
// > larger(1.5, 2);
// > larger("a", 2);
// > add(1, 2);
// > add(1, 2.5);
// > add(1r2, 2);
// > twice(3);
// > twice("a");
// > twice2("a");
// > local(<1, "a">);
// > wrong("a");
// > wrong(2);
// > wrong2("a");
// > wrong2(2);
// > bounded(3);
// > bounded("a");
// > group({<1, "a">, <1, "b">, <2, "c">});
// > group({});
// > inverse({<1, "a">, <2, "b">});
// > mapped([1,2,3], int(int x) { return x + 1; });
// > mapped([1,2,3], str(int x) { return "<x>"; });
// > mapped([], str(int x) { return "<x>"; });
// > mapped([1,2,3], str(str x) { return x; });
// > folded([1,2,3], 0, int(int a, int b) { return a + b; });
// > folded(["a","b"], "", str(str a, str b) { return a + b; });
// > unbox(box(3), 4);
// > unbox(empty(), 4);
// > unbox(box("a"), "b");
// > boxed(3);
// > boxed("a").content;
// > key(1);
// > key(1, other = 2);
// > key(1, other = "a");
// > key2(1);
// > key2(1, others = [1,2]);
// > identity()(4);
// > typed(3);
// > guard("a");
// > guard(1);
// > onlyList([1], "a");
// > onlyList([], "a");
// > onlyList([1], 2);
// > varied(1);
// > varied(1, 2, 3);
// > varied(1, "a");
// > nothing(1);
// > caught("a");
// > caught(3);
// > reified(3);
// > sorted([3,1,2], bool(int a, int b) { return a < b; });
// > calls("a");
// > calls(2);
// > nested([[1,2],[3]]);
// > nested([[]]);
// > failing(3);
// > x = twice(3); x += ["a"];
// > y = head2([1, "a"]); y = "b";
