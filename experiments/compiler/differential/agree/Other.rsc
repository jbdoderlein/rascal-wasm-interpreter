module Other
int state = 500;
int f(int x) = x + 7000;
int only = 5;
public int shared = 9;
int fresh = 77;
int bump() { shared += 1; return shared; }
