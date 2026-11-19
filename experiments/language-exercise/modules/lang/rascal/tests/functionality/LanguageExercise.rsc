@synopsis{Exercise Rascal language features without standard-library imports.}
module lang::rascal::tests::functionality::LanguageExercise

// Local grammar definitions. These are language features, not module tests.
layout ExerciseLayout = [\ \t\n\r]*;
keyword ExerciseKeyword = "if" | "else";
lexical ExerciseName = [a-z]+ !>> [a-z] \ ExerciseKeyword;
lexical ExerciseInteger = [0-9]+ !>> [0-9];
start syntax ExerciseExpression
  = number: ExerciseInteger number
  | name: ExerciseName name
  | bracket bracketed: "(" ExerciseExpression inner ")"
  > left multiply: ExerciseExpression lhs "*" ExerciseExpression rhs
  > left add: ExerciseExpression lhs "+" ExerciseExpression rhs
  ;
syntax ExerciseSequence[&Element] = sequence: &Element* elements;
syntax ExerciseIntegerSequence = ExerciseSequence[ExerciseInteger];
syntax ExerciseRegulars = regulars: "items" {ExerciseInteger ","}* values ";" ExerciseName? tail;
syntax ExercisePlus = plus: ExerciseInteger+ values;
syntax ExerciseSeparatedPlus = plus: {ExerciseInteger ","}+ values;
syntax ExerciseAlternative = ("a" | "b") ("c" "d") ();
lexical ExerciseInsensitive = 'hello';
lexical ExerciseClass = [a-z] - [aeiou];
lexical ExerciseFollow = "a" >> "b";
lexical ExerciseNotFollow = "a" !>> "b";
lexical ExercisePrecede = "a" << "b";
lexical ExerciseNotPrecede = "a" !<< "b";
lexical ExerciseDifference = [a-z]+ \ "if";
syntax ExerciseRestricted = ExerciseExpression!add;
lexical ExerciseLine = ^ "x";
lexical ExerciseLineEnd = "x" $;
lexical ExerciseColumn = "x" @ 0;
syntax ExerciseFollowPair = ExerciseFollow "b";
syntax ExerciseNotFollowPair = ExerciseNotFollow ("b" | "c");
syntax ExercisePrecedePair = "a" ExercisePrecede;
syntax ExerciseNotPrecedePair = ("a" | "c") ExerciseNotPrecede;
syntax ExerciseAssociative = atom: "x"
  > right power: ExerciseAssociative base "^" ExerciseAssociative exponent
  > non-assoc compare: ExerciseAssociative "=" ExerciseAssociative
  > assoc (left plus: ExerciseAssociative "+" ExerciseAssociative
         | left minus: ExerciseAssociative "-" ExerciseAssociative)
  ;

