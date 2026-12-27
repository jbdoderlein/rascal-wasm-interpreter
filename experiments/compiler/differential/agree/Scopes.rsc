module Scopes
import IO;
import List;
int elseShadow() { int x = 5; if (false) ; else { int x = 1; println(x); } return x; }
int thenAssign() { if (true) x = 1; return x; }
int blockAssign() { { x = 1; } return x; }
int forDeclare0() { for (i <- [1]) int x = i; return 1; }
int whileDeclare() { int i = 0; while (i < 2) { int x = 1; i += x; } return i; }
int whileDeclare2() { int i = 0; while (i < 2) { int x = 1; i += x; } return i; }
int caseDeclare() { switch ([1,2]) { case [*a, *b]: { int x = size(a); if (x < 1) fail; return x; } } return -1; }
int caseTwo() { switch ([1,2]) { case [*a, *b]: { x = size(a); print(x); if (x < 1) fail; return x; } } return -1; }
int caseKeep() { switch ([1,2]) { case [*a, *b]: { x ?= size(a); print(x); if (size(a) < 1) fail; return x; } } return -1; }
int caseGuard() { switch (3) { case int n: int y = n; case 4: return 2; default: return 5; } return 1; }
int paramShadow(int x) { int x = 3; return x; }
int paramShadow2(int x) { x = 3; { int x = 4; x += 1; } return x; }
int redeclare() { int x = 1; int x = 2; return x; }
int redeclare2() { x = 1; int x = 2; return x; }
int redeclare3() { int x = 1, x = 2; return x; }
int redeclare4(bool b) { if (b) { int y = 1; } int y = 2; return y; }
int patLeak() { x := 3; return x; }
int patLeak2() { if (x := 3) ; return x; }
int patLeak3() { bool b = (int x := 3); return x; }
int patLeak4() { bool b = (int x := 3); int x = 4; return x; }
int patLeak5() { bool b = any(int x <- [1,2,3], x > 1); return x; }
int patNeg() { if (<x, 3> !:= <1, 2>) return x; return 0; }
int patOr() { if (int x := 3 || int x := 4) return x; return 0; }
int patAnd() { if (int x := 3 && int x := 4) return x; return 0; }
int patAnd2() { if (int x := 3, int x := 4) return x; return 0; }
int patAnd3() { if (int x := 3 && x := 3) return x; return 0; }
int patAnd4() { if (int x := 3 && x := 4) return x; return 0; }
int patTyped(int x) { if (int x := 9) return x; return 0; }
int patTyped2(int x) { if (int x := 9) x = 5; return x; }
int patPin(int x) { if (x := 9) return x; return 0; }
int patAssign() { if (int x := 3) { x = 4; return x; } return 0; }
value patAssignType() { if (int x := 3) { x = "s"; return x; } return 0; }
value patAssignType2() { for (int x <- [3]) { x = 2.5; return x; } return 0; }
value formalAssign(int x, 3) { x = 2.5; return x; }
value formalAssign2(int x) { x = 2.5; return x; }
int twice(int x, int x) = x;
int twice2(int x, x) = x;
default int twice2(int x, int y) = 0;
int orKeep() { bool b = (1 := 1) || false; int c = 2; return b ? c : 0; }
int orKeep2() { int c = 1; bool b = true || false; int c = 2; return c; }
int orKeep3() { bool b = true || false; b = b && false; if (b) return 1; return 2; }
int wild() { _ = 3; return 1; }
int wild2() { <_, a> = <1, 2>; return a; }
int wild3() { <a, a> = <1, 2>; return a; }
int wild4() { _ = 3; return _; }
int funName() { size = 3; return size; }
int funName2() { int size = 3; return size + 1; }
int thenElse(bool b) { int r = 0; if (b) r = 1; else r = 2; return r; }
int loopVar() { int s = 0; for (i <- [1..4]) { i += 1; s += i; } return s; }
int loopVar2() { int i = 7; for (int i <- [1..4]) { ; } return i; }
int loopVar3() { int i = 7; for (i <- [1..4]) { print("x"); } return i; }
int loopVar4() { int i = 2; for (i <- [1..4]) { print("x"); } return i; }
int outside() { for (i <- [1..4]) { ; } return i; }
int inner() { for (i <- [1..4]) { j = i; } return j; }
int solveIt() { int x = 0; solve(x) { if (x < 5) x += 1; } return x; }
int condScope(bool b) = b ? ((int x := 3) ? x : 0) : 1;
int nestedLoop() { r = 0; for (i <- [1..3]) { r += i; for (i2 <- [1..3]) { r += i2; } } return r; }
int typeChange() { x = 1; x = "a"; return 0; }
value typeChange2() { x = 1; x = "a"; return x; }
value typeChange3() { x = 1; x = "a"; x = 3; return x + 1; }
value typeChange4() { x = 1; x += 1.5; return x; }
value typeChange5() { x = 1; if (true) { x = 2.5; } return x * 2; }
value typeChange6() { x = [1]; x += ["a"]; return x; }
value typeChange7() { x = []; x += 1; x += 2.5; return x; }
int typeErr() { int x = 1; x = "a"; return x; }
int typeErr2() { int x = 1; x += 0.5; return x; }
int typeErr3() { str x = 1; return 1; }
int typeErr4() { num x = 1; x = "s"; return 1; }
// > elseShadow();
// > thenAssign();
// > blockAssign();
// > forDeclare0();
// > whileDeclare();
// > whileDeclare2();
// > caseDeclare();
// > caseTwo();
// > caseKeep();
// > caseGuard();
// > paramShadow(1);
// > paramShadow2(1);
// > redeclare();
// > redeclare2();
// > redeclare3();
// > redeclare4(true);
// > patLeak();
// > patLeak2();
// > patLeak3();
// > patLeak4();
// > patLeak5();
// > patNeg();
// > patOr();
// > patAnd();
// > patAnd2();
// > patAnd3();
// > patAnd4();
// > patTyped(1);
// > patTyped2(1);
// > patPin(1);
// > patPin(9);
// > patAssign();
// > patAssignType();
// > patAssignType2();
// > formalAssign(1, 3);
// > formalAssign2(1);
// > twice(1, 2);
// > twice2(1, 2);
// > twice2(2, 2);
// > orKeep();
// > orKeep2();
// > orKeep3();
// > wild();
// > wild2();
// > wild3();
// > wild4();
// > funName();
// > funName2();
// > thenElse(true);
// > thenElse(false);
// > loopVar();
// > loopVar2();
// > loopVar3();
// > loopVar4();
// > outside();
// > inner();
// > solveIt();
// > condScope(true);
// > nestedLoop();
// > typeChange();
// > typeChange2();
// > typeChange3();
// > typeChange4();
// > typeChange5();
// > typeChange6();
// > typeChange7();
// > typeErr();
// > typeErr2();
// > typeErr3();
// > typeErr4();
