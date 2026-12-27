module Appends
import IO;
import List;
value a1(list[int] l) { r = for (x <- l) { void put(int y) { append y; } put(x); put(x + 1); } return r; }
value a2(list[int] l) { return for (x <- l) { f = void () { append x; }; f(); }; }
value a3(list[int] l) { f = 0; r = for (x <- l) { append x; f = void () { append 9; }; } f(); return r; }
value a4(list[int] l) { r = a: for (x <- l) { b: for (y <- l) { append a: <x, y>; append y; } } return r; }
value a5(list[int] l) { r = a: for (x <- l) { s = b: for (y <- l) { void put() { append a: y; append b: x; append 0; } put(); } println(s); } return r; }
value a6(int n) { append n; return n; }
value a7(list[int] l) { r = for (x <- l) { if (x == 2) break; append x; } return r; }
value a8(list[int] l) { r = for (x <- l) { if (x == 2) continue; append x; if (x == 3) append "s"; } return r; }
value a9(list[int] l) { r = for (x <- l) append nowhere: x; return r; }
value a10(list[int] l) { r = for (x <- l) { l2 = [ { append y; y; } | y <- l ]; println(l2); } return r; }
void out(int n) { append n; }
value a11(list[int] l) { r = for (x <- l) { out(x); } return r; }
value a12(list[int] l) { r = for (x <- l) { append { if (x == 2) fail; x; }; } return r; }
value a13(list[int] l) { r = for (x <- l) { append x; if (x == 2) return "early"; } return r; }
value a14(int n) { r = while (n > 0) { n -= 1; void f() { append n; } f(); if (n == 1) break; } return r; }
value a15(int n) { r = do { n -= 1; void f() { append n; } f(); } while (n > 0); return r; }
value a16(list[int] l) { r = for (x <- l) { try { append x; if (x == 2) throw "t"; append -x; } catch "t": append 0; } return r; }
value a17(list[int] l) { try { for (x <- l) { void f() { append x; } f(); throw x; } } catch int i: println(i); r = for (y <- l) append y; return r; }
// > a1([1,5]);
// > a3([1]);
// > a3([]);
// > a4([1,2]);
// > a5([1,2]);
// > a6(1);
// > a7([1,2,3]);
// > a8([1,2,3]);
// > a9([1]);
// > a10([1,2]);
// > a11([1]);
// > a12([1,2,3]);
// > a13([1,2]);
// > a14(4);
// > a15(3);
// > a16([1,2]);
// > a17([1,2]);
