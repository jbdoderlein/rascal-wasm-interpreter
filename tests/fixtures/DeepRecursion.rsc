module DeepRecursion
// Each function uses the stack through a different evaluator path.
data T = leaf() | nd(T t) | dflt(int n, int m = n == 0 ? 0 : dflt(n - 1).m + 1);
int plain(int n) = n == 0 ? 0 : 1 + plain(n - 1);
int block(int n) { int l = n; while (l > 0) { { int m = l - 1; return 1 + block(m); } } return 0; }
int tries(int n) { if (n == 0) return 0; try { return 1 + tries(n - 1); } catch str s: return 0; }
int nested(int n) { if (n == 0) return 0; if (true) { for (i <- [1]) { try { switch (n) { case int k: { return 1 + nested(k - 1); } } } catch str s: return 0; finally { ; } } } return 0; }
int visits(int n) { if (n == 0) return 0; int r = 0; visit (leaf()) { case leaf(): r = 1 + visits(n - 1); } return r; }
int visitTries(int n) { if (n == 0) return 0; int r = 0; visit (nd(leaf())) { case leaf(): { try { r = 1 + visitTries(n - 1); } catch str s: r = 0; } } return r; }
int first(list[int] l) = l[0];
int combined(int n) { if (n == 0) return 0; int r = 0; top-down visit ([<1, nd(leaf())>]) { case leaf(): { for (i <- [1]) { if (true) { try { switch (n) { case int k: { r = 1 + first([combined(j) | j <- [k - 1]]); } } } catch str s: r = 0; } } } } return r; }
int comprehension(int n) = n == 0 ? 0 : 1 + [comprehension(m) | m <- [n - 1], int k := m][0];
int closure(int n) = n == 0 ? 0 : 1 + (int() { return closure(n - 1); })();
int fieldDefault(int n) = dflt(n).m;
int interpolation(int n) = n == 0 ? 0 : (/<d:.*>/ := "<interpolation(n - 1)>") ? n : 0;
int reducer(int n) = n == 0 ? 0 : (1 | it + reducer(m) | m <- [n - 1]);
int guard(int n) = n when n == 0 || guard(n - 1) == n - 1;
T deep(int n) { T t = leaf(); for (i <- [0 .. n]) t = nd(t); return t; }
int walk(int n) { visit (deep(n)) { case leaf(): return n; } return 0; }
