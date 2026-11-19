module spacetime::demo::kata::Kata

extend lang::std::Id;
extend lang::std::Layout;

start syntax Kata = Class* classes;

syntax Class = "class" Id name Extends ext Field* fields;

syntax Extends = | ":" Id super;

syntax Field 
    = field: Str label Id name ":" Type type
    | query: Str label Id name ":" Type!ref!multi type "=" Expr expr
    | action: Str label Id name "(" {Formal ","}* formals ")" "{" Stmt* "}"
    ;

syntax Formal = Str label Id name ":" Type type;

syntax Stmt 
  = Id var ":" Type type "=" Expr expr ";"
  | Expr this "." Id action "(" {Expr ","}* args ")" ";"
  | Expr this "." Id field "=" Expr expr ";"
  | Id var "=" Expr expr ";"
  | "if" "(" Expr cond ")" Stmt then () !>> "else"
  | "if" "(" Expr cond ")" Stmt then "else" Stmt els
  | "for" "(" Id var ":" Expr iter ")" Stmt
  | "{" Stmt* "}"
  ;


lexical Str = [\"]![\"]* [\"];

lexical Bool = "true" | "false";

lexical Int = [\-]?[0-9]+;

syntax Type 
  = integer: "int" 
  | boolean: "bool" 
  | string: "str"
  | ref: Id class \ Prim
  | multi: Id class \ Prim  "*"
  ;

keyword Prim = "int" | "bool" | "str";

syntax Expr
  = var: Id name \ "true" \ "false" \ "this"
  | integer: Int
  | string: Str
  | boolean: Bool
  | bracket "(" Expr ")"
  | "this"
  | Expr this "." Id field
  > not: "!" Expr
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

Class findClass(Id c, start[Kata] k) = klass
    when Class klass <- k.top.classes, c := klass.name;

list[Id] getExtends((Class)`class <Id _>: <Id ext> <Field* _>`) = [ext];

default list[Id] getExtends(Class _) = [];

list[Id] subClasses(Id c, start[Kata] k)
  = subs + [*subClasses(s, k) | Id s <- subs ]
  when list[Id] subs := [ x | (Class)`class <Id x>: <Id sup> <Field* _>` <- k.top.classes, c := sup ];


// NB: does not terminate when cyclic inheritance
list[Field] collectFields(Id c, start[Kata] k, set[str] exclude={}) 
    = [ *collectFields(sup, k) | Id sup <- getExtends(klass), "<sup>" notin exclude ]
    + [ f | Field f <- klass.fields ] 
    when Class klass := findClass(c, k);


