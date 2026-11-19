module IDX
int f(int x) = 100 + x;
str f(str x) = "X:" + x;
str pick(0) = "X:zero";
str pick(int x) { fail pick; }
str only(int x) { fail only; }
