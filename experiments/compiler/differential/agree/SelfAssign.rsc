module SelfAssign
// The assigned value is the variable itself.
int twice() { l = [1]; l += l; return l[1]; }
value same(value v) { v = v; return v; }
// > twice();
// > same(1);
