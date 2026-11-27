@bootstrapParser
module FixedHoles
import ParseTree;
import List;
import lang::rascal::\syntax::Rascal;
bool arguments(){Expression subject=(Expression) `f(1, 2)`;return (Expression) `<Expression function> ( <{Expression ","}* arguments> <KeywordArguments[Expression] keywords>)` := subject && "<arguments>"=="1, 2" && "<function>"=="f" && "<keywords>"=="";}
bool emptyArguments(){Expression subject=(Expression) `f()`;return (Expression) `<Expression function> ( <{Expression ","}* arguments> <KeywordArguments[Expression] keywords>)` := subject && "<arguments>"=="";}
bool reconstruct(){Expression subject=(Expression) `f(1,2)`;if((Expression) `<Expression function> ( <{Expression ","}* arguments> <KeywordArguments[Expression] keywords>)` := subject){Expression copy=(Expression) `<Expression function>(<{Expression ","}* arguments><KeywordArguments[Expression] keywords>)`;return "<copy>"=="f(1,2)";}return false;}

str showKeywords((KeywordArguments[Expression]) `<KeywordArguments[Expression] arguments>`) = "<arguments>";

bool parameterizedFormal() {
  Expression subject = (Expression) `f(1, name=2)`;
  return (Expression) `<Expression fn>(<{Expression ","}* positional><KeywordArguments[Expression] keywords>)` := subject
      && showKeywords(keywords) == "<keywords>";
}