/*
 * Scope and use
 * ------------
 * Source grammar: lang/rascal/syntax/Rascal.rsc.
 * This file tests feature families, not every possible program or error.
 * The module header is required. Module-system behavior is outside this test.
 * No test calls a standard-library function or accesses an external resource.
 * Inline parsing uses the language operator [Type], not a library parser.
 *
 * Run main with the Rascal interpreter. It returns zero if all checks pass.
 * From the repository root, run:
 * java -jar target/rascal-0.43.2-SNAPSHOT.jar lang::rascal::tests::functionality::LanguageExercise
 * In the Rascal shell, import this module. Then use:
 * :test lang::rascal::tests::functionality::LanguageExercise
 * Each test also works with the normal Rascal test command.
 * main calls each test separately. A failed check reports its name.
 *
 * Sources for the examples, relative to lang/rascal/tests:
 * basic: Integers, Booleans, Strings1, Lists, Sets, Maps, Tuples,
 *        Relations, ListRelations, Locations, IsDefined, Generics, Functions.
 * functionality: Pattern, PatternSet1, PatternDescendant, RegExp,
 *        Comprehension, Reducer, Statement, Accumulating, Switch,
 *        Scoping, FunctionComposition, KeywordParameter, TryCatch,
 *        Visit1, Visit2, Interpolation, Reification, ParsingRegulars.
 * concrete: Syntax1, Terms, Function.
 *
 * Coverage map
 * ------------
 * Declarations and types: aliases, generic ADTs, common keyword parameters,
 * constructor fields, tags, visibility, variables, functions, bounded types,
 * function types, scalar types, containers, relations, syntax types, reification.
 * Expressions: literals, calls, closures, blocks, ranges, slices, fields,
 * projections, updates, composition, collection operators, definedness,
 * comparisons, Boolean operators, matching, comprehensions, quantifiers, folds.
 * Patterns: typed and untyped bindings, wildcard, repeated variables, literals,
 * constructors, lists, sets, typed maps, tuples, splices, becomes, anti, descendants,
 * regular expressions, concrete syntax, reified types.
 * Statements: assertions, assignments, blocks, local functions, conditions,
 * loops, labels, break, continue, fail, append, solve, switch, exceptions,
 * return, visit, insert. All six explicit visit strategies have checks.
 * Strings: escapes, Unicode, margins, interpolation, all five template forms.
 * Grammars: layout, lexical, keyword, start, parameterization, alternatives,
 * precedence, associativity, bracket, labels, regular symbols, restrictions.
 *
 * Grammar-only limits
 * -------------------
 * Rascal.rsc also contains forms without usable standalone semantics.
 * These forms are reference specimens, not executable coverage:
 *   tag function exercise on int;     // Tag declarations are not implemented.
 *   (n) += 1;                         // Bracket assignment is not implemented.
 *   xs <<= 1; xs << 1; 1 >> xs;        // Append operators are not implemented.
 *   ("x": int n) := ("x": 1);          // Map patterns are not implemented.
 *   [+int xs] := [1];                 // SplicePlus patterns are not implemented.
 *   $2024-02-29T12:34:56Z$;           // The datetime evaluator rejects Z.
 *   $T12:34:56$;                      // The time-only evaluator rejects colons.
 *   1F; 1f;                          // Float suffixes fail numeric conversion.
 *   bag[int] b;                       // Bags are not implemented.
 *   global int counter;               // GlobalDirective is not implemented.
 *   dynamic int x = 0;                // No dynamic declaration implementation.
 *   anno int Term @ mark;             // Obsolete annotation declaration.
 *   t[@mark=1]; t@mark; t@mark = 2;    // Obsolete annotation operations.
 *   java int foreign(int n);          // Requires a Java implementation.
 *   int abstractFunction(int n);      // Requires a later implementation.
 *   type(s, d) := #list[int];          // This pattern does not match in this runtime.
 *   [a-z] || [0-9]; [a-z] && [b-z];    // Compound classes can give ambiguous ASTs.
 *   filter;                           // Requires a parser-filter callback.
 * Shell commands belong to Command, not Module. They cannot occur here.
 * Imports, extensions, module parameters, and renamings are outside the scope.
 * Static-error tests require separate rejected inputs. This file must load.
 */

// Declarations, generic types, constructor selectors, and keyword fields.
alias Numbers = list[int];
alias PairOf[&T] = tuple[&T first, &T second];
data Box[&T] = box(&T item);
data Term(str origin = "local")
  = leaf(int number)
  | branch(Term left, Term right)
  | empty()
  ;
data Marker;
data Marker = marker();
data Problem = problem(str reason);
@exercise{A tagged function.}
public int increment(int n) = n + 1;
private int doubleNumber(int n) = n * 2;
int globalCounter = 0;
int uninitializedGlobal;

&T identity(&T x) = x;
&T <: num boundedIdentity(&T <: num x) = x;
int factorial(0) = 1;
default int factorial(int n) = n * factorial(n - 1);
str classify(int _) = "integer";
str classify(str _) = "string";
str positive(int n) = "positive" when n > 0;
default str positive(int _) = "other";
str rejectOne(1) { fail rejectOne; }
default str rejectOne(int _) = "default";
int sumArguments(int xs..., int initial = 0) = (initial | it + x | x <- xs);
int apply(int (int) f, int x) = f(x);
int (int) adder(int n) = int (int x) { return n + x; };
void setCounter(int n) { globalCounter = n; return; }
int divideChecked(int n, int d) throws Problem {
  if (d == 0) throw problem("zero");
  return n / d;
}

