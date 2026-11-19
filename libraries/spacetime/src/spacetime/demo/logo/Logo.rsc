module spacetime::demo::logo::Logo

extend lang::std::Layout;


start syntax Logo = Stmt* stats;

syntax Stmt
    = "forward" Expr pixels
    | "turn" Expr degrees
    | "repeat" Expr times "{" Stmt* body "}"
    ;

lexical Int = [\-]?[0-9]+;
lexical Name   = @category="Variable" name: ([a-zA-Z][a-zA-Z0-9]*);


syntax Expr = Int | Name n "(" Int from "," Int to ")";




