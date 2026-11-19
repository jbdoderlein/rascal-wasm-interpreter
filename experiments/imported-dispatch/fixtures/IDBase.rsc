module IDBase
extend IDA;
extend IDB;
int helper(int x) = x + 100;
int direct(int x) = f(x);
int qualified(int x) = IDA::f(x);
int setState(int x) { state = x; return state; }
int(int) keepBase() = f;
