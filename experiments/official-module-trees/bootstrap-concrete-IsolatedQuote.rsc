@bootstrapParser
module IsolatedQuote
import ParseTree;
syntax Expression = local: "@@";
Expression fixedQuote() = (Expression) `1 + 2`;
bool fixedPattern() = (Expression) `<Expression a> + <Expression b>` := fixedQuote();
str localParse() = "<parse(#Expression,"@@")>";
