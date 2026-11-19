module Example::Expressions

// This grammar is valid Rascal source and uses the supported declaration subset.
layout WS = [\ \t\n\r]*;
lexical Number = [0-9]+ !>> [0-9];
syntax Expr
    = number: Number
    | group: "(" Expr ")"
    > left multiply: Expr "*" Expr
    > left add: Expr "+" Expr
    ;
