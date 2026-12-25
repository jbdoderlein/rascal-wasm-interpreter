module SpansDiffer
// The location of an error after each form of expression.
import IO;
import List;
data D = c(int x, int w = 2);
value a56(int n, bool b, list[int] l, map[int,int] m, tuple[int a, str b] t, D d, str s, rel[int,int] rl, rel[int,int,int] rl2) { datetime z = $2020-01-01$; z = d is c  ; return z; }
value b56(int n, bool b, list[int] l, map[int,int] m, tuple[int a, str b] t, D d, str s, rel[int,int] rl, rel[int,int,int] rl2) { if (datetime z := (d is c ) ) return 1; return 2; }
value c56(int n, bool b, list[int] l, map[int,int] m, tuple[int a, str b] t, D d, str s, rel[int,int] rl, rel[int,int,int] rl2) = [z | datetime z <- [d is c]];
value e56(int n, bool b, list[int] l, map[int,int] m, tuple[int a, str b] t, D d, str s, rel[int,int] rl, rel[int,int,int] rl2) = {1} join (d is c );
// > a56(4, true, [1,2], (1:2), <3,"a">, c(3), "st", {<1,2>}, {<1,2,3>});
// > b56(4, true, [1,2], (1:2), <3,"a">, c(3), "st", {<1,2>}, {<1,2,3>});
// > c56(4, true, [1,2], (1:2), <3,"a">, c(3), "st", {<1,2>}, {<1,2,3>});
// > e56(4, true, [1,2], (1:2), <3,"a">, c(3), "st", {<1,2>}, {<1,2,3>});
