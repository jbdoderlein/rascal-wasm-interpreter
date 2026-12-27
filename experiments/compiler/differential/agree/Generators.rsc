module Generators
// The collection of a generator cannot use the variables of its pattern.
public list[int] loop() { int x = 10; r = []; for (<int x, int() f> <- [<1, int() { return x; }>]) r += [f(), x]; return r; }
public list[int] list_() { int x = 10; return [f() + x | <int x, int() f> <- [<1, int() { return x; }>, <2, int() { return x; }>]]; }
public list[int] test_() { int x = 10; if (<int x, int() f> <- [<1, int() { return x; }>]) return [f(), x]; return []; }
public bool every() { int x = 10; return all(<int x, int() f> <- [<1, int() { return x; }>, <2, int() { return x; }>], f() == 10, x < 3); }
public list[int] second() { int x = 10; return [f() | int i <- [1, 2], <int x, int() f> <- [<5, int() { return x + i; }>]]; }
public list[int] range() { list[int()] fs = []; for (int i <- [0..3]) fs += [int() { return i; }]; return [f() | f <- fs]; }
// > loop()
// > list_()
// > test_()
// > every()
// > second()
// > range()
