module Mixed
// The text of Edited differs from the compiled text, so the evaluator interprets it.
// edit Edited
import Edited;
import IO;
int a(int x) = helper(x) + 1;
int b(int x) { try { return helper(x); } catch str s: { print(s); return 0; } }
int c() { v = 4; setV(9); return v; }
int d() = back(int(int q) { return q * 2; });
int e() = back(boom);
int ff() = outerFail(1);
int gg(int x) { x += helper(x); return x; }
// > a(1);
// > a(8);
// > b(8);
// > c();
// > d();
// > e();
// > ff();
// > gg(3);
