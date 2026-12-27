module Jumps
import IO;
import List;
value j1(int n) { while (true) { n += 1; if (n > 5 && n < 8) fail; if (n > 9) return n; } return 0; }
value j2(int n) { do { n += 1; if (n == 3) fail; } while (n < 5); return n; }
value j3(int n) { for (i <- [0..5]) { if (i == n) fail; println(i); } return n; }
value j4(int n) { a: for (i <- [0..3]) { b: for (j <- [0..3]) { if (j == 1) continue a; if (i == 2) break a; println(<i,j>); } } return n; }
value j5(int n) { a: while (n < 5) { n += 1; for (j <- [0..3]) { if (j == 1) continue a; if (n == 4) break a; println(<n,j>); } } return n; }
value j6(int n) { a: do { n += 1; for (j <- [0..3]) { if (j == 1) continue a; if (n == 4) break a; println(<n,j>); } } while (n < 6); return n; }
value j7(int n) { a: if (n > 0) { for (i <- [1,2]) { if (i == n) fail a; println(i); } return "in"; } else return "else"; return "after"; }
value j8(list[int] l) { a: if ([*_, int x, *_] := l) { for (i <- [1,2]) { if (x + i < 5) fail a; } return x; } return "none"; }
value j9(int n) { a: for (i <- [0..3]) { for (j <- [0..3]) { if (j == n) fail a; println(<i,j>); } } return n; }
value j10(int n) { a: while (n < 3) { n += 1; for (j <- [0..3]) { if (j == 1) fail a; println(<n,j>); } } return n; }
value j11(int n) { a: do { n += 1; for (j <- [0..3]) { if (j == 1) fail a; println(<n,j>); } } while (n < 3); return n; }
value j12(int n) { x = 0; for (i <- [0..3]) { x += 1; if (i == n) break nowhere; } return x; }
value j13(int n) { x = 0; for (i <- [0..3]) { x += 1; if (i == n) continue nowhere; } return x; }
value j14(int n) { if (n == 1) break; return n; }
value j15(int n) { if (n == 1) continue; return n; }
value j16(int n) { if (n == 1) fail j16; return n; }
default value j16(int n) = "default";
value j17(int n) { switch (n) { case int k: { if (k == 1) fail; return "first"; } case 1: return "second"; } return "none"; }
value j18(int n) { switch (n) { case int k: { for (i <- [1,2]) { if (k == i) fail; } return "first"; } case 1: return "second"; } return "none"; }
value j19(list[int] l) = "a<for (x <- l) { if (x == 2) continue;>[<x>]<}>b";
value j20(list[int] l) { for (x <- l) { s = "a<for (y <- l) {><if (y == x) {>!<}><y><}>"; println(s); } return "<for (x <- l) {><{if (x == 2) return "early"; x;}><}>"; }
value j21(list[int] l) { r = for (x <- l) { s = "<{append x; x;}>"; println(s); } return r; }
value j22(list[int] l) { for (x <- l) { s = "<{ if (x == 2) break; x;}>"; println(s); } return 0; }
value j23(list[int] l) { s = "<for (x <- l) {><{ if (x == 2) break; x;}><}>"; return s; }
value j24(list[int] l) { s = "<for (x <- l) {><{ if (x == 2) continue; x;}>,<}>"; return s; }
value j25(list[int] l) { s = "<if (x <- l) {><{ if (x == 1) fail; x;}>,<}>"; return s; }
value j26(int n) { s = "<while (n > 0) {><{ n -= 1; if (n == 1) continue; n;}>,<}>"; return s; }
value j27(int n) { s = "<do {><{ n -= 1; if (n == 1) break; n;}>,<} while (n > 0)>"; return s; }
value j28(int n) { insert n; }
void ins(int n) { insert n; }
value j29(int n) = visit ([1,2]) { case 1: ins(n); };
void failing(int n) { if (n == 2) fail; println(n); }
value j30(list[int] l) { for (x <- l) failing(x); return "done"; }
value j31(value v) { switch (v) { case 2: failing(2); case 3: failing(3); } return "end"; }
value j32(int n) { try { for (i <- [0..3]) { try { if (i == n) continue; println(i); } catch "q": ; finally println("f"); } } catch value e: println(e); return n; }
value j33(list[int] l) { all(x <- l, { if (x == 2) return "ret"; true; }); return "no"; }
// > j1(1);
// > j2(1);
// > j3(2);
// > j3(7);
// > j4(1);
// > j5(1);
// > j6(1);
// > j7(1);
// > j7(3);
// > j8([1,2,3,4,5]);
// > j9(1);
// > j10(1);
// > j11(1);
// > j12(1);
// > j12(5);
// > j13(1);
// > j14(1);
// > j14(2);
// > j15(1);
// > j16(1);
// > j16(2);
// > j17(1);
// > j17(2);
// > j18(1);
// > j20([1,3]);
// > j20([1,2]);
// > j22([1,2,3]);
// > j23([1,2,3]);
// > j24([1,2,3]);
// > j25([1,2,3]);
// > j26(4);
// > j27(4);
// > j28(4);
// > j29(4);
// > j30([1,2,3]);
// > j31(2);
// > j31(3);
// > j33([1,2]);
// > j33([1]);
