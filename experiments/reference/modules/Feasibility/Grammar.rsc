module Feasibility::Grammar

import ParseTree;
import Exception;
import Set;
import Node;

layout Whitespace = [\ \t\n\r]*;
lexical Number = [0-9]+ !>> [0-9];
syntax Expr
    = number: Number
    | bracket "(" Expr inner ")"
    > left multiply: Expr lhs "*" Expr rhs
    > left add: Expr lhs "+" Expr rhs
    ;
syntax Amb = atom: "n" | pair: Amb lhs "+" Amb rhs;
syntax Adjacent = pair: Number Number;
syntax Unicode = pair: "😀" "é";
syntax Empty = empty: ;
syntax Nullable = more: "a" Nullable tail | done: Empty;
syntax MutualA = more: "a" MutualB | done: "a";
syntax MutualB = more: "b" MutualA | done: "b";
syntax Cyclic = again: Cyclic | empty: ;
syntax BinaryCycle = fork: BinaryCycle BinaryCycle | empty: | leaf: "a";
syntax EmptyA = empty: ;
syntax EmptyB = empty: ;
syntax EmptyChoice = viaA: EmptyA | viaB: EmptyB;

syntax RightExpr
    = atom: "n"
    | right power: RightExpr lhs "^" RightExpr rhs
    ;
syntax NonAssocExpr
    = atom: "n"
    | bracket parens: "(" NonAssocExpr inner ")"
    | non-assoc compare: NonAssocExpr lhs "==" NonAssocExpr rhs
    ;
syntax ExcludedChild = blocked: "x" | allowed: "y";
syntax RestrictedChild = restricted: ExcludedChild!blocked child;
syntax SharedChild
    = restricted: ExcludedChild!blocked child
    | unrestricted: ExcludedChild child
    ;
keyword ReservedWord = "if";
lexical Identifier = [a-z]+ \ ReservedWord;
lexical PositiveFollow = [a] >> [b];
lexical NegativeFollow = [a] !>> [b];
lexical PositivePrecede = [b] << [a];
lexical NegativePrecede = [b] !<< [a];
lexical PositiveFollowInput = PositiveFollow [bc]?;
lexical NegativeFollowInput = NegativeFollow [bc]?;
lexical PositivePrecedeInput = [bc]? PositivePrecede;
lexical NegativePrecedeInput = [bc]? NegativePrecede;

int answer() = 42;

