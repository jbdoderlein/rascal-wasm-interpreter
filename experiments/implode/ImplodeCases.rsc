module ImplodeCases
import ParseTree;
import Exception;
layout L = ([\ \t\n] | Comment)*;
lexical Comment = @category="comment" "/*" [a-z]+ "*/";
lexical D = [0-9]+;
lexical Letter = [a-z]+;
lexical Word = word: [a-z]+;
syntax E = integer: D | add: E "+" E | bracket "(" E ")";
start syntax Input = E;
syntax Digits = {D ","}*;
syntax Flag = "!"?;
syntax MaybeD = D?;
syntax Pair = D ":" D;
syntax Multi = D+;
syntax S = Letter Letter;
data Expr(loc src=|unknown:///|, map[int,list[str]] comments=()) = integer(int n) | add(Expr l, Expr r);
data W(loc location=|unknown:///|) = word(str text);
data Other = unexpected(int n);
data Box[&T] = integer(&T arg);
Expr expr() = implode(#Expr, parse(#start[Input], " (1+2) ", |test:///expr|));
W wordCase() = implode(#W, parse(#Word, "hi", |test:///word|));
Box[int] parameter() = implode(#Box[int], parse(#E, "42"));
bool wordOK() { W v = wordCase(); node n = v; return word("hi") := v && n.src == |test:///word|(0,2,<1,0>,<1,2>); }
bool collections() = implode(#list[int], parse(#Digits,"1,2,1")) == [1,2,1] && implode(#set[int], parse(#Digits,"1,2,1")) == {1,2};
bool optional() = implode(#bool,parse(#Flag,"!")) && !implode(#bool,parse(#Flag,"")) && implode(#list[int],parse(#MaybeD,"7")) == [7] && implode(#list[int],parse(#MaybeD,"")) == [];
bool tupleCase() = implode(#tuple[int,int],parse(#Pair,"1:2")) == <1,2>;
bool ambiguity() = implode(#set[tuple[str,str]],parse(#S,"abc",allowAmbiguity=true)) == {<"a","bc">,<"ab","c">};
str wrong() { try { implode(#Other,parse(#E,"42")); } catch IllegalArgument(_, str message): return message; return "none"; }
str arity() { try { implode(#tuple[int,int,int],parse(#Pair,"1:2")); } catch ArityMismatch(int x, int y): return "<x>/<y>"; return "none"; }
str missingLex() { try { implode(#Other,parse(#D,"42")); } catch IllegalArgument(_, str message): return message; return "none"; }

bool commentsOK() {
  node n = implode(#node, parse(#start[Input], "/*before*/1/*left*/+/*right*/2/*after*/"));
  return n.comments == ((-1): ["/*before*/"], 0: ["/*left*/"], 1: ["/*right*/"], 2: ["/*after*/"]);
}
bool sourceText() = implode(#str, parse(#start[Input], " (1+2) ")) == " (1+2) ";
str invalidIntPayload() { try { implode(#int,parse(#Letter,"xx")); } catch Java(str cls,str message): return "<cls>: <message>"; return "none"; }
str invalidRealPayload() { try { implode(#real,parse(#Letter,"xx")); } catch Java(str cls,str message): return "<cls>: <message>"; return "none"; }
bool lexicalPrimitives() = implode(#real,parse(#D,"12")) == 12. && implode(#bool,parse(#Letter,"false")) == false;
bool snapshot() { try { implode(type(#Expr.symbol, ()), parse(#E,"1+2")); } catch IllegalArgument(_, _): return true; return false; }
tuple[int,int,int,int,int] exprFields() {
  Expr x = expr();
  loc source = x.src;
  return <x.l.n, x.r.n, source.offset, source.length, source.begin.column>;
}
value yieldList() = implode(#value,parse(#Digits,"1,2"));
str invalidBool() { try { implode(#bool,parse(#Letter,"yes")); } catch IllegalArgument(_,str message): return message; return "none"; }

bool repetitions() = implode(#list[int], parse(#Multi,"1 2 3")) == [1,2,3];

str genericFailure() { try { parameter(); } catch IllegalArgument(_, str message): return message; return "none"; }

bool qualified() = ParseTree::implode(#int, ParseTree::parse(#D,"8")) == 8;