// Literals and numeric promotion.
test bool integerLiterals() = 42 == 0x2A && 42 == 052 && -42 < 0;
test bool realLiterals() = 1d == 1.0 && 1D == 1. && .5 == 5e-1
  && 1.25e+2D == 125.0;
test bool rationalLiterals() = 2r4 == 1r2 && 3r == 3r1;
test bool arithmetic() = 2 + 3 * 4 == 14 && 7 / 2 == 3
  && 7 % 3 == 1 && -7 mod 3 == 2 && 1r2 + 1r3 == 5r6
  && 1 + 0.5 == 1.5;
test bool comparisons() = 1 < 2 && 2 > 1 && 2 <= 2 && 3 >= 2
  && 1 != 2 && 1 == 1.0;
test bool booleanOperators() = !false && (false || true)
  && (false ==> false) && (true <==> true)
  && (true ? 10 : 20) == 10;
test bool shortCircuit() = !(false && [1][9] == 0)
  && (true || [1][9] == 0);
test bool datesAndTimes() {
  datetime date = $2024-02-29$;
  datetime stamp = $2024-02-29T12:34:56.789+00:00$;
  return date.year == 2024 && date.month == 2 && date.day == 29
    && stamp.hour == 12 && stamp.minute == 34 && stamp.second == 56
    && stamp.timezoneOffsetHours == 0;
}
test bool locations() {
  str scheme = "memory", part = "example";
  loc base = |<scheme>:///<part>/file.rsc|;
  loc region = base(3, 4, <1, 3>, <1, 7>);
  return base.scheme == "memory" && base.path == "/example/file.rsc"
    && region.offset == 3 && region.length == 4
    && region.begin == <1, 3> && region.end == <1, 7>
    && base[path="/other"].path == "/other";
}

// Strings, including every StringTemplate alternative.
test bool stringEscapes() = "\u0041\U000042\a43" == "ABC"
  && "\"\'\\\<\>\b\f\n\r\t" != "";
test bool stringMargin() = "first
  'second" == "first\nsecond";
test bool interpolation() = "value=<1 + 2>" == "value=3";
test bool templateIf() = "<if (true) {>yes<}>" == "yes";
test bool templateIfElse() = "<if (false) {>yes<} else {>no<}>" == "no";
test bool templateFor() = "<for (x <- [1, 2]) {>v<x><}>" == "v1v2";
test bool templateWhile() {
  int n = 2;
  return "<while (n > 0) {>x< n -= 1; }>" == "xx";
}
test bool templateDoWhile() {
  int n = 2;
  return "<do { n -= 1;>x<n><} while (n > 0)>" == "x1x0";
}

// Lists, sets, maps, tuples, relations, and their operators.
test bool listOperations() = [1, 2] + [3] == [1, 2, 3]
  && [1, 2, 1] - [1] == [2, 1]
  && ([1, 2] & [2, 3]) == [2]
  && [0, *[1, 2], 3] == [0, 1, 2, 3];
test bool rangesAndSlices() {
  Numbers xs = [0..6];
  return xs == [0, 1, 2, 3, 4, 5] && [0, 2..7] == [0, 2, 4, 6]
    && [3..0] == [3, 2, 1] && xs[-1] == 5
    && xs[1..4] == [1, 2, 3] && xs[..2] == [0, 1]
    && xs[4..] == [4, 5] && xs[0, 2..6] == [0, 2, 4]
    && "abcdef"[1..4] == "bcd";
}
test bool setOperations() = {1, 1, 2} == {1, 2}
  && {1, 2} + {2, 3} == {1, 2, 3}
  && {1, 2} - {2} == {1} && ({1, 2} & {2, 3}) == {2}
  && {0, *{1, 2}} == {0, 1, 2} && 1 in {1, 2} && 3 notin {1, 2}
  && {1} < {1, 2};
