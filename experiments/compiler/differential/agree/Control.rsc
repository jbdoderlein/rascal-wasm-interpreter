module Control
import IO;
int doBreak() { int r = 0; do { r += 1; if (r == 3) break; if (r == 2) continue; r += 1; } while (r < 9); return r; }
int doLabelBreak() { int r = 0; l: do { r += 1; if (r == 3) break l; } while (r < 9); return r; }
int doLabelBare() { int r = 0; l: do { r += 1; if (r == 3) break; } while (r < 9); return r; }
int doFail() { int r = 0; do { r += 1; if (r == 3) fail; } while (r < 9); return r; }
int whileBreakOuter() { int r = 0; w: while (r < 50) { r += 1; while (true) { r += 1; if (r > 6) break w; if (r > 3) continue w; } } return r; }
int whileLabelBare() { int r = 0; w: while (r < 50) { r += 1; break; } return r; }
int whileCondAppend() { int r = 0; l = while (r < 4) { r += 1; if (r == 2) continue; append r; }; print(l); return r; }
list[int] forAppend() { return for (i <- [1..6]) { if (i % 2 == 0) continue; if (i == 5) break; append i; }; }
list[value] nestedAppend() { return for (i <- [1..3]) { append for (j <- [1..3]) { append i * j; }; }; }
list[value] labelAppend() { return a: for (i <- [1..3]) { for (j <- [1..3]) { append a: i * j; } }; }
list[value] labelAppend2() { l = []; a: for (i <- [1..3]) { l += for (j <- [1..3]) { append j; if (j == 1) continue a; }; } return l; }
int whileMatch() { list[int] l = [1,2,3,4]; int c = 0; while ([*a, int x, *b] := l) { c += x; l = a + b; } return c; }
int whileFail() { list[int] l = [1,2,3,4]; int c = 0; while ([*a, int x, *b] := l) { if (x % 2 == 1) fail; c += x; l = a + b; } return c * 10 + size2(l); }
int whileFailContinue() { list[int] l = [1,2,3,4]; int c = 0; while ([*a, int x, *b] := l) { if (x % 2 == 1) fail; c += x; l = a + b; continue; } return c * 10 + size2(l); }
int whileGen() { int c = 0; while (x <- [1,2,3], c < 7) { c += x; if (x < 3) fail; } return c; }
int size2(list[int] l) = (0 | it + 1 | _ <- l);
int ifLabelFail() { int r = 0; a: if (x <- [1,2,3]) { b: if (y <- [1,2]) { r += x * y; print("<x>,<y>;"); if (r < 5) fail a; if (r < 9) fail b; } else { r += 100; } } else { r += 1000; } return r; }
int ifElseFail() { if (x <- [1,2,3]) { if (x > 1) return x; else fail; } return 0; }
int ifElseFail2() { if (x <- [1,2,3]) { if (x > 5) return x; else fail; } else return 99; return 0; }
int elseFail(int n) { if (n > 5) return n; else fail; return 0; }
default int elseFail(int n) = -n;
int elseFail2(int n) { if (x <- [n, n + 1], x > 3) return x; fail elseFail2; }
default int elseFail2(int n) = -n;
int switchFail(int n) { switch (n) { case int x: { if (x < 3) fail; return 1; } case 2: return 2; case int x: { print(x); fail; } default: return 4; } return 5; }
int switchBreak() { int r = 0; for (i <- [1..6]) { switch (i) { case 2: continue; case 4: break; default: r += i; } r += 10; } return r; }
int switchIfFail(int n) { switch ([n,1,2]) { case [*_, int x, *_]: { if (x > 1) return x; fail; } } return 0; }
int switchGuard(int n) { switch (n) { case int x: if (x > 3) return x; case 2: return 22; } return 0; }
int switchVar(value v) { switch (v) { case int x: return x; case str s: return size3(s); case [int a, int b]: return a + b; case <int a, _>: return a; default: return -1; } }
int size3(str s) = 3;
int switchNode(value v) { switch (v) { case "f"(int x): return x; case "g"(1, str _): return 10; case "f"(_, _): return 2; case node n: return 7; } return 0; }
int switchFallthroughEffect(int n) { int r = 0; switch (n) { case int x: { r += 1; x += 5; if (x < 8) fail; r += x; } case 1: r += 100; } return r; }
int forFail() { int r = 0; for ([*_, int x, *_] <- [[1,2],[3,4]]) { r += x; if (r < 4) fail; r += 100; } return r; }
int forElse() { for (i <- [1,2,3]) if (i > 1) return i; return 0; }
void voidReturn(int n) { if (n > 1) return; print("n"); }
void voidEnd() { print("v"); }
int noReturn(int n) { if (n > 1) return n; }
int noReturn2() { }
value useVoid() { x = voidEnd(); return x; }
value useVoid2() { return voidEnd(); }
value useVoid3() { return [voidEnd()]; }
value useVoid4() { value x = voidEnd(); return x; }
value useVoid5() { return size2(voidEnd()); }
value useVoid6() { return <1, voidEnd()>; }
value useVoid7() { return "a<voidEnd()>b"; }
value useVoid8() { int y = 1; y = voidEnd(); return y; }
value useVoid9() { return (0 | voidEnd() | _ <- [1]); }
value useVoid10() { throw voidEnd(); }
value useVoid11() { return for (_ <- [1]) append voidEnd(); }
value useVoid12() { return voidEnd() == 1; }
value useVoid13() { return voidEnd() ? 1 : 2; }
value useVoid14() { return (voidEnd() : 1); }
value useVoid15() { return [*voidEnd()]; }
value useVoid16() { list[int] l = [1]; l += voidEnd(); return l; }
void voidBad() { return 1; }
int badResult() { return "a"; }
int badResult2(value v) = v;
int badResult3() = "a";
num widen() = 1;
value widen2() = 1;
bool notBool() { if (1) return true; return false; }
bool notBool2(value v) { if (v) return true; return false; }
bool notBool3(value v) = v && true;
bool notBool4(value v) = !v;
bool notBool5(value v) = true ==> v;
bool notBool6() { while (1) ; return true; }
int breakOut() { break; return 1; }
int ternary(int n) = n > 3 ? (n > 5 ? 1 : 2) : (n > 1 ? 3 : 4);
int tryIn(int n) { int r = 0; try { r = 1; if (n > 0) throw "x"; r = 2; } catch str s: { r += 10; } finally { r += 100; } return r; }
int tryRet(int n) { for (i <- [1..5]) { try { if (i == n) return i; } catch: ; } return 0; }
int tryLoop() { int c = 0; for (i <- [0..5]) { try { c += 10 / i; } catch ArithmeticException(str m): { print(m); c += 1; } } return c; }
int assertIt(int n) { assert n > 0 : "neg <n>"; return n; }
int assertIt2(int n) { assert n > 0; return n; }
int throwIt(int n) { if (n > 0) throw "x<n>"; return n; }
int throwIt2(int n) { if (n > 0) throw <n, "a">; return n; }
// > doBreak();
// > doLabelBreak();
// > doLabelBare();
// > doFail();
// > whileBreakOuter();
// > whileLabelBare();
// > whileCondAppend();
// > forAppend();
// > nestedAppend();
// > labelAppend();
// > labelAppend2();
// > whileMatch();
// > whileFail();
// > whileFailContinue();
// > whileGen();
// > ifLabelFail();
// > ifElseFail();
// > ifElseFail2();
// > elseFail(1);
// > elseFail(7);
// > elseFail2(1);
// > elseFail2(3);
// > switchFail(1);
// > switchFail(2);
// > switchFail(3);
// > switchBreak();
// > switchIfFail(1);
// > switchIfFail(3);
// > switchGuard(2);
// > switchGuard(5);
// > switchVar(1);
// > switchVar("a");
// > switchVar([1,2]);
// > switchVar(<4,5>);
// > switchVar(1.5);
// > switchNode("f"(3));
// > switchNode("f"(3,4));
// > switchNode("g"(1,"s"));
// > switchNode("g"(2,"s"));
// > switchFallthroughEffect(1);
// > switchFallthroughEffect(4);
// > forFail();
// > forElse();
// > voidReturn(1);
// > voidReturn(2);
// > noReturn(1);
// > noReturn(2);
// > noReturn2();
// > useVoid();
// > useVoid2();
// > useVoid3();
// > useVoid4();
// > useVoid5();
// > useVoid6();
// > useVoid7();
// > useVoid8();
// > useVoid9();
// > useVoid10();
// > useVoid11();
// > useVoid12();
// > useVoid13();
// > useVoid14();
// > useVoid15();
// > useVoid16();
// > voidBad();
// > badResult();
// > badResult2(1);
// > badResult2("a");
// > badResult3();
// > widen();
// > widen2();
// > notBool();
// > notBool2(true);
// > notBool2(1);
// > notBool3(true);
// > notBool4(true);
// > notBool5(true);
// > notBool6();
// > breakOut();
// > ternary(6);
// > ternary(1);
// > tryIn(0);
// > tryIn(1);
// > tryRet(3);
// > tryLoop();
// > assertIt(0);
// > assertIt(1);
// > assertIt2(0);
// > throwIt(1);
// > throwIt2(1);
