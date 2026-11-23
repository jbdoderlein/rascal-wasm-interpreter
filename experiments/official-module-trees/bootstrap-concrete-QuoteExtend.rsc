module QuoteExtend
extend FixedQuotes;
bool extendedPattern() = (Expression) `<Expression lhs> + <Expression rhs>` := literalQuote();
