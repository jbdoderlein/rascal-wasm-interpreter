module Patterns
import IO;
import List;
import Set;
data D = c(int x, int w = 2) | l(D a, D b) | v(value z);
data F = nope();
int undef(zork(int x)) = x;
int callUndef(value v) = undef(v);
int single(c(int x)) = x;
int callSingle(value v) = single(v);
int callSingle2() = single(l(c(1), c(2)));
int kwPat(c(int x, w = int q)) = x + q;
int callKw(D d) = kwPat(d);
list[value] listSearch(list[int] l) { r = []; for ([*a, int x, *b] := l, x > 1) r += [<a, x, b>]; return r; }
list[value] listSearch2(list[int] l) = [<a, b> | [*a, *b] := l];
list[value] listSearch3(list[int] l) = [<a, x> | [*a, x, *_, x, *_] := l];
int setSearch(set[int] s) = (0 | it + x * size(r) | {int x, *r} := s);
int setSearch2(set[set[int]] s) = (0 | it + x | {{int x, *_}, *_} := s);
value becomes(value v) { if (y : [int a, *_] := v) return <y, a>; return 0; }
value becomes2(value v) { if (list[int] y : [_, _] := v) return y; return 0; }
value becomes3(value v) { if (int y : 3 := v) return y + 1; return 0; }
value becomes4(value v) { if (str y : /a/ := v) return y + "!"; return 0; }
value anti(value v) { if ([!3, int q] := v) return q; return 0; }
value anti2(list[int] v) { if (![_] := v) return 1; return 0; }
list[int] deep(value v) = [n | /int n := v];
list[value] deep2(value v) = [x | /c(x) := v];
list[value] deep3(D v) = [x | /D x := v];
value deep4(value v) { if (/y : c(3) := v) return y; return 0; }
value typed(value v) { switch (v) { case list[int] _: return 1; case set[int] _: return 2; case map[int, str] _: return 3; case tuple[int, int] _: return 4; case D _: return 5; case real _: return 6; case num _: return 7; case loc _: return 8; case node _: return 9; case list[value] _: return 10; } return 0; }
value nodePat(node n) { if (str f(int a, _) := n) return f + "<a>"; return 0; }
value nodePat2(node n) { if ("k"(int a, z = int b) := n) return a + b; return 0; }
value tuplePat(value v) { if (<int a, <b, _>> := v) return <a, b>; return 0; }
value tuplePat2(value v) { if (<a, a> := v) return a; return 0; }
value tuplePat3(value v) { if (<int a, int a> := v) return a; return 0; }
value forTuple(rel[int, str] r) { s = ""; for (<int a, str b> <- r) s += "<a><b>"; return s; }
value forTuple2(list[value] r) { s = ""; for (<int a, b> <- r) { s += "<a><b>"; a = 5; b = 6; } return s; }
value mapLit(value v) { if ((1 : 2) := v) return 1; return 0; }
value litPat(value v) { switch (v) { case 1: return "i"; case 1.5: return "r"; case "s": return "s"; case true: return "b"; case |a:///b|: return "l"; case -1: return "n"; } return "x"; }
value interp(str s, str p) { if (/<p>/ := s) return 1; return 0; }
value exprPat(int n) { if ([n, int m] := [1, 2]) return m; return 0; }
value strWild(value s) { if (str _ := s) return 1; return 0; }
value order(set[int] s) = [x | x <- s];
value order2(map[str,int] m) = [<k, m[k]> | k <- m];
value order3(set[str] s) { r = ""; for (x <- s) r += x; return r; }
value rangeLit() { r = 0; for (3 <- [1..5]) r += 1; return r; }
value rangeRe() { value r = 0; for (i <- [0..3]) { r = i; i = "a<i>"; r = i; } return r; }
value rangeRe2() { r = 0; for (int i <- [0..3]) { i = 1.5; r += i; } return r; }
value enumB(list[int] l) { b = (int x <- l); return b; }
value enumW(list[int] l) { int n = 0; while (int x <- l, x > n) { n = x; print(n); } return n; }
value itClosure(list[int] l) { fs = (int() { return 0; } | int() { return x; } | x <- l); return fs(); }
value itClosure2(list[int] l) { fs = ([] | it + [int() { return size(it) + x; }] | x <- l); return [f() | f <- fs]; }
value setFun() = {inc, inc};
value setFun2() { return size({inc, eff()}); }
value setFun3() { return {inc, dec, eff()}; }
value mapFun() = (inc : eff(), inc : eff());
int inc(int x) = x + 1;
int dec(int x) = x - 1;
int eff() { print("e"); return 1; }
value neg(int n) { if (!(int x := n)) return 1; else return 2; }
value neg2(value n) { if (int _ !:= n) return 1; else return 2; }
value whileAny(list[int] l) { int n = 0; while (any(x <- l, x > n)) n += 1; return n; }
int gu;
int gRead() = gu;
int gAdd() { gu += 1; return gu; }
int gOpt() = gu ? 4;
int gDef() { gu ?= 3; return gu; }
bool gIs() = gu?;
int initA = setB();
int initB = 2;
int setB() { initB = 7; return initB; }
int initC = readD();
int initD = 5;
int undeclLater() { zq = 3; return zq; }
// > callUndef(c(1));
// > callUndef(3);
// > callUndef("zork"(4));
// > callSingle(c(3));
// > callSingle(3);
// > callSingle("c"(5));
// > callSingle2();
// > callKw(c(1));
// > callKw(c(1, w = 4));
// > listSearch([1,2,3]);
// > listSearch2([1,2]);
// > listSearch3([1,2,1,2]);
// > setSearch({1,2,3});
// > setSearch2({{1,2},{3}});
// > becomes([1,2]);
// > becomes2([1,2]);
// > becomes2([1,"a"]);
// > becomes3(3);
// > becomes4("bab");
// > anti([1,2]);
// > anti([3,2]);
// > anti2([1,2]);
// > deep([1,<2,"a">,c(5)]);
// > deep2([c(1),l(c(2),v(c(3)))]);
// > deep3(l(c(2),v(c(3))));
// > deep4([c(1),v(c(3))]);
// > typed([1]);
// > typed([]);
// > typed({});
// > typed((1:"a"));
// > typed(<1,2>);
// > typed(c(1));
// > typed(1.5);
// > typed(1);
// > typed(|a:///b|);
// > typed("n"());
// > typed(["a"]);
// > nodePat("g"(1,2));
// > nodePat2("k"(1,z=3));
// > tuplePat(<1,<2,3>>);
// > tuplePat2(<1,1>);
// > tuplePat2(<1,2>);
// > tuplePat3(<1,2>);
// > forTuple({<1,"a">,<2,"b">});
// > forTuple2([<1,"a">,<"b",2>,3,<2,2>]);
// > mapLit((1:2));
// > litPat(1);
// > litPat(1.5);
// > litPat("s");
// > litPat(true);
// > litPat(|a:///b|);
// > litPat(-1);
// > interp("abc","b");
// > exprPat(1);
// > exprPat(2);
// > strWild("a");
// > order({5,3,9,1});
// > order2(("b":1,"a":2));
// > order3({"z","a","m"});
// > rangeLit();
// > rangeRe();
// > rangeRe2();
// > enumB([1]);
// > enumB([]);
// > enumW([1,3,2]);
// > itClosure([1,2]);
// > itClosure2([1,2]);
// > setFun();
// > setFun2();
// > setFun3();
// > mapFun();
// > neg(1);
// > neg2("a");
// > whileAny([1,3]);
// > gRead();
// > gAdd();
// > gOpt();
// > gIs();
// > gDef();
// > gRead();
// > <initA, initB, initC>;
// > setB();
// > initB;
// > undeclLater();
// > zq;
