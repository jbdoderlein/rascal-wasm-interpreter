module Deferred
// An operand must keep its value if a later operand assigns the variable.
import IO;
int size1(value v) = 1;
bool less() { int x = 1; return x < size1(visit([5]) { case int n: x += n; }); }
str strs() { str x = "a"; return "<x><size1(visit([5]) { case int n: x = "b"; })><x>"; }
list[int] block() { int x = 1; y = [x, x + 1]; return y; }
int neg() { int x = 1; return -x + size1(visit([5]) { case int n: x = 4; }); }
// > less();
// > strs();
// > block();
// > neg();
