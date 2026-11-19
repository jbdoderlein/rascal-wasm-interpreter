module IDY
int f(int x) = 200 + x;
str f(bool x) = "Y:bool";
str pick(1) = "Y:one";
default str pick(int x) = "Y:default";
default str only(int x) = "Y:fallback";
