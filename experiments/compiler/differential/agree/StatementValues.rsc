module StatementValues
import IO;
import List;
data E = lit(int n) | add(E l, E r) | neg(E e);
value v1(bool b) { x = { if (b) 1; else 2; }; return x; }
value v2(int n) { x = { int y = n; y + 1; }; return x; }
value v3(int n) { x = { for (i <- [0..n]) append i * 2; }; return x; }
value v4(int n) { x = { while (n > 0) { n -= 1; append n; } }; return x; }
value v5(int n) { x = { do { n -= 1; append n; } while (n > 0); }; return x; }
value v6(E e) { x = { switch (e) { case lit(n): n; case add(l, _): { l; } default: "other"; } }; return x; }
value v7(int n) { x = { try { if (n == 0) throw "z"; n; } catch "z": "caught"; }; return x; }
value v8(int n) { int y = 0; x = { y = n; }; return <x, y>; }
value v9(int n) { x = { <a, b> = <n, n + 1>; }; return <x, a, b>; }
value v10(int n) { x = { if (n > 100) n; }; return x; }
value v11(list[int] l) { x = { l[0] = 9; }; return <x, l>; }
value v12(int n) { x = { assert n > 0 : "neg"; }; return x; }
value v13(int n) { x = { int f(int a) = a + n; f(1); }; return x; }
value v14(int n) { x = { int f(int a) = a + n; }; return x(3); }
value v15(int n) = n + { for (i <- [0..3]) { if (i == 1) return "early"; } 5; };
value v16(list[int] l) = [ { if (i == 2) 0; else i; } | i <- l ];
value v17(int n) { x = { solve (n) { if (n < 5) n += 1; } }; return <x, n>; }
value v18(int n) { for (i <- [0..5]) { y = i + { if (i == n) continue; 1; }; println(y); } return n; }
value v19(int n) { x = { int y; }; return x; }
value v20(int n) { x = { int y = 3; }; return x; }
value v22(int n) { x = { try throw "a"; catch value e: ; finally println("f"); }; return x; }
value v23(int n) { x = {}; return x; }
value v24(int n) { list[int] l = {for (i <- [0..n]) { append i; }}; return l; }
// > v1(true);
// > v1(false);
// > v2(1);
// > v3(3);
// > v3(0);
// > v4(3);
// > v5(3);
// > v6(lit(1));
// > v7(0);
// > v7(1);
// > v8(4);
// > v9(4);
// > v10(1);
// > v10(101);
// > v11([1,2]);
// > v12(1);
// > v12(0);
// > v13(1);
// > v14(1);
// > v15(1);
// > v16([1,2,3]);
// > v17(1);
// > v18(2);
// > v19(1);
// > v20(1);
// > v22(1);
// > v23(1);
// > v24(2);
