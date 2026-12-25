module Syntax
import ParseTree;
import IO;
layout W = [\ ]*;
lexical Num = [0-9]+;
start syntax Exp = nm: Num n | left add: Exp l "+" Exp r | bracket "(" Exp e ")" | lst: "[" {Exp ","}* es "]";
int ev((Exp)`<Num n>`) = size2("<n>");
int ev((Exp)`<Exp a> + <Exp b>`) = ev(a) * 10 + ev(b);
int ev((Exp)`(<Exp e>)`) = -ev(e);
default int ev(Exp e) { int r = 0; if ((Exp)`[<{Exp ","}* es>]` := e) for (x <- es) { r += ev(x); print("<x>;"); } return r; }
int size2(str s) = s == "1" ? 1 : 2;
int sw(Exp e) { switch (e) { case (Exp)`<Exp a> + 2`: { print("<a>"); if (a is nm) return 1; fail; } case (Exp)`<Exp _> + <Exp b>`: return 2; case nm(n): { print(n); return 3; } } return 4; }
str fld(Exp e) = e is add ? "<e.l>|<e.r>" : "no";
bool eq(Exp a, Exp b) = a == b;
Exp mk(Exp a) = (Exp)`<Exp a>+<Exp a>`;
int cnt(Exp e) { int c = 0; visit (e) { case Num n: c += 1; } return c; }
loc at(Exp e) = e.src;
Exp p(str s) = parse(#Exp, s);
Exp p2(str s) = parse(#start[Exp], s, |test:///x|).top;
// > ev(p("1+2+1"));
// > ev(p("(1 + 2)"));
// > ev(p("[1,2, 1]"));
// > sw(p("1 + 2"));
// > sw(p("(1) + 2"));
// > sw(p("1"));
// > sw(p("(1)"));
// > fld(p("1+ 2"));
// > fld(p("1"));
// > eq(p("1+2"), p2("1+2"));
// > "<mk(p("1"))>";
// > cnt(p("1+2+1"));
// > at(p2("1+2"));
// > p("1+");
// > ev(3);