test bool mapOperations() {
  map[str key, int amount] m = ("a": 1, "b": 2);
  return m["a"] == 1 && "a" in m && "c" notin m
    && m + ("b": 3) == ("a": 1, "b": 3)
    && m - ("a": 1) == ("b": 2)
    && (m & ("a": 1)) == ("a": 1) && () == ();
}
test bool tupleOperations() {
  PairOf[int] p = <1, 2>;
  return p.first == 1 && p[1] == 2 && p has second
    && p[first=3] == <3, 2> && p<second, first> == <2, 1>
    && p<0, 1> == p;
}
test bool relationOperations() {
  rel[int source, int target] r = {<1, 2>, <2, 3>};
  return r[1] == {2} && r<source> == {1, 2}
    && (r o r) == {<1, 3>} && r+ == {<1, 2>, <2, 3>, <1, 3>}
    && r* == {<1, 1>, <2, 2>, <3, 3>, <1, 2>, <2, 3>, <1, 3>}
    && ({1, 2} * {3}) == {<1, 3>, <2, 3>}
    && ({<1, 2>} join {<3, 4>}) == {<1, 2, 3, 4>};
}
test bool listRelationOperations() {
  lrel[int source, str target] r = [<1, "a">, <1, "b">, <2, "c">];
  return r[{1}] == ["a", "b"] && r<target> == ["a", "b", "c"]
    && ([1, 2] * [3]) == [<1, 3>, <2, 3>];
}
test bool nodesAndConstructors() {
  Term t = branch(leaf(1), empty(), origin="input");
  node n = "sample"(1, "x");
  n = n[active=true];
  return t is branch && t has left && t.left.number == 1
    && t.origin == "input" && leaf(0).origin == "local"
    && t[origin="changed"].origin == "changed"
    && n[0] == 1 && n.active == true && n has active
    && box("text").item == "text" && marker() is marker;
}
test bool definedness() {
  map[str, int] m = ("yes": 1);
  return m["yes"]? && !m["no"]? && (m["no"] ? 7) == 7
    && ![0][8]? && ([0][8] ? 9) == 9;
}

// Enumeration, backtracking, comprehensions, and the reducer variable it.
test bool comprehensions() = [x * x | x <- [1..5], x % 2 == 0] == [4, 16]
  && {x % 2 | x <- [0..4]} == {0, 1}
  && (x: x * x | x <- [1..3]) == (1: 1, 2: 4)
  && [x, -x | x <- [1, 2]] == [1, -1, 2, -2];
// This interpreter returns false for all with an empty generator.
test bool quantifiers() = any(x <- [1, 2, 3], x > 2)
  && all(x <- [1, 2, 3], x > 0) && !all(x <- [], false)
  && !any(x <- [], true);
test bool reducers() = (0 | it + x | x <- [1..5]) == 10
  && (1 | it * x | x <- [1..5]) == 24;
test bool nestedGenerators() = [<x, y> | x <- [1, 2], y <- [3, 4], x + y == 5]
  == [<1, 4>, <2, 3>];

// Patterns. Each successful binding also checks the bound value.
test bool scalarPatterns() = <int n, str s, _> := <3, "x", true>
  && n == 3 && s == "x" && [-1] := [-1] && 2 !:= 3;
test bool repeatedPatternVariables() = <x, x> := <3, 3> && !(<y, y> := <3, 4>);
test bool listPatterns() = [1, *int middle, 4] := [1, 2, 3, 4]
  && middle == [2, 3];
test bool suffixPattern() = [1, rest*] := [1, 2, 3] && rest == [2, 3];
test bool setPatterns() = {1, int other, *int rest} := {1, 2, 3}
  && other in {2, 3} && rest == {2, 3} - {other};
test bool typedMapPattern() = map[str, int] m := ("x": 3) && m["x"] == 3;
test bool constructorPatterns() = branch(leaf(int n), Term r, origin=str source)
  := branch(leaf(3), empty(), origin="test")
  && n == 3 && r == empty() && source == "test";
