module Reducers
import IO;
import List;
value r1(list[list[int]] ll) = (0 | it + (0 | it + x | x <- l) | l <- ll);
value r2(list[list[int]] ll) = (0 | (0 | it + x | x <- l) + it | l <- ll);
value r3(list[int] l) = (0 | it + x | x <- l, it < 5);
value r4(list[int] l) = (0 | (it | it + y | y <- l) + x | x <- l);
value r8(list[int] l) = (0 | it + x | x <- l, y := (1 | it * z | z <- l), y > 1);
value r9(list[int] l) = (0 | it + n | x <- l, [*_, int n, *_] := [x, x]);
value r10(list[int] l) = (0 | it + size([z | z <- l, z < it]) + 1 | x <- l);
value r11(list[int] l) = ([] | it + [(0 | it + x + y | y <- l)] | x <- l);
value r12(list[int] l) { int f(int n) { return (n | it + x | x <- l); } return (0 | it + f(x) | x <- l); }
value r13(list[int] l) = (0 | it + x | x <- l, (0 | it + y | y <- l) > 3);
value r14(list[int] l) = (0 | it + x | int x <- l, any(y <- l, y > x));
// > r1([[1,2],[3]]);
// > r2([[1,2],[3]]);
// > r3([1,2,3,4]);
// > r4([1,2]);
// > r8([1,2,3]);
// > r9([1,2,3]);
// > r10([1,2,3]);
// > r11([1,2,3]);
// > r12([1,2,3]);
// > r13([1,2,3]);
// > r14([1,2,3]);
