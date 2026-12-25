module RepeatedDiffer
// A name that occurs two times in one tuple pattern of a generator.
list[int] untyped(list[tuple[int,int]] l) = [a | <a, a> <- l];
int forLoop(list[tuple[int,int]] l) { for (<a, a> <- l) return a; return 0; }
value two() = [<a, b> | <a, a, b> <- [<1,1,2>,<1,2,3>]];
// > two();
// > untyped([<1,2>,<3,3>]);
// > forLoop([<1,2>,<3,3>]);