test bool becomesPatterns() = whole: [int n] := [3] && whole == [3] && n == 3
  && Term term: leaf(int k) := leaf(4) && k == 4;
test bool antiPatterns() = !leaf(0) := leaf(1) && ![1, 2] := [1, 3];
test bool descendantPatterns() = /leaf(int n) := branch(empty(), leaf(7)) && n == 7;
test bool regularExpressionPatterns() = /^<word:[a-z]+>-<digits:[0-9]+>$/ := "item-42"
  && word == "item" && digits == "42" && /abc/i := "ABC";
test bool regularExpressionEnumeration() = [digit | /<digit:[0-9]>/ := "a1b2"] == ["1", "2"];
test bool listPatternBacktracking() = [<prefix, suffix> | [*int prefix, *int suffix] := [1, 2]]
  == [<[], [1, 2]>, <[1], [2]>, <[1, 2], []>];

// Functions, dispatch, closures, captures, generics, and local scope.
test bool functionDispatch() = factorial(5) == 120 && classify(1) == "integer"
  && classify("x") == "string" && positive(1) == "positive"
  && positive(0) == "other" && rejectOne(1) == "default";
test bool functionArguments() = sumArguments() == 0 && sumArguments(1, 2, 3) == 6
  && sumArguments(1, 2, initial=10) == 13;
test bool higherOrderFunctions() = apply(increment, 3) == 4
  && (increment o doubleNumber)(3) == 7 && adder(5)(3) == 8;
test bool genericFunctions() = identity([1, 2]) == [1, 2]
  && identity("x") == "x" && boundedIdentity(1r2) == 1r2;
test bool closuresAndScope() {
  int captured = 3;
  int local(int n) = n + captured;
  int (int) f = int (int n) { return local(n); };
  void () action = () { captured += 1; };
  action();
  inferred = f(2);
  return inferred == 6 && captured == 4;
}
test bool globalAssignment() {
  setCounter(3);
  bool ok = globalCounter == 3;
  setCounter(0);
  uninitializedGlobal = 9;
  return ok && uninitializedGlobal == 9;
}
test bool blockExpressions() {
  int x;
  x = { int local = 2; local + 3; };
  int y;
  y = if (x == 5) 10; else 20;
  return x == 5 && y == 10;
}

// Assignable forms and every supported assignment operator.
test bool arithmeticAssignment() {
  int n = 8;
  n += 2;
  n -= 1;
  n *= 2;
  n /= 3;
  return n == 6;
}
test bool collectionAssignment() {
  set[int] s = {1, 2, 3};
  s &= {2, 3};
  list[int] xs = [1, 2];
  xs += [3];
  xs[0] = 9;
  map[str, int] m = ("a": 1);
  m["a"] ?= 99;
  m["b"] ?= 2;
  m["c"] ? 0 += 3;
  return s == {2, 3} && xs == [9, 2, 3]
    && m == ("a": 1, "b": 2, "c": 3);
}
test bool sliceAssignment() {
  list[int] xs = [0, 1, 2, 3, 4];
  xs[1..3] = [8, 9];
  xs[0, 2..5] = [5, 6, 7];
  return xs == [5, 8, 6, 3, 7];
}
test bool destructuringAssignment() {
  int a, b;
  <a, b> = <2, 3>;
  leaf(a) = leaf(7);
  Term t = branch(leaf(a), leaf(b));
  t.left.number += 1;
  tuple[int first, int second] p = <a, b>;
  p.first = 10;
  return a == 7 && b == 3 && t.left.number == 8 && p == <10, 3>;
}

