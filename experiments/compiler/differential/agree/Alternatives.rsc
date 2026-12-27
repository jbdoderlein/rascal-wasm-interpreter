module Alternatives
import IO;
// A `fail` in a condition, a subject, or an else branch does not belong to the inner statement.
public list[int] inElse(int n) { r = []; if (int x := 1 || int x := 2) { r += [x]; if (n > 5) r += [0]; else fail; } return r; }
public void output(int n) { if (true || true) { println("a"); if (n == 9) ; else fail; } }
public list[int] inTest(int n) { r = []; if (int x := 1 || int x := 2) { r += [x]; if (({ if (n > 5) ; else fail; true; })) r += [7]; } return r; }
public list[int] inSubject(int n) { r = []; if (int x := 1 || int x := 2) { r += [x]; switch (({ if (n > 5) ; else fail; n; })) { case 6: r += [6]; } } return r; }
public list[int] inCollection(int n) { r = []; if (int x := 1 || int x := 2) { r += [x]; for (y <- ({ if (n > 5) ; else fail; [n]; })) r += [y]; } return r; }
public list[int] inBody(int n) { r = []; if (int x := 1 || int x := 2) { r += [x]; for (y <- [n, 7]) { if (y > 5) r += [y]; else fail; } } return r; }
public str result([*int a, *int b]) { if (size(a) > 0) return "<a>"; else fail; }
public default str result(list[int] l) = "none";
int size(list[int] l) = (0 | it + 1 | _ <- l);
// > inElse(1)
// > inElse(6)
// > output(1)
// > output(9)
// > inTest(1)
// > inTest(6)
// > inSubject(1)
// > inSubject(6)
// > inCollection(1)
// > inCollection(6)
// > inBody(1)
// > result([1, 2])
// > result([])
