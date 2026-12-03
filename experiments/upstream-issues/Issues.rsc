module Issues

// Minimal examples of pinned JVM behavior that looks like a defect.
// See docs/UPSTREAM_ISSUES.md. Each REPL command is in cases.json.
import ParseTree;
import ValueIO;
import IO;
import List;
import analysis::graphs::Graph;

// Syntax declarations come first.
lexical Id = [a-z]+;
lexical Leaf = [0-9]+;
layout WS = [\ ]*;
syntax Pri = Pri "*" Pri > Pri "+" Pri | Leaf;
syntax Top = Pri p;
syntax Top2 = Pri;
syntax Arg[&T] = Id name "=" &T e;
syntax Call = Id f "(" {Arg[Leaf] ","}+ args ")";
syntax Bars = {Leaf "|"}+ items;
syntax Leaves = Leaf* items;

// Callable inequality.
int inc(int x) = x + 1;
bool incEqual() = inc == inc;
bool incNotEqual() = inc != inc;

// Equality and hashing of overloaded functions.
int ov(int x) = 1;
int ov(str s) = 2;
bool ovInList() { value f = ov; list[value] xs = [ov]; return f in xs; }
bool ovInSet() { value f = ov; set[value] xs = {ov}; return f in xs; }
bool ovEqual() { value f = ov; value g = ov; return f == g; }
int ovMapLookup() = (ov: 1)[ov];

// Field update on a tuple and on a constructor.
data Box = box(value v);
value tupleBroadField() { tuple[value v] p = <1>; return p[v=2]; }
value tupleBroadReplacement() { tuple[int v] p = <1>; value x = 2; return p[v=x]; }
value boxBroadField() { Box b = box(1); return b[v=2]; }

// Shortest path on a chain of n edges.
list[int] chainPath(int n) = shortestPathPair({<i, i + 1> | i <- [0..n]}, 0, n);

// Reified grammar definitions.
list[str] defNames(type[value] t) = sort([ s.name | Symbol s <- t.definitions, s has name ]);

// A parameterized syntax formal.
int argCount({Arg[&T] ","}+ args) = 1;

// Syntax list formals.
int plusList(&T+ lst) = 1;

// Reading a reified type back.
data Holder = holder(type[Tree] g);

// Indented printing.
data Pair = pair(list[int] xs, int n);

// Memoization with variable arguments.
int argCalls = 0;
@memo int memoVarargs(int xs...) { argCalls += 1; return argCalls; }
str memoSequence() = "<memoVarargs(1, 2)>:<memoVarargs([1, 2])>:<memoVarargs(1, 2)>:<argCalls>";