// Statements, backtracking targets, and fixed points.
test bool assertionsAndConditions() {
  assert true;
  assert 2 + 2 == 4 : "Arithmetic failed";
  int n = 0;
  if (true) n = 1;
  if (int x := 3, x > 2) n += x; else n = -1;
  return n == 4;
}
test bool loopsAndLabels() {
  int total = 0;
  outer: for (x <- [1..5]) {
    if (x == 2) continue outer;
    for (y <- [1..5]) {
      if (y == 3) break;
      total += x;
    }
    if (x == 3) break outer;
  }
  int n = 0;
  loop: while (n < 4) {
    n += 1;
    if (n < 4) continue loop;
    break loop;
  }
  do { n -= 1; } while (n > 2);
  return total == 8 && n == 2;
}
test bool failAndBacktracking() {
  int selected = 0;
  choice: if (x <- [1, 2, 3]) {
    if (x < 3) fail choice;
    selected = x;
  }
  int count = 0;
  items: for (x <- [1, 2, 3]) {
    if (x == 2) fail items;
    count += 1;
  }
  return selected == 3 && count == 2;
}
test bool accumulatingStatements() {
  list[int] xs;
  xs = result: for (x <- [1..4]) {
    for (y <- [0]) append result: x + y;
  }
  return xs == [1, 2, 3] && { for (x <- [1, 2]) append x * 2; } == [2, 4];
}
test bool solveFixedPoint() {
  rel[int, int] r = {<1, 2>, <2, 3>, <3, 4>};
  rel[int, int] closure = r;
  solve (closure) closure += closure o r;
  int n = 0;
  solve (n; 5) if (n < 2) n += 1;
  return closure == r+ && n == 2;
}
test bool switchCases() {
  int result = 0;
  switch (leaf(4)) {
    case leaf(0): result = -1;
    case leaf(int n): result = n;
    default: result = -2;
  }
  switch ("other") {
    case "known": result = -3;
    default: result += 1;
  }
  return result == 5;
}
test bool exceptionsAndFinally() {
  int result = 0;
  try { divideChecked(1, 0); }
  catch problem(str message): { if (message == "zero") result = 1; }
  catch: result = -1;
  finally { result += 2; }
  try { throw 7; }
  catch str _: result = -2;
  catch int n: result += n;
  try { throw [1]; } catch: result += 1;
  return result == 11 && divideChecked(7, 2) == 3;
}
test bool runtimeErrors() {
  int caught = 0;
  try { [1][5]; } catch: caught += 1;
  try { 1 / 0; } catch: caught += 1;
  try { assert false : "Expected failure"; } catch: caught += 1;
  return caught == 3;
}

// Visits. Rewrite rules terminate for the fixed-point strategies.
test bool visitDefault() = visit ([1, 2]) { case int n => n + 1 } == [2, 3];
test bool visitTopDown() = top-down visit (branch(leaf(1), empty())) {
  case leaf(int n) => leaf(n + 1)
} == branch(leaf(2), empty());
test bool visitBottomUp() = bottom-up visit (branch(leaf(1), empty())) {
  case leaf(int n) => leaf(n + 1)
} == branch(leaf(2), empty());
test bool visitTopDownBreak() = top-down-break visit (branch(leaf(1), empty())) {
  case branch(Term _, Term _) => leaf(0)
  case leaf(int n) => leaf(n + 1)
} == leaf(0);
test bool visitBottomUpBreak() = bottom-up-break visit (branch(leaf(1), empty())) {
  case leaf(int n) => leaf(n + 1)
  case branch(Term _, Term _) => leaf(0)
} == branch(leaf(2), empty());
test bool visitInnermost() = innermost visit (leaf(3)) {
  case leaf(int n) => leaf(n - 1) when n > 0
} == leaf(0);
test bool visitOutermost() = outermost visit (leaf(3)) {
  case leaf(int n) => leaf(n - 1) when n > 0
} == leaf(0);
test bool visitActions() {
  int total = 0;
  list[int] result = rewrite: visit ([1, 2, 3]) {
    case int n: {
      total += n;
      insert rewrite: n * 2;
    }
  };
  return total == 6 && result == [2, 4, 6];
}

// Type reification needs no library constructors when it reuses its own fields.
test bool reifiedTypes() {
  type[list[int]] t = #list[int];
  return type[list[int]] bound := t
    && type(bound.symbol, bound.definitions) == t && t == #Numbers
    && #Box[int] != #Box[str] && #int (int) != #str (int);
}

