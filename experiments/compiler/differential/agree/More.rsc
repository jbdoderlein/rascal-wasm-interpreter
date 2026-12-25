module More
import IO;
import List;
int tmpl(int n) { int c = n; str s = "a<for (i <- [0..n]) {><i>,<}>b<if (n > 1) {>y<} else {>z<}>"; print(s); return size(s2(s)) + c; }
list[str] s2(str s) = [s];
str indent(str s) = "x {
                    '  <s>
                    '  <inner(s)>
                    '}";
str inner(str s) = "y {
                   '  <s>
                   '}";
value lateGlobal(int n) { int k = n; void go() { k += 1; } go(); return k; }
int closureParam(int x, int y = 2) { f = int(int z = x + y) { return z * 2; }; return f() + f(z = 1); }
int(int) adder(int n) = int(int m) { return n + m; };
int useAdder() = adder(3)(4) + ([adder(1), adder(2)][1])(10);
int fnList() { l = [adder(1), adder(5)]; int r = 0; for (f <- l) r = r * 10 + f(1); return r; }
int fnMap(str k) { m = ("a" : adder(1), "b" : adder(2)); return m[k](1); }
int fnOr(int(int) f) { return (f + adder(100))(1); }
int partial(int n) { if (n == 1) return n; else throw n; }
int catchTyped(int n) { try { return partial(n); } catch int m: { return -m; } finally { print("f"); } }
int finallyWins(int n) { try { return partial(n); } catch int m: return -m; finally { n = 99; } }
int stateThrow(int n) { int s = 0; try { s = 5; partial(n); s = 6; } catch: s += 100; return s; }
int nestedTry(int n) { try { try { partial(n); } catch str _: return 1; } catch int k: return k * 2; return 0; }
@memo int m1(int x, int y = x) { print("*"); return x + y; }
int memoErr(int x) { return m1(x) + m1(x) + m1(x, y = 0); }
test bool tt(int x) = x == x;
bool tests() = tt(1);
int bigSwitch(str s) { switch (s) { case "a": return 1; case "b": return 2; case /c+/: return 3; case str t: { if (size(s2(t)) == 1) return 4; } } return 5; }
int orCall(bool a, bool b) { if (a || b) return 1; else return 2; }
int longElse(int n) { if (n == 1) return 1; else if (n == 2) return 2; else if (int k := n, k > 5) return k; else return 0; }
tuple[int, int] multi(int n) { <a, b> = <n, n + 1>; <a, b> = <b, a>; return <a, b>; }
int glob = 0;
void eff(int n) { glob = glob * 10 + n; }
int ef(int n) { eff(n); return n; }
value order() { glob = 0; x = [ef(1), ef(2) + ef(3)] + ef(4); (ef(5) : ef(6)); <ef(7), ef(8)>; return <x, glob>; }
value order2() { glob = 0; l = [1,2,3,4]; l[ef(1)] = ef(2); m = (1 : 1); m[ef(3)] = ef(4); l[ef(1)..ef(2)]; return <l, m, glob>; }
value order3() { glob = 0; l = [1,2,3]; l[ef(1)] += ef(2); l[ef(0)] ?= ef(3); r = {<1,2>}; r[ef(1)] = {ef(5)}; return <l, r, glob>; }
value order4() { glob = 0; return <[ef(1), ef(3) .. ef(9)], glob, [0..9][ef(1), ef(3) .. ef(5)], glob>; }
value order5() { glob = 0; x = kw(ef(1), b = ef(2), c = ef(3)); return <x, glob>; }
int kw(int a, int c = ef(8), int b = ef(9)) = a * 100 + b * 10 + c;
value order6() { glob = 0; try { [ef(1), [1][ef(4)], ef(2)]; } catch: ; return glob; }
value order7() { glob = 0; x = [9]; x[ef(5)] = ef(6); return glob; }
value multiKey(rel[int,int,int] r) { glob = 0; return <r[ef(1), ef(2)], glob>; }
// > tmpl(2);
// > indent("a\nb");
// > lateGlobal(1);
// > closureParam(3);
// > useAdder();
// > fnList();
// > fnMap("b");
// > fnMap("c");
// > fnOr(adder(1));
// > catchTyped(1);
// > catchTyped(2);
// > finallyWins(1);
// > finallyWins(2);
// > stateThrow(1);
// > stateThrow(2);
// > nestedTry(3);
// > memoErr(2);
// > tests();
// > bigSwitch("b");
// > bigSwitch("cc");
// > bigSwitch("d");
// > orCall(false, true);
// > longElse(2);
// > longElse(7);
// > multi(1);
// > order();
// > order2();
// > order3();
// > order4();
// > order5();
// > order6();
// > order7();
// > glob;
// > multiKey({<1,2,3>});
