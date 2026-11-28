@bootstrapParser
module FixedQuotes
import ParseTree;
import List;
import lang::rascal::\syntax::Rascal;
syntax Letter = letter: "x";
Expression literalQuote() = (Expression) `1 + 2`;
bool literalPattern() = (Expression) `1+2` := literalQuote();
str scalarConstruction() {
    Expression lhs = (Expression) `1`;
    Expression rhs = (Expression) `2`;
    Expression result = (Expression) `<Expression lhs> + <Expression rhs>`;
    return "<result>";
}
bool scalarPattern() {
    Expression subject = literalQuote();
    if ((Expression) `<Expression lhs> + <Expression rhs>` := subject)
        return "<lhs>" == "1" && "<rhs>" == "2";
    return false;
}
bool negativePattern() = !((Expression) `<Expression lhs> * <Expression rhs>` := literalQuote());
bool wildcardPattern() = (Expression) `<Expression _> + <Expression _>` := literalQuote();
bool nameHole() {
    Expression subject = (Expression) `item is leaf`;
    return (Expression) `<Expression receiver> is <Name constructor>` := subject
        && "<receiver>" == "item" && "<constructor>" == "leaf";
}
str explicitUserParse() = "<parse(#Letter,"x")>";
bool statementList() {
    Expression subject = (Expression) `{ return 1; return 2; }`;
    if ((Expression) `{ <Statement* body> }` := subject) {
        Expression copy = (Expression) `{ <Statement* body> }`;
        return "<copy>" == "{ return 1; return 2; }";
    }
    return false;
}
bool emptyList() {
    FunctionBody subject = (FunctionBody) `{}`;
    if ((FunctionBody) `{ <Statement* body> }` := subject) {
        FunctionBody copy = (FunctionBody) `{ <Statement* body> }`;
        return size(copy.statements.args) == 0;
    }
    return false;
}
int quotedLength() = literalQuote().src.length;
str formalCase(current: (Expression) `<Expression receiver> is <Name constructor>`) = "<constructor>";
default str formalCase(Expression _) = "other";
bool formalPatterns() = formalCase((Expression) `item is leaf`) == "leaf"
    && formalCase((Expression) `1 + 2`) == "other";
str repeatedHoles() {
    if ((Expression) `<Expression x> + <Expression x>` := (Expression) `1 + 2`)
        return "<x>";
    return "no match";
}
bool holeLocations() {
    Expression subject = parse(#Expression, "1+2", |test:///bootstrap-input|);
    if ((Expression) `<Expression lhs> + <Expression rhs>` := subject)
        return lhs.src == |test:///bootstrap-input|(0,1,<1,0>,<1,1>)
            && rhs.src == |test:///bootstrap-input|(2,1,<1,2>,<1,3>);
    return false;
}
str lexicalChars((StringConstant) `"<StringCharacter* chars>"`) = "<chars>";
bool lexicalListHole() = lexicalChars((StringConstant) `"hello"`) == "hello"
    && lexicalChars((StringConstant) `""`) == "";
int mappingCount((Expression) `(<{Mapping[Expression] ","}* mappings>)`) = size([m | m <- mappings]);
bool parameterizedListHole() = mappingCount((Expression) `(1:2, 3:4)`) == 2
    && mappingCount((Expression) `()`) == 0;
int deeplyNestedConcreteVisit() {
    Expression subject = parse(#Expression, "((((((((((((((1))))))))))))))", |test:///nested-visit|);
    int hits = 0;
    visit(subject) { case (Expression) `1`: hits += 1; }
    return hits;
}
bool rewrittenConcreteVisit() {
    Expression subject = parse(#Expression, "1 + 2", |test:///rewritten-visit|);
    Expression result = visit(subject) { case (Expression) `1` => (Expression) `3` };
    return "<result>" == "3 + 2" && subject.src? && !result.src?;
}
