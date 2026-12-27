module Errors
import IO;
data D = c(int a, str b) | d(int a, int k = 3) | e();
int div(int a, int b) = a / b;
int md(int a, int b) = a % b;
int idx(list[int] l, int i) = l[i];
int idx2(list[int] l) { return 1 +
   l[7]; }
int key(map[str,int] m, str k) = m[k];
int fld(D x) = x.a;
str fld2(D x) = x.b;
int fld3(D x) = x.k;
value fld4(D x) = x.zz;
int fldv(value x) = x.a;
D upd(D x) = x[a = 5];
D upd2(D x) = x[b = "q"];
D upd3(D x) = x[b = 3];
D setf(D x) { x.a = 7; return x; }
D setf2(D x) { x.b = "z"; return x; }
D setf3(D x) { x.k += 4; return x; }
D setf4(D x) { x.k ?= 9; return x; }
D setf5(D x) { x.a = "s"; return x; }
list[int] seti(list[int] l, int i) { l[i] = 9; return l; }
list[int] seti2(list[int] l, int i) { l[i] += 9; return l; }
list[int] seti3(list[int] l) { l[0] = "a"; return l; }
map[str,int] setm(map[str,int] m, str k) { m[k] = 1; return m; }
map[str,int] setm2(map[str,int] m, str k) { m[k] += 1; return m; }
map[str,int] setm3(map[str,int] m, str k) { m[k] ? 10 += 1; return m; }
map[str,int] setm4(map[str,int] m) { m[1] = 1; return m; }
map[str,list[int]] setm5(map[str,list[int]] m, str k) { m[k] ? [] += [1]; return m; }
value setm6() { m = (); m["a"] = 1; m[2] = "b"; return m; }
value setl() { l = [1]; l[0] = "b"; return l; }
int uninit() { int x; return x; }
int uninit2() { int x; x += 1; return x; }
int uninit3(bool b) { int x; if (b) x = 1; return x; }
int uninit4() { list[int] l; return l[0] ? 5; }
int uninit5() { int x; return x ? 5; }
bool uninit6() { int x; return x?; }
int uninit7() { int x; x ?= 4; return x; }
int uninit8() { int x; int y = x + 1; return y; }
value uninit9() { list[int] l; l += 1; return l; }
bool uninit10() { D x; return x is c; }
int undecl() = zzz;
int undecl2() = zzz(1);
int undecl3() { zzz += 1; return 1; }
int undecl4() = zzz[0] ? 5;
int undecl5() = (zzz) ? 5;
int undecl6(map[int,int] m) = m[zzz] ? 5;
int undecl7() { Foo x = 1; return 1; }
int undecl8() { Foo x; return 1; }
int undecl9() { zzz.a = 1; return 1; }
int undecl10() = Zz::f(1);
bool isC(D x) = x is c;
bool isC2(value x) = x is c;
bool hasA(D x) = x has a;
bool hasA2(D x) = x has b;
int opt(map[str,int] m) = m["a"] ? 0;
int opt2(list[int] l) = l[3] ? 0;
int opt3(D x) = x.k ? 17;
int opt4(D x) = x.a ? 17;
int opt5(list[int] l) = l[div(1, 0)] ? 0;
int opt6(map[str,map[str,int]] m) = m["a"]["b"] ? 1;
int opt7() = div(1, 0) ? 3;
int opt8(value v) = v[0] ? 3;
bool def(map[str,int] m) = m["a"]?;
bool def2(D x) = x.k?;
bool def3(D x) = x.zz?;
bool def4(list[int] l) = l[1]?;
bool def5() = div(1, 0)?;
bool def6(list[int] l) = l[div(1,0)]?;
int notFun(int x) = x(1);
int notFun2(value v) = v(1);
int arity(int x) = div(x);
int arity2(int x) = div(x, "a");
int arity3(int x) = div(x, 1, 2);
D consBad() = c(1, 2);
D consBad2() = c(1);
D consKw() = d(1, k = "s");
D consKw2() = d(1, zz = 1);
value plusBad() = 1 + "a";
value plusBad2(value a, value b) = a + b;
value minusBad() = "a" - 1;
value ltBad() = "a" < 1;
value ltBad2(value a, value b) = a < b;
value eqMix(value a, value b) = a == b;
value negBad() = -"a";
value inBad() = 1 in 3;
value rangeBad() = [1.."a"];
value rangeBad2() = [0 .. 3][1];
value rng(num a, num b) = [a..b];
value rng2(int a, int b, int c) = [a,b..c];
value enumBad() = [x | x <- 3];
value enumBad2(value v) = [x | x <- v];
value enumBad3() { for (str s <- [1,2]) return s; return 0; }
value matchBad() = "a" := 1;
value matchBad2() { if (int x := "a") return x; return 0; }
value matchBad3() = c(_, _) := 1;
value unk() { if (zork(1) := 3) return 1; return 0; }
value tupBad() { <a, b> = <1, 2, 3>; return a; }
value tupBad2() { <a, b> = 3; return a; }
value tupBad3(value v) { <a, b> = v; return a; }
value tupBad4() { int a = 0; <a, b> = <"s", 2>; return a; }
value sliceBad() = [1,2,3][1.."a"];
value sliceBad2(value v) = v[1..2];
value sliceSt() = [1,2,3,4,5,6][0,2..5];
value proj(rel[int,int,int] r) = r<2,0>;
value proj2(rel[int a,int b] r) = r<b>;
value proj3(rel[int a,int b] r) = r<c>;
value sub(rel[int,int] r) = r[1];
value sub2(rel[int,int,int] r) = r[1,_];
value sub3(rel[int,int,int] r) = r[_,"a"];
value sub4(list[int] r) = r[1,2];
value mapDup() = (1: 2, 1: 3);
value mapDup2(int a, int b) = (a: 2, b: 3);
value joinIt(rel[int,int] a, value b) = a join b;
value composeBad(int a) = {<1,2>} o a;
// > div(1, 0);
// > md(1, 0);
// > idx([1], 3);
// > idx([1], -1);
// > idx([1], -2);
// > idx2([1]);
// > key(("a": 1), "b");
// > fld(c(1, "a"));
// > fld2(d(1));
// > fld3(d(1));
// > fld3(c(1, "a"));
// > fld4(e());
// > fldv(e());
// > upd(c(1, "a"));
// > upd2(d(1));
// > upd3(c(1, "a"));
// > setf(c(1, "a"));
// > setf2(d(1));
// > setf3(d(1));
// > setf4(d(1));
// > setf4(d(1, k = 2));
// > setf5(c(1, "a"));
// > seti([1,2], 1);
// > seti([1,2], 2);
// > seti2([1,2], 1);
// > seti3([1]);
// > setm((), "a");
// > setm2((), "a");
// > setm2(("a": 4), "a");
// > setm3((), "a");
// > setm3(("a": 4), "a");
// > setm4(());
// > setm5((), "a");
// > setm6();
// > setl();
// > uninit();
// > uninit2();
// > uninit3(true);
// > uninit3(false);
// > uninit4();
// > uninit5();
// > uninit6();
// > uninit7();
// > uninit8();
// > uninit9();
// > uninit10();
// > undecl();
// > undecl2();
// > undecl3();
// > undecl4();
// > undecl5();
// > undecl6((1:1));
// > undecl7();
// > undecl8();
// > undecl9();
// > undecl10();
// > isC(e());
// > isC2(c(1, "a"));
// > hasA(e());
// > hasA(d(1));
// > hasA2(d(1));
// > opt(());
// > opt(("a": 3));
// > opt2([]);
// > opt3(d(1));
// > opt3(d(1, k = 5));
// > opt3(e());
// > opt4(e());
// > opt5([1]);
// > opt6(("a": ()));
// > opt7();
// > opt8([1]);
// > def(());
// > def2(d(1));
// > def3(d(1));
// > def4([1,2]);
// > def5();
// > def6([1]);
// > notFun(1);
// > notFun2(1);
// > notFun2(div);
// > arity(1);
// > arity2(1);
// > arity3(1);
// > consBad();
// > consBad2();
// > consKw();
// > consKw2();
// > plusBad();
// > plusBad2(1, 2);
// > minusBad();
// > ltBad();
// > ltBad2(1, 2);
// > eqMix(1, 1.0);
// > negBad();
// > inBad();
// > rangeBad();
// > rangeBad2();
// > rng(1, 3.5);
// > rng(3, 1);
// > rng2(1, 3, 9);
// > rng2(1, 1, 9);
// > enumBad();
// > enumBad2([1]);
// > enumBad3();
// > matchBad();
// > matchBad2();
// > matchBad3();
// > unk();
// > tupBad();
// > tupBad2();
// > tupBad3(<1,2>);
// > tupBad4();
// > sliceBad();
// > sliceBad2([1,2,3]);
// > sliceSt();
// > proj({<1,2,3>});
// > proj2({<1,2>});
// > proj3({<1,2>});
// > sub({<1,2>,<2,3>});
// > sub2({<1,2,3>});
// > sub3({<1,2,3>});
// > sub4([1,2]);
// > mapDup();
// > mapDup2(1, 1);
// > joinIt({<1,2>}, 3);
// > composeBad(3);
