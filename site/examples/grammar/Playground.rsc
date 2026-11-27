module Playground

// Convert a parse tree to the JSON node format of the grammar playground.
// The page adds the import of the grammar module and the `run` function.
// `run` prints {"tree": node, "tokens": [[offset, length, category], ...]}.
import ParseTree;
import List;
import String;
import IO;
import PlaygroundTokens;

void show(Tree t) { println("{\"tree\":<json(t)>,\"tokens\":<tokens(t, false)>}"); }

str symbol(label(_, Symbol s)) = symbol(s);
str symbol(sort(str n)) = n;
str symbol(lex(str n)) = n;
str symbol(keywords(str n)) = n;
str symbol(layouts(str n)) = n;
str symbol(\start(Symbol s)) = "start[<symbol(s)>]";
str symbol(lit(str s)) = quote(s);
str symbol(cilit(str s)) = "\'<s>\'";
str symbol(\parameterized-sort(str n, list[Symbol] ps)) = "<n>[<intercalate(", ", [symbol(p) | p <- ps])>]";
str symbol(\parameterized-lex(str n, list[Symbol] ps)) = "<n>[<intercalate(", ", [symbol(p) | p <- ps])>]";
str symbol(opt(Symbol s)) = "<symbol(s)>?";
str symbol(iter(Symbol s)) = "<symbol(s)>+";
str symbol(\iter-star(Symbol s)) = "<symbol(s)>*";
str symbol(\iter-seps(Symbol s, list[Symbol] seps)) = separated(s, seps, "+");
str symbol(\iter-star-seps(Symbol s, list[Symbol] seps)) = separated(s, seps, "*");
str symbol(alt(set[Symbol] as)) = "(<intercalate(" | ", [symbol(a) | a <- as])>)";
str symbol(seq(list[Symbol] ss)) = "(<intercalate(" ", [symbol(s) | s <- ss])>)";
str symbol(conditional(Symbol s, _)) = symbol(s);
default str symbol(Symbol s) = "<s>";

// The parser inserts layout separators into context-free lists. Show the list as the user wrote it.
str separated(Symbol s, list[Symbol] seps, str repeat) {
  visible = [symbol(x) | x <- seps, !(x is layouts)];
  return visible == [] ? "<symbol(s)><repeat>" : "{<symbol(s)> <intercalate(" ", visible)>}<repeat>";
}

str position(Tree t) = (t.src?) ? ",\"at\":[<t.src.offset>,<t.src.length>]" : "";

str children(list[Tree] args) = intercalate(",", [json(a) | a <- args]);
str children(list[Symbol] symbols, list[Tree] args)
  = intercalate(",", [field(symbols[i], json(args[i])) | i <- index(args)]);

// Add the field name of a labeled production symbol to the JSON object of its child.
str field(label(str name, _), str object) = "{\"field\":<quote(name)>,<object[1..]>";
default str field(Symbol _, str object) = object;

str json(t:appl(prod(layouts(_), _, _), _)) = "{\"kind\":\"layout\",\"text\":<quote("<t>")><position(t)>}";
str json(t:appl(prod(lit(str s), _, _), _)) = "{\"kind\":\"literal\",\"text\":<quote(s)><position(t)>}";
str json(t:appl(prod(cilit(_), _, _), _)) = "{\"kind\":\"literal\",\"text\":<quote("<t>")><position(t)>}";
str json(t:appl(prod(Symbol s, _, _), _)) = "{\"kind\":\"lexical\",\"sort\":<quote(symbol(s))>,\"text\":<quote("<t>")><position(t)>}"
  when isLexical(s), !(/amb(_) := t);
str json(t:appl(prod(label(str l, Symbol s), list[Symbol] symbols, _), list[Tree] args))
  = "{\"kind\":\"node\",\"sort\":<quote(symbol(s))>,\"label\":<quote(l)><position(t)>,\"children\":[<children(symbols, args)>]}";
str json(t:appl(prod(Symbol s, list[Symbol] symbols, _), list[Tree] args))
  = "{\"kind\":\"node\",\"sort\":<quote(symbol(s))><position(t)>,\"children\":[<children(symbols, args)>]}";
str json(t:appl(regular(Symbol s), list[Tree] args))
  = "{\"kind\":\"list\",\"sort\":<quote(symbol(s))><position(t)>,\"children\":[<children(args)>]}";
str json(char(int c)) = "{\"kind\":\"char\",\"text\":<quote(stringChar(c))>}";
// An ambiguity cluster. The alternatives of a list cluster have no src.
str json(t:amb(set[Tree] alts))
  = "{\"kind\":\"amb\",\"sort\":<quote(symbol(treeSymbol(t)))><position(t)>,\"children\":[<intercalate(",", [json(a) | a <- alts])>]}";
default str json(Tree t) = "{\"kind\":\"other\",\"text\":<quote("<t>")>}";

Symbol treeSymbol(appl(prod(Symbol s, _, _), _)) = s;
Symbol treeSymbol(appl(regular(Symbol s), _)) = s;
Symbol treeSymbol(amb(set[Tree] alts)) { for (a <- alts) return treeSymbol(a); return \empty(); }
default Symbol treeSymbol(Tree _) = \empty();

bool isLexical(label(_, Symbol s)) = isLexical(s);
bool isLexical(conditional(Symbol s, _)) = isLexical(s);
bool isLexical(lex(_)) = true;
bool isLexical(\parameterized-lex(_, _)) = true;
bool isLexical(keywords(_)) = true;
default bool isLexical(Symbol _) = false;
