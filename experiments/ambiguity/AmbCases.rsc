module AmbCases
import ParseTree;
import Exception;
import Set;
import List;
import util::Math;

layout Spaces = [\ ]* !>> [\ ];
lexical Num = [0-9]+ !>> [0-9];
start syntax E = N: Num | M: E "-" E;
syntax P = "x" E;
syntax L = A* items;
syntax A = single: "a" | pair: "a" "a";
lexical Id = [a-z]+;
syntax S = Id Id;

int depth(appl(_, list[Tree] args)) = (0 | max(it, depth(a)) | a <- args);
int depth(amb(set[Tree] alts)) = (1 | max(it, 1 + depth(a)) | a <- alts);
default int depth(Tree _) = 0;
int clusters(Tree t) = size([a | /a:amb(_) := t]);
str top(appl(prod(label(str l, _), _, _), _)) = l;
default str top(Tree _) = "?";
tuple[int,int,int,int] where(loc l) = <l.offset, l.length, l.begin.column, l.end.column>;
// A deterministic text form: labels, list markers, sorted cluster alternatives. Layout and literals are omitted.
str shape(appl(prod(label(str l, _), _, _), list[Tree] args)) = "<l>(<shapes(args)>)";
str shape(appl(regular(_), list[Tree] args)) = "[<shapes(args)>]";
str shape(appl(prod(layouts(_), _, _), _)) = "";
str shape(appl(prod(lit(_), _, _), _)) = "";
str shape(t:appl(prod(lex(_), _, _), _)) = "<t>";
str shape(appl(prod(_, _, _), list[Tree] args)) = shapes(args);
str shape(amb(set[Tree] alts)) = "amb{<intercalate(" | ", sort([shape(a) | a <- alts]))>}";
default str shape(Tree _) = "";
str shapes(list[Tree] args) = intercalate(",", [s | a <- args, s := shape(a), s != ""]);

