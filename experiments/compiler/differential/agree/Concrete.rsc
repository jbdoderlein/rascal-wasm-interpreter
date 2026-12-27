module Concrete
// Concrete syntax with variables.
import ParseTree;
import IO;
lexical Id = [a-z]+ !>> [a-z];
lexical Num = [0-9]+ !>> [0-9];
layout WS = [\ ]* !>> [\ ];
start syntax E = id: Id | number: Num | left add: E "+" E | call: Id "(" {E ","}* ")";
E single() = (E) `a + 1`;
E sum(E a, E b) = (E) `<E a> + <E b>`;
E swap((E) `<E a> + <E b>`) = (E) `<E b> + <E a>`;
default E swap(E e) = e;
E rename(E e) = visit (e) { case (E) `<Id x>` => (E) `z` when "<x>" == "a" };
E calls(Id f, E a) { r = (E) `<Id f>()`; if ((E) `<Id g>(<{E ","}* as>)` := r) r = (E) `<Id g>(<{E ","}* as>, <E a>)`; return r; }
E loop(int n) { E r = (E) `a`; for (_ <- [0..n]) { r = (E) `<E r> + b`; } return r; }
int size1((E) `<Id _>(<{E ","}* as>)`) = (0 | it + 1 | _ <- as);
list[str] parts((E) `<Id _>(<{E ","}* as>)`) = ["<a>" | a <- as];
E later() { x = (E) `a`; y = (E) `<E x> + <E x>`; x = (E) `b`; return (E) `<E y> + <E x>`; }
E missing() = (E) `<E nothing>`;
E wrong(Num n) = (E) `<E n>`;
E global() = (E) `<E g> + 1`;
E g = (E) `g`;
// > "<single()>";
// > "<sum([E] "a", [E] "b")>";
// > "<swap([E] "a + 1")>";
// > "<swap([E] "a")>";
// > "<rename([E] "a + b + a")>";
// > "<calls([Id] "f", [E] "1")>";
// > "<loop(3)>";
// > size1([E] "f(a, b, c)");
// > size1([E] "f()");
// > parts([E] "f(a, b + 1)");
// > "<later()>";
// > missing();
// > wrong([Num] "1");
// > "<global()>";
// > single() == sum([E] "a", [E] "1");
// > single();
