module LeaksDiffer
// Variables that an interpreted part creates in the scope of the function.
import IO;
int doAssign() { do { a1 = 1; } while (false); return a1; }
int tryAssign() { try a2 = 1; catch: ; return a2; }
int tryAssign2(int n) { try a3 = n; catch: ; return a3; }
int assertBind() { assert a4 := 3; return a4; }
int assertBind2(int n) { assert a5 := n; return a5; }
int assertBind3(int n) { assert int a6 := n; int a6 = 3; return a6; }
int chainAssign() { a7 = a8 = 3; return a7; }
int tryOnly() { try a9 = 1; catch: ; return 0; }
int doOnly() { do { b1 = 1; } while (false); return 0; }
int forOnly() { for (_ <- [1,2]) b2 = 1; return 0; }
int assertOnly() { assert b3 := 3; return 0; }
int elseOnly() { if (false) ; else try b4 = 1; catch: ; return 0; }
int condOnly() { bool r = all(b5 <- [1,2], b5 > 0, true); return r ? 1 : 0; }
int doDecl() { do int b6 = 1; while (false); return 0; }
int tryDecl() { try int b7 = 1; catch: ; return 0; }
int tryDecl2() { try int b8 = 1; catch: ; int b8 = 2; return b8; }
int labelDo() { q: do { b9 = 1; } while (false); return 0; }
int throwBind() { throw c1 := 3; }
value locBind(str s) { return |file:///<s>|; }
int solveBind() { int x = 0; solve (x) c2 = 1; return 0; }
int ifBlock() { if (true) { try c3 = 2; catch: ; } return 0; }
int reads() { return c4(); }
int c4() { d1 = 5; d1 += 1; return d1; }
int visitBind() { visit ([1]) { case int d2: d3 = d2; } return 0; }
int finallyBind() { try d4 = 1; catch: ; finally d5 = 2; return 0; }
// > doAssign();
// > a1;
// > tryAssign();
// > a2;
// > tryAssign2(3);
// > a3;
// > assertBind();
// > a4;
// > assertBind2(4);
// > a5;
// > assertBind3(4);
// > a6;
// > chainAssign();
// > a8;
// > tryOnly();
// > a9;
// > tryOnly();
// > doOnly();
// > b1;
// > forOnly();
// > b2;
// > assertOnly();
// > b3;
// > assertOnly();
// > elseOnly();
// > b4;
// > condOnly();
// > b5;
// > doDecl();
// > b6;
// > doDecl();
// > tryDecl();
// > b7;
// > tryDecl();
// > tryDecl2();
// > b8;
// > labelDo();
// > b9;
// > throwBind();
// > c1;
// > locBind("a");
// > solveBind();
// > c2;
// > ifBlock();
// > c3;
// > reads();
// > d1;
// > visitBind();
// > d3;
// > finallyBind();
// > d5;
// > LeaksDiffer::a9;
