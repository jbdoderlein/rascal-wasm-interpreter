module Kernels

int fib(int n) = n < 2 ? n : fib(n - 1) + fib(n - 2);
int calls() = fib(24);

data T = leaf(int v) | branch(T l, T r);
T build(int d) = d == 0 ? leaf(1) : branch(build(d - 1), build(d - 1));
int visitsum(T t) { s = 0; visit (t) { case leaf(int v): s += v; } return s; }
T tree = build(15);
int visits() = visitsum(tree);
