module CaptureMore
// Errors, type parameters, keyword parameters, and accumulators with closures.
data E = lit(int n) | add(E l, E r) | bad(str why);
list[int()] saved = [];
void keepIt(int() f) { saved += [f]; }
list[int] flush() { r = [f() | f <- saved]; saved = []; return r; }
int divide(int n) { int d = n; int() f = int() { return 10 / d; }; d -= 1; return f(); }
int undeclared() { f = int() { return later; }; return f(); }
int laterUse() { f = int() { return later; }; int later = 4; return f(); }
int unsetUse() { int x; f = int() { return x; }; return f(); }
int unsetSet() { int x; void setIt() { x = 5; } setIt(); return x; }
int wrongType() { int x = 1; void setIt(value v) { x = v; } setIt("a"); return x; }
int wrongArgument() { int g(int a) { return a; } return g("s"); }
int wrongResult() { value v = "s"; int g() { return v; } return g(); }
int throwing() { int n = 0; void boom() { n += 1; throw "x<n>"; } try { boom(); } catch str s: { n += size(s); } boom(); return n; }
int size(str s) = 2;
int recovered() { int n = 0; void boom() { n += 1; throw "x<n>"; } try { int k = 5; keepIt(int() { return k + n; }); boom(); } catch str s: { n += 10; } finally { n *= 2; } return n; }
int afterError() { int n = 1; int g() { return n; } int m = 0; try { int n2 = 7; keepIt(int() { return n2; }); for (i <- [1,2]) { keepIt(int() { return i; }); throw "z"; } } catch: m = 1; n = 9; return g() * 10 + m; }
int definedInTry() { int n = 1; int g() { return n; } r = [1][5] ? g(); n = 3; return r * 10 + g(); }
&T twice(&T x, &T(&T) f) { &T g(&T y) { return f(f(y)); } return g(x); }
list[&T] gather(list[&T] xs) { list[&T] r = []; void take(&T x) { r = [x] + r; } for (x <- xs) take(x); return r; }
map[&K, list[&V]] group(list[tuple[&K, &V]] xs) { map[&K, list[&V]] r = (); void addTo(&K k, &V v) { r[k] = (r[k] ? []) + [v]; } for (<k, v> <- xs) addTo(k, v); return r; }
int kwd(int a, int step = a + 1) { int g(int b, int c = step * 2) { step += 1; return b + c + step; } return g(1) * 100 + g(1, c = 5) + step; }
bool given(int a, int k = 3) { bool g() { return k?; } return g(); }
int keywordClosure(int a, int() k = int() { return a; }) { a += 5; return k(); }
int memoCalls = 0;
int memoCount() = memoCalls;
int withMemo(int a) { @memo int g(int b) { memoCalls += 1; return a + b; } return g(1) + g(1) + g(2); }
int parity(int n) { bool even(int k) { if (k == 0) return true; return odd(k - 1); } bool odd(int k) { if (k == 0) return false; return even(k - 1); } return even(n) ? 1 : 0; }
str overload(value v) { str g(int n) { return "int<n>"; } str g(str s) { return "str<s>"; } default str g(value x) { return "other"; } return g(v); }
int overloadLit(E e) { int g(lit(n)) { return n; } int g(add(l, r)) { return g(l) + g(r); } return g(e); }
list[int] appendLoop() { int k = 0; int next() { k += 1; return k; } return for (_ <- [1,2,3]) { append next(); append k * 10; }; }
list[int] appendInside() { return for (i <- [1,2]) { f = list[int]() { return for (j <- [1,2]) append i * j; }; append sum(f()); }; }
int sum(list[int] l) = (0 | it + x | x <- l);
list[list[int]] closureLoops() { f = list[int](int n) { r = for (i <- [0 .. n]) { if (i == 2) break; append i * n; } return r; }; return [f(1), f(3)]; }
int whileCapture() { int i = 0; while (i < 3) { int j = i; keepIt(int() { j += 1; return i * 10 + j; }); i += 1; } return i; }
bool same() { f = int() { return 1; }; g = f; return f == g; }
list[bool] sameLoop() { fs = [int() { return 1; } | _ <- [1,2]]; return [fs[0] == fs[1], fs[0] == fs[0]]; }
int setSize() { s = {}; for (i <- [1,2,3]) { s += {int() { return i; }}; } return (0 | it + 1 | _ <- s); }
int(int) compose(int(int) f, int(int) g) = int(int x) { return f(g(x)); };
int deepChain(int n) { int f(int k) { if (k == 0) return n; return f(k - 1) + 1; } return f(n); }
int tupleTargets() { int a = 1; int b = 2; void swap() { <a, b> = <b, a>; } swap(); return a * 10 + b; }
int fieldTargets() { tuple[int p, int q] t = <1, 2>; map[str, list[int]] m = ("a": [1]); void change() { t.p = 7; m["a"] += [2]; m["b"] = [3]; } change(); return t.p * 10 + sum(m["a"]) + sum(m["b"]); }
int elementUpdate() { list[int] l = [0, 0, 0]; int total() { return sum(l); } for (i <- [0,1,2]) l[i] = i + 1; return total(); }
str templ(int n) { str line(int k) { return "<n>:<k>;"; } return "<for (i <- [0 .. n]) {><line(i)><}>"; }
E rewriting(E e) { int seen = 0; E step(E x) { seen += 1; return x; } r = bottom-up visit (e) { case lit(n) => step(lit(n + seen)) }; return add(r, lit(seen)); }
int solving() { int x = 10; void down() { if (x > 3) x -= 2; } solve (x) { down(); } return x; }
// > divide(3);
// > divide(1);
// > undeclared();
// > laterUse();
// > unsetUse();
// > unsetSet();
// > wrongType();
// > wrongArgument();
// > wrongResult();
// > throwing();
// > recovered();
// > flush();
// > afterError();
// > flush();
// > definedInTry();
// > twice(3, int(int a) { return a * 2; });
// > twice("a", str(str a) { return a + "b"; });
// > gather([1,2,3]);
// > gather(["a","b"]);
// > group([<1,"a">,<2,"b">,<1,"c">]);
// > kwd(1);
// > kwd(1, step = 7);
// > given(1);
// > given(1, k = 3);
// > keywordClosure(1);
// > keywordClosure(1, k = int() { return 70; });
// > withMemo(1);
// > withMemo(2);
// > memoCount();
// > parity(10);
// > parity(7);
// > overload(1);
// > overload("q");
// > overload(true);
// > overloadLit(add(lit(1), add(lit(2), lit(3))));
// > overloadLit(bad("b"));
// > appendLoop();
// > appendInside();
// > closureLoops();
// > whileCapture();
// > flush();
// > same();
// > sameLoop();
// > setSize();
// > compose(int(int a) { return a + 1; }, int(int a) { return a * 2; })(5);
// > deepChain(200);
// > tupleTargets();
// > fieldTargets();
// > elementUpdate();
// > templ(3);
// > rewriting(add(lit(1), add(lit(2), lit(3))));
// > solving();
