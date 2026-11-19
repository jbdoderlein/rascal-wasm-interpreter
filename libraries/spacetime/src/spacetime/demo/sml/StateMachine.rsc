module spacetime::demo::sml::StateMachine

extend lang::std::Layout;
extend lang::std::Id;


start syntax Machine = "machine" Id name Decl* vars State* states;

lexical Str = [\"]![\"]* [\"];

lexical Bool = "true" | "false";

lexical Int = [\-]?[0-9]+;

syntax Type 
  = integer: "int" 
  | boolean: "bool" 
  | string: "str"
  ;

syntax Decl = "var" Id name ":" Type typ "=" Expr e;

syntax State = "state" Id name Stmt* statements Trans* transitions;

syntax Stmt = Id name ":=" Expr e;

syntax Trans = "on" Id event "=\>" Id target;

syntax Expr
  = var: Id name \ "true" \ "false"
  | integer: Int
  | string: Str
  | boolean: Bool
  | bracket "(" Expr ")"
  | not: "!" Expr
  > left (
      mul: Expr lhs "*" op Expr rhs
    | div: Expr lhs "/" op Expr rhs
  )
  > left (
      add: Expr lhs "+" op Expr rhs
    | sub: Expr lhs "-" op Expr rhs
  )
  > non-assoc (
      eq: Expr lhs "==" op Expr rhs
    | neq: Expr lhs "!=" op Expr rhs
    | gt: Expr lhs "\>" op Expr rhs
    | lt: Expr lhs "\<" op Expr rhs
    | leq: Expr lhs "\<=" op Expr rhs
    | geq: Expr lhs "\>=" op Expr rhs
  )
  > left and: Expr lhs "&&" op Expr rhs
  > left or: Expr lhs "||" op Expr rhs
  ;