bool precedence() {
    Expr tree = parse(#Expr, "1+2*3");
    return tree is add && tree.rhs is multiply;
}

bool associativity() {
    Expr tree = parse(#Expr, "1+2+3");
    return tree is add && tree.lhs is add && tree.rhs is number;
}

bool layoutAndYield() {
    str input = "1 + 2 * 3";
    return "<parse(#Expr, input)>" == input;
}

bool lexicalBoundary() {
    return parse(#Expr, "123") is number;
}

bool ambiguityAllowed() {
    Tree tree = parse(#Amb, "n+n+n", allowAmbiguity=true);
    return amb(set[Tree] alternatives) := tree && size(alternatives) == 2;
}

bool ambiguityRejected() {
    try { parse(#Amb, "n+n+n"); }
    catch Ambiguity(_, _, _): { return true; }
    return false;
}

bool emptyInput() = "<parse(#Empty, "")>" == "";
bool nullableRecursion() = "<parse(#Nullable, "aaa")>" == "aaa";
bool mutualRecursion() = "<parse(#MutualA, "aba")>" == "aba";
bool cyclicForest() = /cycle(_, _) := parse(#Cyclic, "", allowAmbiguity=true);

bool invalidLocation() {
    try { parse(#Expr, "1+?", |test:///invalid|); }
    catch ParseError(loc source): {
        return source.uri == "test:///invalid" && source.offset == 2;
    }
    return false;
}

bool treeLocation() {
    Expr tree = parse(#Expr, "12+3", |test:///expression|);
    return tree.src.uri == "test:///expression"
        && tree.src.offset == 0 && tree.src.length == 4
        && tree.lhs.src.length == 2;
}

bool quotationSourceEquality() = parse(#Expr, "1+2") == (Expr) `1+2`;

bool quotation() = unsetRec(parse(#Expr, "1+2")) == unsetRec((Expr) `1+2`);

bool typedHole() {
    Expr piece = parse(#Expr, "2*3");
    return unsetRec((Expr) `1+<Expr piece>`) == unsetRec(parse(#Expr, "1+2*3"));
}

bool concreteMatch() {
    Expr tree = parse(#Expr, "1+2*3");
    return (Expr) `<Expr left>+<Expr right>` := tree
        && right is multiply && "<left>" == "1";
}

bool transform() {
    Expr tree = parse(#Expr, "1+2*3");
    Expr changed = visit(tree) {
        case (Expr) `2*3` => (Expr) `6`
    };
    return "<changed>" == "1+6";
}

bool lexicalFollow() {
    if ("<parse(#Adjacent, "1 2")>" != "1 2") return false;
    try { parse(#Adjacent, "12"); }
    catch ParseError(_): { return true; }
    return false;
}

bool unicodeLocation() {
    Unicode tree = parse(#Unicode, "😀é", |test:///unicode|);
    return tree.src.length == 2 && "<tree>" == "😀é";
}

bool unicodeError() {
    try { parse(#Unicode, "😀?", |test:///unicode-error|); }
    catch ParseError(loc source): {
        return source.offset == 1 && source.begin.column == 1;
    }
    return false;
}

bool binaryCycleEmpty() = /cycle(_, _) := parse(#BinaryCycle, "", allowAmbiguity=true);
bool binaryCycleA() = /cycle(_, _) := parse(#BinaryCycle, "a", allowAmbiguity=true);
bool emptyAlternatives() {
    Tree tree = parse(#EmptyChoice, "", allowAmbiguity=true);
    return amb(set[Tree] alternatives) := tree && size(alternatives) == 2;
}

bool rejectsInput(type[&T<:Tree] grammarType, str input) {
    try { parse(grammarType, input); }
    catch ParseError(_): { return true; }
    return false;
}

bool rightAssociativity() {
    RightExpr tree = parse(#RightExpr, "n^n^n");
    return tree is power && tree.lhs is atom && tree.rhs is power;
}

bool nonAssocChainRejected() = rejectsInput(#NonAssocExpr, "n==n==n");

bool nonAssocParentheses() {
    NonAssocExpr leftTree = parse(#NonAssocExpr, "(n==n)==n");
    NonAssocExpr rightTree = parse(#NonAssocExpr, "n==(n==n)");
    return leftTree is compare && leftTree.lhs is parens
        && leftTree.lhs.inner is compare && rightTree is compare
        && rightTree.rhs is parens && rightTree.rhs.inner is compare;
}

bool explicitExclusion() {
    return parse(#RestrictedChild, "y").child is allowed
        && rejectsInput(#RestrictedChild, "x");
}

bool exclusionSharedSpan() {
    SharedChild tree = parse(#SharedChild, "x");
    Tree alternatives = parse(#SharedChild, "y", allowAmbiguity=true);
    return tree is unrestricted && tree.child is blocked
        && tree.child.src.offset == 0 && tree.child.src.length == 1
        && amb(set[Tree] choices) := alternatives && size(choices) == 2;
}

bool priorityParentheses() {
    Expr tree = parse(#Expr, "(1+2)*3");
    return tree is multiply && tree.lhs.inner is add && tree.rhs is number;
}

bool keywordExclusion() {
    return "<parse(#Identifier, "iffy")>" == "iffy"
        && "<parse(#Identifier, "name")>" == "name"
        && rejectsInput(#Identifier, "if");
}

bool positiveFollowCondition() {
    return "<parse(#PositiveFollowInput, "ab")>" == "ab"
        && rejectsInput(#PositiveFollowInput, "ac")
        && rejectsInput(#PositiveFollowInput, "a");
}

bool negativeFollowCondition() {
    return "<parse(#NegativeFollowInput, "ac")>" == "ac"
        && "<parse(#NegativeFollowInput, "a")>" == "a"
        && rejectsInput(#NegativeFollowInput, "ab");
}

bool positivePrecedeCondition() {
    return "<parse(#PositivePrecedeInput, "ba")>" == "ba"
        && rejectsInput(#PositivePrecedeInput, "ca")
        && rejectsInput(#PositivePrecedeInput, "a");
}

bool negativePrecedeCondition() {
    return "<parse(#NegativePrecedeInput, "ca")>" == "ca"
        && "<parse(#NegativePrecedeInput, "a")>" == "a"
        && rejectsInput(#NegativePrecedeInput, "ba");
}
