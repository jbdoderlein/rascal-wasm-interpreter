module PlaygroundTokens

// Compute highlighting categories of a parse tree.
// The rules follow SemanticTokenizer.java in rascal-lsp at revision 90af8b8e9:
// - A production tag @category sets the category of its tree.
// - A tree without its own category inherits the category of its parent.
// - A literal with only identifier characters or "-" is a keyword when no parent category applies.
// - For Rascal modules, labeled Literal productions get number, string, or regexp categories.
import ParseTree;
import List;
import String;

alias Token = tuple[int offset, int length, str category];

str quote(str s) = "\"" + escape(s, ("\"": "\\\"", "\\": "\\\\", "\n": "\\n", "\t": "\\t", "\r": "\\r")) + "\"";

// Return a JSON array of [offset, length, category] items. Offsets and lengths count code points.
// An inner item takes precedence over an outer item that contains it.
str tokens(Tree t, bool rascal) {
  items = [item(token) | token <- walk(t, 0, false, rascal)[1]];
  return "[" + intercalate(",", items) + "]";
}

str item(Token token) = "[<token.offset>,<token.length>,<quote(token.category)>]";

tuple[int, list[Token]] walk(appl(Production p, list[Tree] args), int offset, bool inherited, bool rascal) {
  str own = category(p, rascal);
  if (own == "" && !inherited && isKeyword(p)) own = "keyword";
  int cursor = offset;
  list[Token] inner = [];
  if (p is prod && (lit(_) := p.def || cilit(_) := p.def)) {
    cursor += size(args);
  } else {
    for (Tree a <- args) {
      if (char(_) := a) {
        cursor += 1;
      } else {
        sub = walk(a, cursor, inherited || own != "", rascal);
        cursor = sub[0];
        inner += sub[1];
      }
    }
  }
  return <cursor, own == "" ? inner : [<offset, cursor - offset, own>] + inner>;
}
tuple[int, list[Token]] walk(char(_), int offset, bool _, bool _) = <offset + 1, []>;
// SemanticTokenizer.collectAmb colors the first alternative with the parent category.
tuple[int, list[Token]] walk(amb(set[Tree] alts), int offset, bool inherited, bool rascal) {
  for (a <- alts) return walk(a, offset, inherited, rascal);
  return <offset, []>;
}
default tuple[int, list[Token]] walk(Tree t, int offset, bool _, bool _) = <offset + size("<t>"), []>;

str category(Production p, bool rascal) {
  if (rascal && prod(label(str l, sort("Literal")), _, _) := p) {
    if (l in {"integer", "real", "rational"}) return "number";
    if (l == "location") return "string";
    if (l == "regExp") return "regexp";
  }
  if (prod(_, _, set[Attr] attrs) := p) {
    for (\tag("category"(str c)) <- attrs) return c;
  }
  return "";
}

bool isKeyword(prod(lit(str s), _, _)) = /^[A-Za-z0-9_$\-]+$/ := s;
bool isKeyword(prod(cilit(str s), _, _)) = /^[A-Za-z0-9_$\-]+$/ := s;
default bool isKeyword(Production _) = false;
