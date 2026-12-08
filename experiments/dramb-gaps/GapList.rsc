module GapList

// DA-29: concrete list holes between elements, margins in fragments,
// and syntax type parameters in formals (lang::rascal::format::Rascal, lang::box::util::Tree2Box).
import ParseTree;
import GapReader;

lexical GlId = [a-z]+;
layout GlL = [\ \n]*;
syntax GlA = GlId;
syntax GlAs = GlA* items;
syntax GlBars = {GlA "|"}+ items;
syntax GlArg[&T] = GlId name "=" &T e;
syntax GlCall = GlId f "(" {GlArg[GlA] ","}+ args ")";
lexical GlLeaf = [0-9]+;
syntax GlPri = GlPri "*" GlPri > GlPri "+" GlPri | GlLeaf;
syntax GlTop = GlPri p;

int glStar(&T* lst) = 1;
int glPlus(&T+ lst) = 2;
int glArgs({GlArg[&T] ","}+ args) = 3;

GlAs glAs(str s) = parse(#GlAs, s);
GlBars glBars(str s) = parse(#GlBars, s);

str glRest(GlAs t) = "<rest>" when (GlAs) `<GlA _> <GlA* rest>` := t;
default str glRest(GlAs _) = "none";

str glInit(GlAs t) = "<pre>|<z>" when (GlAs) `<GlA* pre> <GlA z>` := t;
default str glInit(GlAs _) = "none";

list[str] glSplits(GlAs t) = ["<pre>/<z>/<post>" | (GlAs) `<GlA* pre> <GlA z> <GlA* post>` := t];

str glBar(GlBars t) = "<a>;<vs>" when (GlBars) `<GlA a> | <{GlA "|"}+ vs>` := t;
default str glBar(GlBars _) = "none";

int glBarCount(GlBars t) = size([v | (GlBars) `<GlA _> | <{GlA "|"}+ vs>` := t, GlA v <- vs]);

bool glMargin(GlAs t) = (GlAs) `<GlA a>
                               '<GlA b>` := t;


// Box.rsc declares both the constructor NULL() and the function Box NULL() = U([]).
data GlD = glN() | glM(list[GlD] ds);
GlD glN() = glM([]);
GlD glDirect() = glN();

// HiFiLayoutDiff.layoutDiff asserts original := formatted. AbstractAppl.match ignores layout and literals.
bool glMatchLayout() { GlAs a = glAs("x y"); return a := glAs("x   y"); }
bool glMatchDiffers() { GlAs a = glAs("x y"); return a := glAs("x z"); }
bool glEqualLayout() = glAs("x y") == glAs("x   y");

// salix::util::SaveLoad (File > Save...) writes the model with IO::iprintToString.
data GlP = glP(list[int] xs, int n, str s = "x") | glQ();

// Dr Ambiguity saves a Model with a type[Tree] field and reads it back with readTextValueString.
data GlR = glR(type[Tree] g, int n);
GlR glReified() = glR(#GlAs, 1);

// Dr Ambiguity loads a Model in SaveLoad and reads its keyword defaults in DrAmbiguity.
data GlK = glK(int n, str label = "n<n>");
str glKwRead() = glReadBack(#GlK, "glK(3)").label;
str glKwSet() = glReadBack(#GlK, "glK(3,label=\"x\")").label;

// TypeReifier adds only the rules that a nonterminal reaches, and only through `prod` rules.
data GlS = glS(GlAs a);
list[str] glDefNames(type[value] t) = sort([ s.name | Symbol s <- t.definitions, s has name ]);
