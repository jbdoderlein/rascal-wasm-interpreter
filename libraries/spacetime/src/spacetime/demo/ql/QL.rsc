module spacetime::demo::ql::QL

extend lang::std::Layout;
extend lang::std::Id;

start syntax Form 
  = form: "form" Str title "{" Question* questions "}"; 

lexical Str = [\"]![\"]* [\"];

lexical Bool = "true" | "false";

lexical Int = [\-]?[0-9]+;

syntax Type 
  = integer: "integer" 
  | boolean: "boolean" 
  | string: "string"
  ;


syntax Question 
  = ifThen: "if" "(" Expr cond ")" Question then () !>> "else" 
  | ifThenElse: "if" "(" Expr cond ")" Question then "else" Question else
  | block: "{" Question* questions "}"
  | answerable: Str prompt Id name ":" Type type
  | computed: Str prompt Id name ":" Type type "=" Expr expr
  ;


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

