module Solutions
// The number of solutions of a condition, and the effects of each test.
import IO;
bool p(str s, bool r) { print(s); return r; }
int n = 0;
list[int] c1() = [1 | true || true];
list[int] c5() = [1 | (true || true) && (true || true)];
list[int] c6() = [1 | !(true || true)];
list[int] c8() = [1 | true, true || false || true];
int f3() { int i = 0; while (i < 5, true || true) { i += 1; print(i); if (i % 2 == 0) fail; } return i; }
int f4() { int i = 0; if (false ==> (true || true)) { i += 1; print(i); fail; } return i; }
bool all3() = all(x <- [1,2,3], p("<x>", x < 2));
bool all4() = all(x <- [], true);
bool all5() = all(x <- [1,2], x > 1 ==> x > 0);
bool all6() = all(x <- [1,2], x > 0 && x < 3);
bool all7() = all(x <- [1,2], (x > 0) <==> (x > 5 || x > 0));
bool all8() = all(x <- [1,2], !(x > 5 || x > 0));
int asserts() { assert (p("a", true) || p("b", true)) && p("c", false) : "no"; return 1; }
// > c1();
// > c5();
// > c6();
// > c8();
// > f3();
// > f4();
// > all3();
// > all4();
// > all5();
// > all6();
// > all7();
// > all8();
// > asserts();
