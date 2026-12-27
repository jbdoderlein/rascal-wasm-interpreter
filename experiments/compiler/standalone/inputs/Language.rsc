module Language
// User-defined syntax with a parse, a visit, and concrete patterns.
import IO;
import ParseTree;
import String;

layout Space = [\ \n]*;
lexical Number = [0-9]+;
start syntax Exp
  = number: Number
  | bracket "(" Exp ")"
  > left times: Exp "*" Exp
  > left plus: Exp "+" Exp;

int eval((Exp) `<Number n>`) = toInt("<n>");
int eval((Exp) `(<Exp e>)`) = eval(e);
int eval((Exp) `<Exp a> * <Exp b>`) = eval(a) * eval(b);
int eval((Exp) `<Exp a> + <Exp b>`) = eval(a) + eval(b);

void main() {
  start[Exp] tree = parse(#start[Exp], "1 + 2 * (3 + 4)", |unknown:///|);
  println(eval(tree.top));
  println((0 | it + 1 | /Number _ := tree));
  Exp e = (Exp) `2 * 3`;
  println("<(Exp) `<Exp e> + 1`> = <eval((Exp) `<Exp e> + 1`)>");
  try parse(#start[Exp], "1 + + 2", |unknown:///|);
  catch ParseError(loc l): println("error at <l.offset>");
}
