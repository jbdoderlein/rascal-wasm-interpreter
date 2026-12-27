module Values
import IO;
import List;
import Set;
import String;
import util::Math;
alias Nat = int;
data P = p(int x, list[int] ys) | q(P l, P r);
int big() { int x = 9223372036854775807; return x + 1; }
int big2() { int x = 4611686018427387904; x += x; x += 1; return x - x + x; }
int big3() { int x = 1; for (_ <- [0..70]) x *= 2; return x; }
int big4() { int x = 1; for (_ <- [0..70]) x *= 2; return x / 3 % 1000; }
int big5() { x = 4611686018427387904; y = -x - x; return -y; }
bool big6() { int x = 1; for (_ <- [0..64]) x *= 2; return x > 5 && x == 18446744073709551616 && x != 3; }
list[int] big7() { x = 9223372036854775806; return [i | i <- [x..x + 3]]; }
int divs(int a, int b) = a / b * 1000 + a % b;
real reals() = 1.5 * 2;
num nums(num a) { a += 1; a *= 1.5; return a; }
rat rats() = 1r3 + 1;
Nat nat(Nat n) { Nat m = n; m += 1; return m * n; }
value vals(value v) { v = 3; return v; }
value vals2(value v) { value w = v; return w == v; }
value vals3() { value w = 1; return w + 1; }
value vals4() { num w = 1; return w + 1; }
value vals5(num w) { if (int i := w) return i * 2; return w; }
str tpl(int n) = "a<n>
  '  b<n + 1>
  '    <n>x";
