module SolutionsDiffer
// The number of solutions of a condition, and the effects of each test.
import IO;
bool p(str s, bool r) { print(s); return r; }
int n = 0;
bool third() { n += 1; print(n); return n >= 2; }
int ifOr() { if ((p("a", true) || p("b", true)) && p("c", false)) return 1; return 2; }
int ifOr2() { if (p("a", true) || p("b", true), p("c", false)) return 1; return 2; }
int ifOr3() { n = 0; if ((p("a", true) || p("b", true)) && third()) return 1; return 2; }
bool valOr() { return (p("a", true) || p("b", true)) && p("c", false); }
int guardOr() = 1 when p("a", true) || p("b", true), p("c", false);
default int guardOr() = 2;
int imp() { if ((p("a", true) ==> (p("b", true) || p("c", true))) && p("d", false)) return 1; return 2; }
int eqv() { if (((p("a", true) || p("b", true)) <==> p("c", true)) && p("d", false)) return 1; return 2; }
list[int] c2() = [1 | true || true || true];
list[int] c3() = [1 | true ==> (true || true)];
list[int] c4() = [1 | (true && (true || true)) || false];
list[int] c7() = [1 | (true || true) <==> true];
int f1() { int i = 0; if (true || true || true) { i += 1; print(i); fail; } return i; }
int f2() { int i = 0; if ((true || true) <==> (true || true)) { i += 1; print(i); fail; } return i; }
int anyOr() = any(x <- [1,2], p("a", true) || p("b", true), p("c", x > 1)) ? 1 : 0;
bool all1() = all(x <- [1,2], x > 0 || x > 5);
bool all2() = all(x <- [1,2], x > 5 || x > 0);
int cond() = ((p("a", true) || p("b", true)) && p("c", false)) ? 1 : 2;
int dw() { int i = 0; do { i += 1; } while ((p("a", true) || p("b", true)) && p("c", false)); return i; }
// > ifOr();
// > ifOr2();
// > ifOr3();
// > valOr();
// > guardOr();
// > imp();
// > eqv();
// > c2();
// > c3();
// > c4();
// > c7();
// > f1();
// > f2();
// > anyOr();
// > all1();
// > all2();
// > cond();
// > dw();
