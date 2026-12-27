module Visits

data T = leaf(int v) | branch(T l, T r) | many(list[T] ts) | named(str name, int k = 1);
public T t0 = branch(leaf(1), branch(leaf(2), many([leaf(3), named("abc"), leaf(4)])));

int early(T t) { visit (t) { case leaf(int v): if (v > 2) return v; } return 0; }
int early2(T t) { x = visit (t) { case leaf(int v): { if (v == 3) return v * 10; else insert leaf(v + 1); } }; return x == t ? 1 : 2; }
list[int] looping(T t) { r = []; for (i <- [1 .. 10]) { r += i; visit (t) { case leaf(i): { if (i == 3) break; } case leaf(int v): { if (v > i) continue; r += v; } } r += 100; } return r; }
list[int] appending2(T t) { return for (i <- [0 .. 2]) visit (t) { case leaf(int v): append v + i; }; }
T strat1(T t) = top-down visit (t) { case leaf(int v) => leaf(v + 1) };
T strat2(T t) = bottom-up visit (t) { case branch(a, b) => branch(b, a) };
T strat3(T t) = top-down-break visit (t) { case branch(a, b) => branch(b, a) };
T strat4(T t) = bottom-up-break visit (t) { case branch(a, b) => branch(b, a) case leaf(3) => leaf(33) };
T strat5(T t) = innermost visit (t) { case leaf(int v) => leaf(v - 1) when v > 0 };
T strat6(T t) = outermost visit (t) { case branch(a, leaf(int v)) => leaf(v) case many([*x, leaf(_), *y]) => many([*x, *y]) };
list[value] fails(T t) { r = []; top-down visit (t) { case many([*x, y, *z]): { r += <size1(x), y>; if (size1(x) < 2) fail; r += "end"; } case T q: r += q; } return r; }
int size1(list[value] v) = (0 | it + 1 | _ <- v);
T whens(T t) = visit (t) { case leaf(int v) => leaf(w) when v > 1, int w <- [v .. 10], w % 4 == 0 case T q => q when branch(_, _) := q };
str strings() = visit ("hello world hello") { case "hello" => "bye" case /o/ => "0" };
str strings2() { n = 0; s = visit ("a1b22c") { case /[0-9]+/: { n += 1; insert "<n>"; } }; return s + "<n>"; }
str strings3() = visit ("") { case "" => "empty" };
tuple[int, T] nested(T t) { n = 0; u = visit (t) { case many(ts): { n += 1; x = visit (ts) { case leaf(int v): { n += v; insert leaf(-v); } case named(str s): { n += 100; } }; insert many(x + [leaf(n)]); } }; return <n, u>; }
int defaults(value t) { n = 0; visit (t) { case int i: n += i; default: n += 1000; } return n; }
int order(T t) { x = 1; y = x + size1([visit (t) { case leaf(int v): x += v; }]) + x; return y * 1000 + x; }
map[int, set[int]] maps() = visit ((1: {1, 2}, 2: {3}, 3: {})) { case int i => i / 2 };
value tuples() = visit (<1, "a", [1, 2], ("k": 2)>) { case 2 => 3 case "a" => "b" };
int labels(T t) { n = 0; outer: for (i <- [0 .. 5]) { visit (t) { case leaf(int v): { if (v == 2) continue outer; n += v; if (i == 3) break outer; } } n += 100; } return n; }
str inTemplate(T t) = "<for (i <- [1, 2]) {><visit (t) { case leaf(int v) => leaf(v * i) }>;<}>";
T outside(T t) = visit (t) { case leaf(int v): helper(v); };
void helper(int v) { if (v == 2) insert leaf(22); }
value err1(T t) = visit (t) { case leaf(int v) => 3 };
value err2(T t) = visit (t) { case leaf(int v) => v / (v - 2) > 0 ? leaf(v) : leaf(0) };
value err3(T t) = visit (t) { default: insert leaf(1); };
int fn1(T t) { visit (t) { case leaf(int v): { if (v == 2) fail fn1; if (v == 3) return v; } } return 9; }
default int fn1(T t) = 77;
T kw(T t) = visit (t) { case named(str s) => named(s + "x", k = 5) case n:named(_, k = 5) => n[k = 6] };
value many2() = [strat1(t0), strat2(t0), strat3(t0), strat4(t0), strat5(t0), strat6(t0), whens(t0), kw(t0)];
int decl(T t) { n = 0; visit (t) { case leaf(int v): int w = v; case branch(a, b): z = 1; } return n; }
int decl2(T t) { visit (t) { case leaf(int v): int v = 3; } return 1; }
bool cond(T t) { if (T u := (visit (t) { case leaf(int v) => leaf(v + 1) }), u != t) return true; return false; }

// > early(t0);
// > early2(t0);
// > looping(t0);
// > appending2(t0);
// > many2();
// > strat1(t0);
// > strat2(t0);
// > strat3(t0);
// > strat4(t0);
// > strat5(t0);
// > strat6(t0);
// > whens(t0);
// > fails(t0);
// > strings();
// > strings2();
// > strings3();
// > nested(t0);
// > defaults(<1, [2, "x"]>);
// > order(t0);
// > maps();
// > tuples();
// > labels(t0);
// > inTemplate(t0);
// > outside(t0);
// > err1(t0);
// > err2(t0);
// > err3(t0);
// > fn1(t0);
// > kw(t0);
// > decl(t0);
// > decl2(t0);
// > cond(t0);
