module Pins
// A second evaluation in one scope compares the value with the variable.
list[int()] saved = [];
void keepIt(int() f) { saved += [f]; }
list[int] flush() { r = [f() | f <- saved]; saved = []; return r; }
list[bool] pin() = [ (y := x) | x <- [1,2,2]];
list[int] pin2() { r = []; if (x <- [1,2,3] && y <- [5,6]) { r += [x*10+y]; fail; } return r; }
int pin3() { if (x <- [1,2,3] && y <- [5,6] && x == 2) return y; return 0; }
list[bool] pinTyped() = [ (int y := x) | x <- [1,2,2]];
list[value] pinValue() = [ (y := x) ? y : 0 | x <- [1,2,1]];
int pinClosure() { if (x <- [1,2,3] && y <- [5,6]) { keepIt(int() { return x*10+y; }); if (x == 3) return 1; fail; } return 0; }
int pinRange() { if (x <- [1,2,3] && y <- [5..7]) { keepIt(int() { return x*10+y; }); if (x == 3) return 1; fail; } return 0; }
int pinRange2() { if (x <- [1,2,3] && y <- [5..7] && x == 3) return y; return 0; }
list[int] pinLoop() { r = []; for (x <- [1,2,3] && y <- [5,6]) r += [x*10+y]; return r; }
list[int] pinMatch() { r = []; for (x <- [1,2,1] && y := x) r += [x*10+y]; return r; }
bool pinAny() = any(x <- [1,2,3], y <- [5,6], x == 2 && y == 5);
int pinDo() { int n = 0; int hits = 0; do { n += 1; } while ((k := n) && n < 5); return n; }
int pinDo2() { int n = 0; do { n += 1; } while ((k := n) && f(int() { return k; }) && n < 5); return n; }
bool f(int() g) { keepIt(g); return true; }
str pinTemplate() = "<for (x <- [1,2,1]) {><(y := x) ? 1 : 0><}>";
int sw(value v) { switch (v) { case int x: int x = 2; } return 1; }
int sw1(value v) { switch (v) { case int x: x = 2; case str s: { int s = 1; return s; } } return 1; }
int ifTwice() { if (int x := 3) int x = 4; return 1; }
int visitTwice(value v) { visit (v) { case int x: int x = 2; } return 1; }
int defaultMatch(int k = (int z := 4) ? z : 0) = z;
bool leak(int n) = (p := n) && ((p := 3) || (p := n)) && p == n;
// > pin();
// > pin2();
// > pin3();
// > pinTyped();
// > pinValue();
// > pinClosure();
// > flush();
// > pinRange();
// > flush();
// > pinRange2();
// > pinLoop();
// > pinMatch();
// > pinAny();
// > pinDo();
// > pinDo2();
// > flush();
// > pinTemplate();
// > sw(3);
// > sw1(3);
// > sw1("a");
// > ifTwice();
// > visitTwice([1]);
// > defaultMatch();
// > leak(3);
// > leak(4);
