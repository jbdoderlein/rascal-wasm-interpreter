module Edited
int helper(int x) { if (x > 5) fail; return x; }
default int helper(int x) = boom(x);
int boom(int x) { throw "boom<x>"; }
int v = 1;
int setV(int n) { v = n; return v; }
int back(int(int) f) = f(9);
int outerFail(int x) { fail; }
