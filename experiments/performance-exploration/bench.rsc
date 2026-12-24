module B

import List;
import Set;
import Map;
import String;
import ParseTree;

int fib(int n) = n < 2 ? n : fib(n - 1) + fib(n - 2);
int calls() = fib(22);

int intloop() { s = 0; for (i <- [0..1000000]) { s += i % 7; } return s; }

int listappend() { list[int] l = []; for (i <- [0..30000]) l += [i]; return size(l); }
int listindex() { l = [0..30000]; s = 0; for (i <- [0..30000]) s += l[i]; return s; }
int setinsert() { set[int] s = {}; for (i <- [0..10000]) s += {i}; return size(s); }
int setmember() { s = {*[0..10000]}; c = 0; for (i <- [0..10000]) if (i in s) c += 1; return c; }
int mapupdate() { map[int,int] m = (); for (i <- [0..10000]) m[i] = i; s = 0; for (i <- [0..10000]) s += m[i]; return s; }
int comprehension() = size({ x * x | x <- [0..20000] });
int strings() { s = ""; for (i <- [0..20000]) s += "x"; return size(s); }
int interpolate() { n = 0; for (i <- [0..50000]) n += size("item <i> of <50000>"); return n; }

data T = leaf(int v) | branch(T l, T r);
T build(int d) = d == 0 ? leaf(1) : branch(build(d - 1), build(d - 1));
int visitsum() { t = build(15); s = 0; visit (t) { case leaf(int v): s += v; } return s; }
int rewrite() { t = build(14); t = bottom-up visit (t) { case leaf(int v) => leaf(v + 1) }; s = 0; visit (t) { case leaf(int v): s += v; } return s; }
int dispatch() { t = build(14); return sum(t); }
int sum(leaf(int v)) = v;
int sum(branch(T l, T r)) = sum(l) + sum(r);

int listmatch() { l = [0..1500]; c = 0; for ([*_, int x, *_] := l, x % 2 == 0) c += 1; return c; }
int closure() { r = { <i, i + 1> | i <- [0..250] }; return size(r+); }
int relcompose() { r = { <i, i + 1> | i <- [0..3000] }; return size(r o r); }

lexical Num = [0-9]+;
layout W = [\ ]* !>> [\ ];
syntax E = Num | left E "*" E > left E "+" E | "(" E ")";
int parsing() { s = intercalate(" + ", ["<i> * (<i> + 1)" | i <- [0..30]]); parse(#E, s); return size(s); }

syntax Stm = Num ":=" Num;
syntax Prog = {Stm ";"}* stms;
int biglist() { parse(#Prog, intercalate(";", ["<i> := <i>" | i <- [0..8000]])); return 1; }
int manyparses() { n = 0; for (i <- [0..300]) { parse(#E, "<i> * (<i> + 1)"); n += 1; } return n; }
