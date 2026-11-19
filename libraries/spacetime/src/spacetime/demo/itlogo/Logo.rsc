module spacetime::demo::itlogo::Logo

extend lang::std::Layout;


start syntax Logo = Stmt* stats;

syntax Stmt
    = "forward" Expr pixels
    | "turn" Expr degrees
    | "repeat" Expr times "{" Stmt* body "}"
    ;

lexical Int = [\-]?[0-9]+;

syntax Expr = Int;

