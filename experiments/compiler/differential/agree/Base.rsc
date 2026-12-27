module Base
import IO;
int state = 1;
int f(int x) = x when x < 10;
default int f(int x) = -1;
int callF(int x) = f(x);
int useFree(int x) { fresh = x + 1; return fresh * 2; }
int usePattern(value v) { if (elem := v) return 1; return 0; }
int useState() { state += 1; return state; }
int local() { hidden = 5; hidden += 1; return hidden; }
int callLate() { try { return late(1); } catch: return -5; }
int reduce(list[int] l) = (0 | it + x | x <- l);
int viaVar() { h = callF; return h(20); }
data T = t(int n);
int depth(t(int n)) = n;