test bool inlineParsing() {
  ExerciseExpression expression = [ExerciseExpression] "1 + 2 * 3";
  return expression is add && expression.rhs is multiply
    && "<expression.lhs>" == "1";
}
test bool concreteSyntax() {
  ExerciseExpression firstExpression = (ExerciseExpression) `1`;
  ExerciseExpression expression = (ExerciseExpression) `<ExerciseExpression firstExpression> + 2`;
  return (ExerciseExpression) `<ExerciseExpression lhs> + <ExerciseExpression rhs>` := expression
    && "<lhs>" == "<firstExpression>" && "<rhs>" == "2";
}
test bool concreteRewrite() {
  ExerciseExpression expression = (ExerciseExpression) `1 + 0`;
  ExerciseExpression result = visit (expression) {
    case (ExerciseExpression) `<ExerciseExpression lhs> + 0` => lhs
  };
  return "<result>" == "1";
}
test bool regularSyntaxSymbols() = "<([ExerciseRegulars] "items 1,2; tail").values>" == "1,2"
  && "<[ExerciseRegulars] "items ;">" == "items ;"
  && "<([ExercisePlus] "1 2").values>" == "1 2"
  && "<([ExerciseSeparatedPlus] "1,2").values>" == "1,2"
  && "<[ExerciseAlternative] "acd">" == "acd"
  && "<[ExerciseIntegerSequence] "1 2">" == "1 2";
test bool lexicalSyntaxSymbols() = "<[ExerciseInsensitive] "HeLLo">" == "HeLLo"
  && "<[ExerciseClass] "b">" == "b"
  && "<[ExerciseDifference] "item">" == "item"
  && "<[ExerciseLine] "x">" == "x"
  && "<[ExerciseLineEnd] "x">" == "x"
  && "<[ExerciseColumn] "x">" == "x";

test bool heterogeneousValues() {
  list[value] mixed = [1, "text", true, leaf(2)];
  num promoted = 1r2 + 0.5;
  return mixed[0] == 1 && mixed[1] == "text" && promoted == 1.0
    && [n | int n <- mixed] == [1];
}

test bool escapedIdentifiers() {
  int \if = 3, \with-hyphen = 4;
  return \if + \with-hyphen == 7;
}
test bool grammarLookaround() = "<[ExerciseFollowPair] "ab">" == "ab"
  && "<[ExerciseNotFollowPair] "ac">" == "ac"
  && "<[ExercisePrecedePair] "ab">" == "ab"
  && "<[ExerciseNotPrecedePair] "cb">" == "cb";
test bool grammarRestrictions() {
  int rejected = 0;
  try { [ExerciseNotFollowPair] "ab"; } catch: rejected += 1;
  try { [ExerciseNotPrecedePair] "ab"; } catch: rejected += 1;
  try { [ExerciseName] "if"; } catch: rejected += 1;
  try { [ExerciseClass] "a"; } catch: rejected += 1;
  return rejected == 4 && "<[ExerciseRestricted] "1*2">" == "1*2";
}
test bool grammarAssociativity() {
  ExerciseExpression leftTree = [ExerciseExpression] "1+2+3";
  ExerciseAssociative rightTree = [ExerciseAssociative] "x^x^x";
  int rejected = 0;
  try { [ExerciseAssociative] "x=x=x"; } catch: rejected += 1;
  return leftTree.lhs is add && rightTree is power && rightTree.exponent is power && rejected == 1
    && "<[ExerciseAssociative] "x+x-x">" == "x+x-x";
}
test bool grammarStartAndBracket() = "<[start[ExerciseExpression]] " 1 + 2 ">" == " 1 + 2 "
  && ([ExerciseExpression] "(1+2)*3").lhs is bracketed;

