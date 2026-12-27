module Capture
import IO;
import List;
list[int()] saved = [];
void keepIt(int() f) { saved += [f]; }
list[int] flush() { r = [f() | f <- saved]; saved = []; return r; }
list[int] runAll(list[int()] fs) = [f() | f <- fs];
tuple[int(), void(int)] cell(int v) = <int() { return v; }, void(int n) { v = n; }>;
int useCell() { <get, put> = cell(3); put(8); a = get(); put(a * 2); return get(); }
int twoSides() { int c = 0; void() up = void() { c += 1; }; up(); c = c * 10; up(); c += 5; up(); return c; }
value inferredCell() { c = 1; f = void() { c = "text"; }; r = [c]; f(); return <r, c>; }
value inferredCell2() { c = 1; f = value() { return c; }; c = 2.5; return <f(), c>; }
int typedKind(int n) { int t = n; f = void(int d) { t += d; }; for (i <- [0..5]) f(i); return t + 1; }
str strCell(str s) { f = void(str t) { s = s + t; }; f("a"); s += "b"; f("c"); return s + "."; }
bool boolCell() { bool b = false; f = void() { b = !b; }; f(); if (b) { f(); } return b || !b && b == false; }
list[int] listCell() { list[int] l = []; f = void(int n) { l += [n]; }; f(1); l += 2; f(3); l[0] = 9; return l; }
map[str,int] mapCell() { map[str,int] m = (); f = void(str k) { m[k] ? 0 += 1; }; f("a"); f("b"); f("a"); m["c"] = 4; return m; }
list[int] forTyped() { list[int()] fs = []; for (int x <- [1,2,3]) { fs += [int() { return x; }]; } return runAll(fs); }
list[int] forChange() { list[int()] fs = []; for (int x <- [1,2,3]) { fs += [int() { return x; }]; x += 10; } return runAll(fs); }
list[int] forBlock() { list[int()] fs = []; for (int x <- [1,2,3]) { int y = x * 2; fs += [int() { return x + y; }]; y += 100; } return runAll(fs); }
list[int] forTuple() { list[int()] fs = []; for (<int x, 3> <- [<1,3>,<2,4>]) { fs += [int() { return x; }]; } return runAll(fs); }
list[int] forTuple2() { list[int()] fs = []; for (<x, y> <- [<1,3>,<2,4>]) { fs += [int() { return x * y; }]; } return runAll(fs); }
list[int] forNested() { list[int()] fs = []; for (x <- [1,2]) { for (y <- [10,20]) { fs += [int() { return x + y; }]; } } return runAll(fs); }
list[int] forTwo() { list[int()] fs = []; for (x <- [1,2], y <- [10,20], int z := x + y) { fs += [int() { return x + y + z; }]; } return runAll(fs); }
list[int] forList() { list[int()] fs = []; for ([*int a, int b] <- [[1,2],[3,4,5]]) { fs += [int() { return size(a) * 10 + b; }]; a += [7]; } return runAll(fs); }
list[int] forBreak() { list[int()] fs = []; for (x <- [1,2,3,4]) { int y = x; if (x == 2) continue; if (x == 4) break; fs += [int() { return y; }]; } return runAll(fs); }
list[int] forLabels() { list[int()] fs = []; a: for (x <- [1,2,3]) { b: for (y <- [1,2,3]) { int z = x * y; fs += [int() { return z; }]; if (y == 2) continue a; if (x == 3) break a; } } return runAll(fs); }
int afterLoop() { int q = 1; for (x <- [1,2]) { int q = x * 10; f = int() { return q; }; f(); if (x == 2) break; } g = int() { return q; }; return g(); }
int afterContinue() { int q = 1; int s = 0; for (x <- [1,2,3]) { { int q = x; f = int() { return q; }; s += f(); if (x > 1) continue; } s += q * 100; } return s + q; }
int afterFail() { int q = 1; if (x <- [1,2,3]) { int q = x * 10; f = int() { return q; }; if (f() >= 30) return f(); fail; } g = int() { return q; }; return g(); }
int afterFail2() { int q = 5; if ([*_, int x, *_] := [1,2,3], x > 1) { int q = x; f = int() { return q; }; if (f() >= 9) return f(); fail; } else { g = int() { return q; }; q += 1; return g(); } return 0; }
list[int] whileBlock() { list[int()] fs = []; int i = 0; while (i < 3) { int j = i; fs += [int() { return i * 10 + j; }]; i += 1; } return runAll(fs); }
list[int] whilePattern() { list[int()] fs = []; l = [1,2,3]; while ([int h, *int t] := l) { fs += [int() { return h; }]; l = t; } return runAll(fs); }
list[int] doWhile() { list[int()] fs = []; int i = 0; do { int j = i; fs += [int() { return j; }]; i += 1; } while (i < 3); return runAll(fs); }
int solver() { int x = 0; f = void() { if (x < 5) x += 1; }; solve(x) { f(); } return x; }
list[int] comp() = runAll([int() { return x; } | int x <- [1,2,3], x > 1]);
list[int] comp2() = runAll([int() { return x + y; } | int x <- [1,2,3], y := x * 10]);
list[int] comp3() = runAll([int() { return x + y; } | int x <- [1,2,3], y <- [x, x + 5]]);
list[int] comp4() = runAll([int() { return x; } | [*_, x, *_] := [1,2,3]]);
list[int] comp5() = runAll([int() { return x; } | <x, 1> <- [<5,1>,<6,2>]]);
list[int] mapComp() { m = (x : int() { return x; } | x <- [1,2,3]); return [m[k]() | k <- [1,2,3]]; }
int setComp() = size([f | f <- {int() { return 1; } | x <- [1,2,3]}]);
int setLoop() { set[int()] fs = {}; for (x <- [1,2,3]) { fs += {int() { return 1; }}; } return size([f | f <- fs]); }
int setLoop2() { set[int()] fs = {}; for (x <- [1,2,3]) fs += {int() { return 1; }}; return size([f | f <- fs]); }
int() constant() = int() { return 1; };
bool sameClosure() = constant() == constant();
bool sameClosure2() { f = constant(); return f == f; }
list[int] reducer() = runAll(([] | it + [int() { return x; }] | x <- [1,2,3]));
list[int] reducer2() = runAll(([] | it + [int() { return x; }] | x <- [1,2,3], x > 1));
list[int] reducer3() = runAll(([] | it + [int() { return x + y; }] | x <- [1,2,3], y <- [10,20]));
list[int] reducer4() = runAll(([] | it + [int() { return x + y; }] | x <- [1,2,3], y := x));
int reducerIt() = (0 | f() + x | x <- [1,2,3], f := int() { return 5; });
int reducerIt2() { int run(int() f) = f(); return (0 | run(int() { return it + x; }) | x <- [1,2,3]); }
bool anyIn() { int hits = 0; f = bool(int n) { hits += 1; return n > 1; }; b = any(x <- [1,2,3], f(x)); return b && hits == 2; }
int anyLeak() { keepIt(int() { return 7; }); b = any(int x <- [1,2,3], bool() { return x == 2; }()); return b ? 1 : 0; }
bool allIn() { int hits = 0; return all(x <- [1,2,3], bool() { hits += 1; return x < 4; }()) && hits == 3; }
int matchClosure() = (int x := 4) ? int() { return x; }() : 0;
int matchClosure2() { b = (int x := 4) && int() { return x; }() == 4; return b ? 1 : 0; }
int matchFail() { if (<int x, 3> := <1, 2>) { return 1; } else { f = int() { return 6; }; return f(); } }
int matchEdit() { if (int x := 3) { f = int() { return x; }; keepIt(f); x = 10; fail; } return 0; }
int orClosure() { if ((int x := 3 && int() { return x; }() == 3) || false) return 1; return 0; }
int template() { f = str(int n) { return "<for (i <- [0..n]) {><i>,<}>"; }; return size("<f(3)><f(2)>"); }
int size(str s) { int n = 0; for (/./ := s) n += 1; return n; }
str template2() { int x = 1; f = int() { x += 1; return x; }; return "<f()> <x> <for (y <- [1,2]) {><int() { return y * x; }()> <}><x>"; }
str template3() { list[int()] fs = []; s = "<for (y <- [1,2]) { int z = y * 3; fs += [int() { return y + z; }];><z> <}>"; return s + "<runAll(fs)>"; }
list[int] appendLoop() { fs = for (x <- [1,2,3]) { int y = x; append int() { return y; }; } return runAll(fs); }
int(int)(int) curry(int a) = int(int)(int b) { return int(int c) { a += 1; return a * 100 + b * 10 + c; }; };
int curry3(int a) { f = curry(a)(2); f(1); return f(3); }
int(int) adder(int a) = int(int b) { return a + b; };
int adders() { f = adder(1); g = adder(10); return f(1) * 100 + g(1); }
int patternFormal([*int a, int b, *int c]) { keepIt(int() { return size(a) * 100 + b; }); if (b < 3) fail patternFormal; return b; }
int patternFormal2([*int a, int b, *int c], d) { keepIt(int() { return b * 10 + d; }); if (b < 3) fail patternFormal2; return b + d; }
int guarded(int n) = f() when f := int() { return n * 2; }, f() > 4;
default int guarded(int n) = -n;
int keepAnd(int() f, int r) { keepIt(f); return r; }
int guarded2(int n) = keepAnd(int() { return n + x; }, x) when x <- [1,2,3], x > 1;
int varargs(int xs...) { f = int() { return size(xs); }; xs += [1]; return f(); }
int keywordCell(int a = 1, int b = a + 1) { f = int() { a += 1; return a * 10 + b; }; f(); return f() + a; }
int keywordSet(int a = 1) { f = bool() { return a?; }; return f() ? 1 : 0; }
int keywordFunction(int n, int(int) g = int(int x) { return x + n; }) = g(5);
int keywordFunction2(int n = 2, int(int) g = int(int x) { n += 1; return x + n; }, int m = g(1)) = g(5) * 100 + n * 10 + m;
bool definedIn(int x) { f = bool() { return x?; }; return f(); }
bool definedLater() { f = bool() { return zz?; }; a = f(); int zz = 4; return !a && f(); }
bool definedUnset() { int u; f = bool() { return u?; }; a = f(); u = 1; return !a && f(); }
int unsetCell() { int u; f = void() { u = 4; }; f(); return u; }
value genericCapture(&T v) { f = &T() { return v; }; list[&T] l = [f()]; g = list[&T]() { return l + [v]; }; return g(); }
value genericInside(list[&T] l) { &T pick(&T a, &T b) = a; f = &T(&T a) { return pick(a, l[0]); }; return [f(x) | x <- l]; }
// > useCell();
// > twoSides();
// > inferredCell();
// > inferredCell2();
// > typedKind(3);
// > strCell("x");
// > boolCell();
// > listCell();
// > mapCell();
// > forTyped();
// > forChange();
// > forBlock();
// > forTuple();
// > forTuple2();
// > forNested();
// > forTwo();
// > forList();
// > forBreak();
// > forLabels();
// > afterLoop();
// > afterContinue();
// > afterFail();
// > afterFail2();
// > whileBlock();
// > whilePattern();
// > doWhile();
// > solver();
// > comp();
// > comp2();
// > comp3();
// > comp4();
// > comp5();
// > mapComp();
// > setComp();
// > setLoop();
// > setLoop2();
// > sameClosure();
// > sameClosure2();
// > reducer();
// > reducer2();
// > reducer3();
// > reducer4();
// > reducerIt();
// > reducerIt2();
// > anyIn();
// > anyLeak();
// > flush();
// > allIn();
// > matchClosure();
// > matchClosure2();
// > matchFail();
// > matchEdit();
// > flush();
// > orClosure();
// > template();
// > template2();
// > template3();
// > appendLoop();
// > curry3(1);
// > adders();
// > patternFormal([1,2,3]);
// > flush();
// > patternFormal2([1,2,3], 4);
// > flush();
// > guarded(1);
// > guarded(3);
// > guarded2(100);
// > flush();
// > varargs(1,2,3);
// > keywordCell();
// > keywordCell(a = 4);
// > keywordCell(b = 7);
// > keywordSet();
// > keywordSet(a = 1);
// > keywordFunction(3);
// > keywordFunction(3, g = int(int x) { return x; });
// > keywordFunction2();
// > keywordFunction2(n = 7);
// > definedIn(1);
// > definedLater();
// > definedUnset();
// > unsetCell();
// > genericCapture(3);
// > genericCapture("s");
// > genericInside([1,2]);
// > genericInside(["a"]);
