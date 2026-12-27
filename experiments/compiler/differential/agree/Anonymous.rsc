module Anonymous
data D = d(int n) | e(list[D] ds);
// The name `_` in front of a pattern does not make a variable.
public bool named() = [_:d(1)] := [d(1)];
public bool namedNot() = [_:d(2)] !:= [d(1)];
public bool inSet() = {_:d(1), *_} := {d(1), d(2)};
public int cases(int n) { int r = 0; switch (n) { case 1: r = 1; case _: 2: r = 2; case int _: 3: r = 3; default: r = 4; } return r; }
public int descend() { int n = 0; for (/_:[*value _] := [1, [2], [3, [4, 6, [7]]]]) { n += 1; } return n; }
public list[int] twice() = [k | [_:d(int k), _:d(int _)] <- [[d(1), d(2)], [d(3), d(4)]]];
public value visited() = visit ([d(1), e([d(2)])]) { case _:d(int k) => d(k + 1) };
public int parameter(_:d(int k)) = k;
public default int parameter(D _) = 0;
public bool caught() { try { throw d(1); } catch _:d(1): { return true; } }
public list[int] typed() = [k | D _:d(int k) <- [d(1), e([])]];
public list[int] shared() { list[int()] fs = []; for (_:d(int k) <- [d(1), d(2)]) { fs += [int() { return k; }]; } return [f() | f <- fs]; }
// > named()
// > namedNot()
// > inSet()
// > cases(1)
// > cases(2)
// > cases(3)
// > cases(4)
// > descend()
// > twice()
// > visited()
// > parameter(d(3))
// > parameter(e([]))
// > caught()
// > typed()
// > shared()