// main is below. Keep one entry for each test function.
int main(list[str] args) {
  assert integerLiterals() : "integerLiterals";
  assert realLiterals() : "realLiterals";
  assert rationalLiterals() : "rationalLiterals";
  assert arithmetic() : "arithmetic";
  assert comparisons() : "comparisons";
  assert booleanOperators() : "booleanOperators";
  assert shortCircuit() : "shortCircuit";
  assert datesAndTimes() : "datesAndTimes";
  assert locations() : "locations";
  assert stringEscapes() : "stringEscapes";
  assert stringMargin() : "stringMargin";
  assert interpolation() : "interpolation";
  assert templateIf() : "templateIf";
  assert templateIfElse() : "templateIfElse";
  assert templateFor() : "templateFor";
  assert templateWhile() : "templateWhile";
  assert templateDoWhile() : "templateDoWhile";
  assert listOperations() : "listOperations";
  assert rangesAndSlices() : "rangesAndSlices";
  assert setOperations() : "setOperations";
  assert mapOperations() : "mapOperations";
  assert tupleOperations() : "tupleOperations";
  assert relationOperations() : "relationOperations";
  assert listRelationOperations() : "listRelationOperations";
  assert nodesAndConstructors() : "nodesAndConstructors";
  assert definedness() : "definedness";
  assert comprehensions() : "comprehensions";
  assert quantifiers() : "quantifiers";
  assert reducers() : "reducers";
  assert nestedGenerators() : "nestedGenerators";
  assert scalarPatterns() : "scalarPatterns";
  assert repeatedPatternVariables() : "repeatedPatternVariables";
  assert listPatterns() : "listPatterns";
  assert suffixPattern() : "suffixPattern";
  assert setPatterns() : "setPatterns";
  assert typedMapPattern() : "typedMapPattern";
  assert constructorPatterns() : "constructorPatterns";
  assert becomesPatterns() : "becomesPatterns";
  assert antiPatterns() : "antiPatterns";
  assert descendantPatterns() : "descendantPatterns";
  assert regularExpressionPatterns() : "regularExpressionPatterns";
  assert regularExpressionEnumeration() : "regularExpressionEnumeration";
  assert listPatternBacktracking() : "listPatternBacktracking";
  assert functionDispatch() : "functionDispatch";
  assert functionArguments() : "functionArguments";
  assert higherOrderFunctions() : "higherOrderFunctions";
  assert genericFunctions() : "genericFunctions";
  assert closuresAndScope() : "closuresAndScope";
  assert globalAssignment() : "globalAssignment";
  assert blockExpressions() : "blockExpressions";
  assert arithmeticAssignment() : "arithmeticAssignment";
  assert collectionAssignment() : "collectionAssignment";
  assert sliceAssignment() : "sliceAssignment";
  assert destructuringAssignment() : "destructuringAssignment";
  assert assertionsAndConditions() : "assertionsAndConditions";
  assert loopsAndLabels() : "loopsAndLabels";
  assert failAndBacktracking() : "failAndBacktracking";
  assert accumulatingStatements() : "accumulatingStatements";
  assert solveFixedPoint() : "solveFixedPoint";
  assert switchCases() : "switchCases";
  assert exceptionsAndFinally() : "exceptionsAndFinally";
  assert runtimeErrors() : "runtimeErrors";
  assert visitDefault() : "visitDefault";
  assert visitTopDown() : "visitTopDown";
  assert visitBottomUp() : "visitBottomUp";
  assert visitTopDownBreak() : "visitTopDownBreak";
  assert visitBottomUpBreak() : "visitBottomUpBreak";
  assert visitInnermost() : "visitInnermost";
  assert visitOutermost() : "visitOutermost";
  assert visitActions() : "visitActions";
  assert reifiedTypes() : "reifiedTypes";
  assert inlineParsing() : "inlineParsing";
  assert concreteSyntax() : "concreteSyntax";
  assert concreteRewrite() : "concreteRewrite";
  assert regularSyntaxSymbols() : "regularSyntaxSymbols";
  assert lexicalSyntaxSymbols() : "lexicalSyntaxSymbols";
  assert heterogeneousValues() : "heterogeneousValues";
  assert escapedIdentifiers() : "escapedIdentifiers";
  assert grammarLookaround() : "grammarLookaround";
  assert grammarRestrictions() : "grammarRestrictions";
  assert grammarAssociativity() : "grammarAssociativity";
  assert grammarStartAndBracket() : "grammarStartAndBracket";
  return 0;
}
