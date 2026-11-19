module spacetime::demo::minim::Minim


extend lang::std::Layout;
extend lang::std::Id;


start syntax Prog = Stat*;


syntax Stat
    = "var" Id "=" Expr
    | "print" Expr
    | "button" Id
    ;

syntax Expr
    = Int
    | Id
    | left Expr "+" Expr
    ;

lexical Int = [\-]?[0-9]+;

