@synopsis{Queries on Rascal modules that both scripts use.}
module rascalwasm::Syntax

import lang::rascal::\syntax::Rascal;
import String;

@synopsis{The text of a name, without the escape characters.}
str plain(value name) = replaceAll("<name>", "\\", "");

@synopsis{The top-level function declarations of a module.}
list[FunctionDeclaration] functions(Module m)
  = [d.functionDeclaration | Toplevel t <- m.body.toplevels, Declaration d := t.declaration, d is function];
