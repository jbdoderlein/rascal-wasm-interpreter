module Guards
import IO;
data T = leaf(int v) | branch(T l, T r);
public T t0 = branch(leaf(1), branch(leaf(2), leaf(3)));
bool p(str s, bool r) { print(s); return r; }
T g1(T t) = visit (t) { case leaf(int v) => leaf(9) when p("a", true) || p("b", true), p("c", v > 1) };
T g2(T t) = visit (t) { case leaf(int v) => leaf(v * 2) when (v > 1 || v > 2) && v < 3 };
T g3(T t) = visit (t) { case leaf(int v) => leaf(v * 2) when v > 2 || v < 2 };
int g4(T t) { int x = 1; visit (t) { case leaf(int v): { x = x + v; x += (x + size1(visit (t) { case leaf(int w): x += 1; })); } } return x; }
int size1(T t) = 1;
int g5(int n) { try { assert int k := n && k > 1; } catch AssertionFailed(): return -1; return 1; }
int g6(int n) { assert int k := n; return k; }
int g7(int n) { int y = 3; try x = n / (n - 1); catch: x = -1; return x + y; }
int g8(int n) { int y = 3; try int x = n; catch: y = 4; return x + y; }
int g10() { x = 1; solve (x) z = x; return z; }

// > g1(t0);
// > g2(t0);
// > g3(t0);
// > g4(t0);
// > g5(1);
// > g5(2);
// > g6(2);
// > g7(1);
// > g7(5);
// > g8(5);
// > g10();