str tpl2(str s) { return "  <s>|
    '    <s>|"; }
str tpl3(list[int] l) = "<for (x <- l) {>  <x>
    '<}>end";
str tpl4(int n) = "<if (n > 1) {>big<} else {>small<n><}>";
str tpl5(int n) { int c = 0; r = "<while (c < n) {><c>,<c += 1;}>"; return r + "<c>"; }
str tpl6(value v) = "<v>";
str esc() = "a\tb\"c\<d\>\\";
str uni() { str s = "h\u00e9\U01F600"; return s + "<size(s)>" + s[1]; }
str strs(str a, str b) = a < b ? a + b : b * 1;
str strCmp(str a, str b) = "<a < b><a <= b><a == b><a != b><a > b>";
bool bools(bool a, bool b) = a < b;
bool bools2(bool a, bool b) = a == b;
list[value] sl(list[int] l) = [l[1..], l[..2], l[..-1], l[-2..], l[3..0]];
str slS(str s) = s[1..3] + s[..-1] + s[-1];
list[int] sla(list[int] l) { l[1..3] = [7,8,9]; return l; }
list[int] sla2(list[int] l) { l[0..2] += [1]; return l; }
list[list[int]] nest(list[list[int]] l) { l[0][1] = 5; l[1] += [4]; return l; }
map[str,list[int]] nestM(map[str,list[int]] m) { m["a"][0] = 5; m["b"] = []; m["b"] += [1]; return m; }
P upd(P v) { v.ys[0] = 3; v.x += 1; return v; }
P upd2(P v) { v.l.x = 3; v.r.ys += [1]; return v; }
tuple[int a, str b] tup() { tuple[int a, str b] t = <1, "a">; t.a = 5; t[1] = "z"; return t; }
int tupF(tuple[int a, str b] t) = t.a;
list[tuple[int,int]] gens(int n) = [<i, j> | i <- [0..n], j <- [i..n], (i + j) % 2 == 0];
set[int] sets(list[int] l) = {x % 3 | x <- l};
map[int,int] maps(list[int] l) = (x % 3 : x | x <- l);
list[int] filt(list[value] l) = [x | int x <- l];
list[int] filt2(list[value] l) = [x | <int x, 1> <- l];
list[int] filt3(list[value] l) = [x * y | <int x, int y> <- l, x > 1, int z := x + y, z % 2 == 1];
list[value] multi(list[int] l) = [x, x + 1 | x <- l];
list[value] spl(list[int] l) = [0, *l, *[y | y <- l, y > 1], *{1}, *l];
set[value] splS(list[int] l) = {0, *l, *l};
int red(list[int] l) = (1 | it * x | x <- l, x != 0);
int red3(list[list[int]] l) = (0 | it + (0 | it + y | y <- x) | x <- l);
list[int] setPat(set[int] s) = sort([x * y | {int x, *_, int y} := s]);
int desc(P v) = (0 | it + n | /p(int n, _) := v);
int desc2(value v) { int c = 0; for (/int n := v) c += n; return c; }
int vis(P v) { int c = 0; visit (v) { case p(int n, _): c += n; } return c; }
P vis2(P v) = visit (v) { case p(int n, l) => p(n + 1, l) when n > 1 };
P vis3(P v) { return visit (v) { case int n: { if (n > 5) insert n * 2; } }; }
int regex(str s) { if (/^<a:[a-z]+>-<b:[0-9]+>$/ := s) return size(a) + toInt(b); return 0; }
int regex2(str s) { int c = 0; while (/<x:[0-9]>/ := s) { c += toInt(x); s = replaceFirst(s, x, ""); } return c; }
int regex3(str s) { switch (s) { case /^a/: return 1; case /b$/: return 2; } return 3; }
bool notMatch(list[int] l) = [*_, 3, *_] !:= l;
bool inS(int x, set[int] s) = x in s && x notin {1};
value ops(set[int] a, set[int] b) = <a + b, a - b, a & b, a < b, a <= a, a * b>;
value ops2(list[int] a, list[int] b) = <a + b, a - b, a & b, a < b, [1] + 2>;
value ops3(rel[int,int] r) = <r+, r*, r o r, r<1,0>, r[1]>;
value ops4(map[int,int] a, map[int,int] b) = <a + b, a - b, a & b, a<1>, a == b>;
value lits2() = <|file:///a/b.txt|, 1.0, "x">;
loc locs(loc l) { l.path = "/z"; return l + "q"; }
str locF(loc l) = l.scheme + l.file;
int solveV(int n) { int x = n; solve (x) { x = x / 2; } return x; }
int absInt(int x) = x < 0 ? -x : x;
value ifNoElse(bool b) { if (b) 3; return 1; }
int chain(int a) { int b = a; int c = 0; c = b = a + 1; return b * 10 + c; }
int chain2(int a) { b = c = a + 1; return b * 10 + c; }
bool cmp(value a, value b) = a == b;
bool cmp2(num a, num b) = a == b;
bool cmp3(int a, num b) = a <= b;
bool eqTyped(int a, real b) = a == b;
int modn(int a, int b) = a mod b;
list[int] rev(list[int] l) = [l[i] | i <- [size(l)-1..-1]];
list[int] lc(int n) { l = []; int i = n; while (i > 0) { l = [i] + l; i -= 1; } return l; }
int isum(set[int] s) { int t = 0; for (x <- s) t = t * 10 + x; return t; }
int msum(map[int,int] s) { int t = 0; for (x <- s) t = t * 10 + s[x]; return t; }
int nsum(value n) { int t = 0; if (node m := n) for (int x <- m) t = t * 10 + x; return t; }
int tsum(tuple[int,int] n) { int t = 0; for (int x <- n) t = t * 10 + x; return t; }
list[value] anys(list[int] l) = [any(x <- l, x > 1), any(int x <- l, x > 9), all(x <- l, x > 0), any(x <- l, y <- l, x + y == 3)];
int compound(int x) { x -= 1; x *= 3; x /= 2; return x; }
bool cb(bool x) { x &= true; return x; }
int cond3(int x) = (x > 1 && x < 5 || x == 9) ? 1 : 0;
bool impl(bool a, bool b) = a ==> b;
bool equiv(bool a, bool b) = a <==> b;
// > big();
// > big2();
// > big3();
// > big4();
// > big5();
// > big6();
// > big7();
// > divs(-7, 2);
// > divs(7, -2);
// > reals();
// > nums(1);
// > rats();
// > nat(4);
// > vals("a");
// > vals2(3);
// > vals3();
// > vals4();
// > vals5(4);
// > vals5(2.5);
// > tpl(1);
// > tpl2("q\nr\n");
// > tpl3([1,2]);
// > tpl4(1);
// > tpl4(2);
// > tpl5(3);
// > tpl6(<1,"a",[2]>);
// > esc();
// > uni();
// > strs("a","b");
// > strs("b","a");
// > strCmp("a","b");
// > bools(false,true);
// > bools2(true,true);
// > sl([1,2,3,4]);
// > slS("abcd");
// > sla([1,2,3,4]);
// > sla2([1,2,3,4]);
// > nest([[1,2],[3]]);
// > nestM(("a":[1]));
// > upd(p(1,[1]));
// > upd2(q(p(1,[]),p(2,[])));
// > upd2(p(1,[1]));
// > tup();
// > tupF(<3,"a">);
// > gens(4);
// > sets([1,2,3,4,5]);
// > maps([1,2,3,4,5]);
// > filt([1,"a",2]);
// > filt2([<1,1>,<2,2>,3]);
// > filt3([<1,1>,<2,3>,<2,2>,<"a",1>]);
// > multi([1,2]);
// > spl([1,2]);
// > splS([1,2]);
// > red([2,0,3]);
// > red3([[1,2],[3]]);
// > setPat({1,2,3});
// > desc(q(p(1,[2]),p(3,[])));
// > desc2(q(p(1,[2]),p(3,[])));
// > vis(q(p(1,[2]),p(3,[])));
// > vis2(q(p(1,[2]),p(3,[])));
// > vis3(q(p(1,[12]),p(7,[])));
// > regex("ab-12");
// > regex2("a1b2");
// > regex3("ab");
// > regex3("bb");
// > notMatch([1,2]);
// > inS(2,{2});
// > ops({1,2},{2,3});
// > ops2([1,2],[2,3]);
// > ops3({<1,2>,<2,3>});
// > ops4((1:2),(1:3,2:4));
// > lits2();
// > locs(|file:///a/b.txt|);
// > locF(|file:///a/b.txt|);
// > solveV(9);
// > absInt(-3);
// > ifNoElse(true);
// > ifNoElse(false);
// > chain(1);
// > chain2(1);
// > cmp(1,1.0);
// > cmp2(1,1.0);
// > cmp3(1,1.0);
// > eqTyped(1,1.0);
// > modn(-7,3);
// > modn(1,0);
// > rev([1,2,3]);
// > lc(4);
// > isum({3,1,2});
// > msum((3:1,1:2));
// > nsum("f"(1,2,"a",3));
// > tsum(<4,5>);
// > anys([1,2]);
// > anys([]);
// > compound(6);
// > cb(true);
// > cond3(9);
// > impl(true,false);
// > equiv(false,false);
