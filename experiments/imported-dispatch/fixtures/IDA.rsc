module IDA
int state = 1;
default int helper(int x) = x + 10;
int f(int x) = helper(x) + state;
int bump() { state += 1; return state; }
int(int) keep() = f;
