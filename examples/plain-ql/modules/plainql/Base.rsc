module plainql::Base

// What the two semantics of QL without Spacetime share (PlainApp, PlainSmallStepApp):
// Base.rsc with plain values instead of holes. The baseline "DSL without Spacetime"
// of RQ3 (eval/Sloc.rsc).



import salix::HTML;
import salix::Core;

import plainql::QL;

import ParseTree;
import String;
import Type;

alias Env = map[str, value];
alias Types = map[str, Type];
alias Display = map[str, bool];
alias Prompt = map[str, str];

start[Form] example() = parse(#start[Form], "form \"Tax Office example\" { 
  \"Did you dfkkjbuy a house in 2010?\"
    hasBoughtHouse: boolean
  
  \"Did dnter a loan?\"
    hasMaintLoan: boolean
    
  \"Did you sell a house in 2010?\"
    hasoldHouse: boolean 

   
  if (hasoldHouse) {
    \"What was the selling price?\"
      sellingPrice: integer
    \"Private debts for the sold house:\"
      privateDebt: integer
    \"Value residue:\"
      valueResidue: integer = sellingPrice - privateDebt
      
  }
}");

Env initialEnv(start[Form] f) = ( "<q.name>": defaultValue(q.\type) | /Question q := f, q has name );

Types initialTypes(start[Form] f) = ( "<q.name>": q.\type | /Question q := f, q has name );

Prompt initialPrompt(start[Form] f) = ( "<q.name>": "<q.prompt>" | /Question q := f, q has name );

value defaultValue((Type)`integer`) = 0;
value defaultValue((Type)`boolean`) = false;
value defaultValue((Type)`string`) = "";

@synopsis{The value of an answer, as the user typed it (unchanged if it is not valid).}
value parseInput((Type)`integer`, str s, value old) = /^-?[0-9]+$/ := s ? toInt(s) : old;
value parseInput((Type)`boolean`, str s, value _) = s == "true";
value parseInput((Type)`string`, str s, value _) = s;

value evalOp((Expr)`<Id name>`, Env env) = env["<name>"];
value evalOp((Expr)`<Int x>`, Env env) = toInt("<x>");
value evalOp((Expr)`<Str x>`, Env env) = "<x>"[1..-1]; // without the quotes, as typed answers
value evalOp((Expr)`<Bool x>`, Env env) = "<x>"=="true";
value evalOp((Expr)`(<Expr x>)`, Env env) = evalOp(x,env);
value evalOp((Expr)`!<Expr e>`, Env env) = !typeCast(#bool,evalOp(e,env));
value evalOp((Expr)`<Expr lhs> * <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) * typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> / <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) / typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> - <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) - typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> + <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) + typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> == <Expr rhs>`, Env env) = evalOp(lhs,env) == evalOp(rhs,env);
value evalOp((Expr)`<Expr lhs> != <Expr rhs>`, Env env) = evalOp(lhs,env) != evalOp(rhs,env);
value evalOp((Expr)`<Expr lhs> \> <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) > typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> \< <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) < typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> \<= <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) <= typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> \>= <Expr rhs>`, Env env) = typeCast(#int,evalOp(lhs,env)) >= typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> && <Expr rhs>`, Env env) = typeCast(#bool,evalOp(lhs,env)) && typeCast(#bool,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> || <Expr rhs>`, Env env) = typeCast(#bool,evalOp(lhs,env)) || typeCast(#bool,evalOp(rhs,env));

default value evalOp(Expr e, Env env){
  throw "Not implemented";
}

@synopsis{An answer to the question `q`, as the user typed it.}
data Msg = updateQuestion(str q, str v);

@synopsis{The widget of an answer, by the type of its question (SalixHole.rsc gives it for holes).}
void field((Type)`integer`, value v, Msg(str) msg) {
  input(\type("number"), \value("<v>"), onInput(msg));
}
void field((Type)`boolean`, bool v, Msg(str) msg) {
  input(\type("checkbox"), property("checked", v ? "true" : ""), onClick(msg("<!v>")));
}
void field((Type)`string`, value v, Msg(str) msg) {
  input(\type("text"), \value("<v>"), onInput(msg));
}
