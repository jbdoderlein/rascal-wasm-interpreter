module spacetime::demo::ql::Base

// What the two semantics of QL share (App: a whole evaluation per answer, SmallStepApp:
// one question at a time): the answers as holes, and the evaluation of expressions.

extend spacetime::lib::holes::Hole;
extend spacetime::lib::holes::SalixHole;

import spacetime::demo::Demo;
import spacetime::demo::ql::QL;

import ParseTree;
import String;
import Type;

alias Env = Record;

alias Schema = RecordSchema;

alias Display = map[str, bool];
alias Prompt = map[str, str];

start[Form] example() = parse(#start[Form], demos + "ql/tax.myql");

Env initialEnv(start[Form] f) = ("<q.name>": holeFromType(q.\type) | /Question q := f, q has name );

Prompt initialPrompt(start[Form] f) = ( "<q.name>": "<q.prompt>" | /Question q := f, q has name);

Hole holeFromType((Type)`integer`) = newHole(vint());
Hole holeFromType((Type)`boolean`) = newHole(vbool());
Hole holeFromType((Type)`string`) = newHole(vstr());

value evalOp((Expr)`<Id name>`, Env env) = env["<name>"].val;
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

@synopsis{An answer, migrated to the new type of its question (none if the question is gone).}
list[Msg] migrateAnswer(Schema oldSchema, Schema newSchema, str q, str v) {
  if(q notin newSchema){
    return [];
  }
  value possibleVal = migrate(oldSchema[q], newSchema[q], parseInput(oldSchema[q], v));
  return [updateQuestion(q, "<possibleVal>")];
}
