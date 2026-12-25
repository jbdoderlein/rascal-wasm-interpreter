module Repeated
// A name that occurs two times in one tuple pattern of a generator.
list[int] typed(list[tuple[int,int]] l) = [a | <int a, int a> <- l];
int match(tuple[int,int] t) { if (<a, a> := t) return a; return 0; }
list[int] inner(list[tuple[int,tuple[int,int]]] l) = [a | <a, <a, _>> <- l];
// > typed([<1,2>,<3,3>]);
// > match(<1,2>);
// > inner([<1,<2,3>>,<3,<3,4>>]);
