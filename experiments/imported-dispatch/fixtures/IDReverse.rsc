module IDReverse
extend IDB;
extend IDA;
int helper(int x) = x + 1000;
int direct(int x) = f(x);
int setState(int x) { state = x; return state; }
int(int) keepReverse() = f;
int qualified(int x) = IDA::f(x);
