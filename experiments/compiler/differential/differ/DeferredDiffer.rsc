module DeferredDiffer
// An operand must keep its value if a later operand assigns the variable.
import IO;
int tupleInt() { int x = 1; t = <x, visit([1,2]) { case int n: x += n; }, x>; println(t); return x; }
int addInt() { int x = 1; return x + size1(visit([1,2]) { case int n: x += n; }) * x; }
int size1(value v) = 1;
int args() { int x = 1; return two(x, size1(visit([5]) { case int n: x += n; })); }
int two(int a, int b) = a * 100 + b;
list[int] anyBin() { list[int] x = [1]; return x + [size1(visit([5]) { case int n: x += [n]; })]; }
int index() { list[int] x = [1,2]; return x[size1(visit([5]) { case int n: x = [7,8]; })]; }
list[int] slice() { list[int] x = [1,2]; return x[0..size1(visit([5]) { case int n: x = [7,8]; })]; }
list[int] range() { int x = 0; return [i | i <- [x..size1(visit([5]) { case int n: x = -5; })]]; }
list[int] range2() { int x = 0; return [x..size1(visit([5]) { case int n: x = -5; })]; }
map[int,int] mp() { int x = 0; return (x : size1(visit([5]) { case int n: x = -5; })); }
bool eqv() { bool x = true; return x <==> (size1(visit([5]) { case int n: x = false; }) == 1); }
bool eqs() { str x = "a"; return x == "<size1(visit([5]) { case int n: x = "1"; })>"; }
// > tupleInt();
// > addInt();
// > args();
// > anyBin();
// > index();
// > slice();
// > range();
// > range2();
// > mp();
// > eqv();
// > eqs();
