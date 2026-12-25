module Calculator

import IO;
import List;
import String;
import ParseTree;

layout Whitespace = [\ \t\n]*;
lexical Number = [0-9]+ !>> [0-9];
lexical Id = [a-z]+ !>> [a-z];
start syntax Expression
  = number: Number value
  | variable: Id name
  | bracket "(" Expression ")"
  > left product: Expression left "*" Expression right
  > left sum: Expression left "+" Expression right
  ;

int eval((Expression) `<Number n>`, map[str, int] env) = toInt("<n>");
int eval((Expression) `<Id x>`, map[str, int] env) = env["<x>"];
int eval((Expression) `(<Expression e>)`, map[str, int] env) = eval(e, env);
int eval((Expression) `<Expression l> * <Expression r>`, map[str, int] env) = eval(l, env) * eval(r, env);
int eval((Expression) `<Expression l> + <Expression r>`, map[str, int] env) = eval(l, env) + eval(r, env);

set[str] variables(Tree t) = {"<x>" | /Id x := t};
str unused(Expression e) = toUpperCase("<e>");

void main(list[str] arguments) {
  list[str] inputs = isEmpty(arguments) ? ["1 + 2 * 3", "(a + 2) * b", "a + + b"] : arguments;
  for (str text <- inputs) {
    try {
      Expression e = parse(#start[Expression], text).top;
      println("<left(text, 14)>= <eval(e, ("a": 5, "b": 6))> <sort(toList(variables(e)))>");
    }
    catch ParseError(loc l): println("<text>: parse error at <l.offset>");
  }
  println(intercalate(", ", [toUpperCase(s) | s <- reverse(sort(["pear", "apple", "fig"]))]));
}
set[str] toUnused(list[str] xs) = {*xs};
list[str] toList(set[str] xs) = [x | x <- xs];
