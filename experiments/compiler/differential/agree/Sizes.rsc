module Sizes
// `size` needs the library module of its argument.
import List;
import Map;
value a1(list[int] l) = size(l);
value a2(set[int] s) = size(s);
value a3(map[int, int] m) = size(m);
value a4(str s) = size(s);
value a5(value v) = size(v);
value a6(node n) = size(n);
value a7(list[int] l) = size(l, l);
value a8() = size();
value a9(list[int] l) = List::size(l);
value a10(list[int] l) = size(l, by = 1);
value a11(list[int] l) { f = size; return f(l) + 1; }
value a12(list[int] l) = [size(x) | x <- [l, [], l + l]];
value a13(lrel[int, int] l) = size(l);
int size(int n) = n;
value b1(list[int] l) = size(l) + size(7);
// > a1([1, 2])
// > a2({1, 2})
// > a3((1: 2))
// > a4("añb")
// > a5([1])
// > a6("f"(1))
// > a7([1])
// > a8()
// > a9([1])
// > a10([1])
// > a11([1])
// > a12([1])
// > a13([<1, 2>])
// > b1([1])
// > size([1, 2]);
// > size({1, 2});
// > size("abc");
