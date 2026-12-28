module KeywordBase
import IO;
alias Size = int;
int counter = 0;
int next() { counter += 1; println("next"); return counter; }
data K = k(int n, Size a = 1, str s = "x", list[int] l = [], set[str] t = {}, map[int, str] m = (), bool b = true)
  | first(int a = next(), int b = 2)
  | second(int a = 1, int b = next(), int c = 3)
  | uses(int n, int a = n + 1, int b = a * 2)
  | wrong(int a = "text", int b = 2)
  | later(int b = 2, str a = 3)
  | open(value v = 4, num w = 5, list[value] q = []);
data G[&T] = g(&T x, list[&T] xs = [], int size = 0);
data C(int common = 11, str label = "shared") = c(int n, int own = 12) | plain();
K make(int n) = k(n);
int sizeOf(K x) = x.a;
