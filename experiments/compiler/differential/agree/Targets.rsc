module Targets
import IO;
// An index in the target of an assignment can contain a statement.
public value sets() { l = [[1, 2]]; l[0][(x := 0) ? x : 1] = 5; return <l, x>; }
public value returns() { l = [[1, 2]]; l[0][{ return 3; }] = 5; return l; }
public value breaks() { l = [[1, 2]]; for (i <- [0, 1]) { l[0][({ if (i == 1) break; i; })] = 5; } return l; }
public value appends() { l = [[1, 2]]; return for (i <- [0, 1]) { l[0][({ append i; i; })] = 5; }; }
public value comprehension() { l = [[1, 2]]; l[0][[y | y <- [1, 0]][1]] = 5; return l; }
// The template changes the variable after the read of the left operand.
public str template() { str s = "a"; return s + "<if (true) { s = "b"; >x<}>"; }
// The text of a literal is not a number of a syntax node.
public value literal(list[int] l) { list[list[int]] m = [l]; m[0][0] = 5; return <"(NODE0)", m>; }
// The name of a function is not a new variable, also if a closure uses it.
int x_() = 7;
public value taken() { x_ = 1; f = int() { return x_; }; return f(); }
public value takenPair() { <x_, y> = <1, 2>; f = int() { return x_ + y; }; return f(); }
// A `break` without a target is not the end of a `try`.
public value leaves(int n) { try { if (n == 5) return 7; while ({ if (n == 1) break; false; }) println("in"); } catch value v: println(v); return "end"; }
// > sets()
// > returns()
// > breaks()
// > appends()
// > comprehension()
// > template()
// > literal([1])
// > taken()
// > takenPair()
// > leaves(5)
// > leaves(2)
// > leaves(1)