// Top-level cluster.
int topAlternatives() { if (amb(alts) := parse(#E, "1-2-3", allowAmbiguity=true)) return size(alts); return 0; }
set[str] topLabels() { if (amb(alts) := parse(#E, "1-2-3", allowAmbiguity=true)) return {top(a) | a <- alts}; return {}; }
str yieldKept() = "<parse(#E, "1-2-3", allowAmbiguity=true)>";
tuple[int,int,int,int] ambSource() = where(parse(#E, "1-2-3", allowAmbiguity=true).src);
bool sharedSource() { if (t:amb(alts) := parse(#E, "1-2-3", allowAmbiguity=true)) return {a.src | a <- alts} == {t.src}; return false; }
bool unambiguousSame() = parse(#E, "1-2", allowAmbiguity=true) == parse(#E, "1-2");
bool deepMatch() = /amb(_) := parse(#E, "1-2-3", allowAmbiguity=true);

// Nested clusters and maxAmbDepth.
int depthFour() = depth(parse(#E, "1-2-3-4", allowAmbiguity=true));
int clustersFour() = clusters(parse(#E, "1-2-3-4", allowAmbiguity=true));
int depthFiveDefault() = depth(parse(#E, "1-2-3-4-5", allowAmbiguity=true));
int depthFiveOne() = depth(parse(#E, "1-2-3-4-5", allowAmbiguity=true, maxAmbDepth=1));
int depthFiveZero() = depth(parse(#E, "1-2-3-4-5", allowAmbiguity=true, maxAmbDepth=0));
int depthFiveUnlimited() = depth(parse(#E, "1-2-3-4-5", allowAmbiguity=true, maxAmbDepth=-1));
int topFiveUnlimited() { if (amb(alts) := parse(#E, "1-2-3-4-5", allowAmbiguity=true, maxAmbDepth=-1)) return size(alts); return 0; }
str yieldFiveZero() = "<parse(#E, "1-2-3-4-5", allowAmbiguity=true, maxAmbDepth=0)>";

// Clusters below the root, in lists, and between lexical words.
tuple[int,int,int,int] nestedSource() { if (/t:amb(_) := parse(#P, "x 1-2-3", allowAmbiguity=true)) return where(t.src); return <-1,-1,-1,-1>; }
int listAlternatives() { if (appl(_, [amb(alts)]) := parse(#L, "aaa", allowAmbiguity=true)) return size(alts); return 0; }
bool listAlternativesAreLists() { if (appl(_, [amb(alts)]) := parse(#L, "aaa", allowAmbiguity=true)) return all(a <- alts, appl(regular(_), _) := a); return false; }
str listShape() = shape(parse(#L, "aaa", allowAmbiguity=true));
str listShapeFour() = shape(parse(#L, "aaaa", allowAmbiguity=true));
str fourShape() = shape(parse(#E, "1-2-3-4", allowAmbiguity=true));
str threeShape() = shape(parse(#E, "1-2-3", allowAmbiguity=true));
list[str] wordSplits() { if (amb(alts) := parse(#S, "abc", allowAmbiguity=true)) return sort(["<a.args[0]>|<a.args[2]>" | a <- alts]); return []; }
int startChild() { if (appl(_, [_, amb(alts), _]) := parse(#start[E], " 1-2-3 ", allowAmbiguity=true)) return size(alts); return 0; }

// The exception without allowAmbiguity.
tuple[tuple[int,int,int,int], str, str] thrownTop() { try parse(#E, "1-2-3"); catch Ambiguity(loc l, str n, str s): return <where(l), n, s>; return <<-1,-1,-1,-1>, "", "">; }
tuple[tuple[int,int,int,int], str, str] thrownNested() { try parse(#P, "x 1-2-3"); catch Ambiguity(loc l, str n, str s): return <where(l), n, s>; return <<-1,-1,-1,-1>, "", "">; }
str thrownOrigin() { try parse(#E, "1-2-3", |file:///tmp/input.txt|); catch Ambiguity(loc l, _, _): return l.uri; return ""; }
tuple[str, str, str] thrownList() { try parse(#L, "aaa"); catch Ambiguity(loc l, str n, str s): return <"<l>", n, s>; return <"", "", "">; }
tuple[str, str, str] thrownWords() { try parse(#S, "abc"); catch Ambiguity(loc l, str n, str s): return <"<l>", n, s>; return <"", "", "">; }
tuple[str, str] thrownStart() { try parse(#start[E], " 1-2-3 "); catch Ambiguity(loc l, str n, _): return <"<l>", n>; return <"", "">; }
tuple[bool, set[bool]] listSources() { if (appl(_, [t:amb(alts)]) := parse(#L, "aaa", allowAmbiguity=true)) return <t.src?, {a.src? | a <- alts}>; return <false, {}>; }
tuple[int,int,int,int] listSource() { if (appl(_, [t:amb(_)]) := parse(#L, "aaa", allowAmbiguity=true)) return where(t.src); return <-1,-1,-1,-1>; }
set[bool] subListSources() { if (appl(_, [amb(alts)]) := parse(#L, "aaa", allowAmbiguity=true)) return {s.src? | a <- alts, s:amb(_) <- a.args} + {x.src? | a <- alts, amb(subs) <- a.args, x <- subs}; return {}; }
bool listProductions() { if (appl(_, [amb(alts)]) := parse(#L, "aaa", allowAmbiguity=true)) return {a.prod | a <- alts} == {regular(\iter-star-seps(sort("A"),[layouts("Spaces")]))}; return false; }
bool subListProductions() { if (appl(_, [amb(alts)]) := parse(#L, "aaa", allowAmbiguity=true)) return {x.prod | a <- alts, amb(subs) <- a.args, x <- subs} == {regular(\iter-star-seps(sort("A"),[layouts("Spaces")]))}; return false; }
bool plainListProduction() = parse(#L, "a").args[0].prod == regular(\iter-star-seps(sort("A"),[layouts("Spaces")]));
bool emptyListProduction() = parse(#L, "").args[0].prod == regular(\iter-star-seps(sort("A"),[layouts("Spaces")]));
int inlineAlternatives() { if (amb(alts) := [E] "1-2-3") return size(alts); return 0; }
int inlineDepth() = depth([E] "1-2-3-4-5");
bool explicitFalse() { try parse(#E, "1-2-3", allowAmbiguity=false); catch Ambiguity(_, _, _): return true; return false; }
bool unusedOptions() = parse(#E, "1-2", hasSideEffects=false, allowRecovery=false, filters={}) == parse(#E, "1-2");
