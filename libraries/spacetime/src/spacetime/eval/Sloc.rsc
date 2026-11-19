module spacetime::eval::Sloc

import lang::rascal::\syntax::Rascal;
import ParseTree;
import IO;
import List;
import Map;
import Set;
import String;
import util::Math;

loc root = |project://spacetime/src/main/rascal/spacetime/|;
loc here = root + "eval/";

str debugFile = ""; // set by main: print the <header> lines of this file

set[str] docTags = {"synopsis", "description", "doc", "examples", "benefits", "pitfalls",
                    "license", "contributor", "author", "deprecated"};

map[str, tuple[str paper, str origin]] paperFields = (
  "safePoint":    <"safe", "Live">,
  "migrateModel": <"migrate", "Live">,
  "nesting":      <"nesting", "Omni">,
  "compareView":  <"compareView", "Expl">,
  "migrateMsg":   <"migrateAction", "join">,
  "align":        <"align", "join">
);
list[str] fieldOrder = ["safePoint", "migrateModel", "nesting", "compareView", "migrateMsg", "align"];
list[str] dslParts = ["syntax", "model", "init", "update", "view", "check", "glue", "header"];

// Categories that are not counted in any total: meta-level apps and tests
set[str] notCounted = {"meta-glue", "test"};
// What the engineer writes for Spacetime on top of the DSL: the contract (Env.rsc)
set[str] contractParts = {"contract", "contract-glue", "other-field"};

alias Decl = tuple[str name, set[int] lines];
// variant: both, plain (only without Spacetime), st (only with Spacetime); see inferVariant
alias Row = tuple[str dsl, str file, str variant, str decl, str category, str field, str origin, int sloc, str note];

// ---------------------------------------------------------------- CSV input

list[list[str]] readCsv(loc f) {
  list[list[str]] rows = [];
  for (str l <- readFileLines(f)[1..]) {           // skip the header line
    if (trim(l) == "" || startsWith(trim(l), "#")) continue;
    rows += [[ trim(c) | str c <- splitCsv(l) ]];
  }
  return rows;
}

@synopsis{Split one CSV line; a field may be quoted ("a, b").}
list[str] splitCsv(str l) {
  list[str] out = [];
  str cur = "";
  bool quoted = false;
  for (int i <- [0..size(l)]) {
    str ch = l[i];
    if (ch == "\"") quoted = !quoted;
    else if (ch == "," && !quoted) { out += [cur]; cur = ""; }
    else cur += ch;
  }
  return out + [cur];
}

str csvField(str s) = /[,\"\n]/ := s ? "\"<replaceAll(s, "\"", "\"\"")>\"" : s;

// ---------------------------------------------------------------- code lines

alias Span = tuple[int from, int to]; // character offsets, [from, to)

@synopsis{The lines (1-based) of `text` with code outside the spans `comments`.}
set[int] codeLines(str text, list[Span] comments) {
  set[int] result = {};
  int offset = 0;
  int n = 1;
  for (str line <- split("\n", text + "\n")) {
    int from = offset;
    int to = offset + size(line);
    str rest = line;
    // blank out the parts of this line that are comments
    for (<int cf, int ct> <- comments, cf < to, ct > from) {
      int a = max(cf, from) - from;
      int b = min(ct, to) - from;
      rest = rest[..a] + left("", b - a) + rest[b..];
    }
    if (trim(rest) != "") result += {n};
    offset = to + 1;
    n += 1;
  }
  return result;
}

set[int] linesOf(loc l) = { i | int i <- [l.begin.line .. l.end.line + 1] };

str declName(str s) = replaceAll(s, "\\", "");

@synopsis{The declarations of a Rascal module, with their code lines.}
list[Decl] rascalDecls(loc file, bool countDocTags) {
  str text = readFile(file);
  start[Module] tree = parse(#start[Module], text, file);
  // generic match on the parse tree, so that it also finds the comments in the layout
  // between declarations (a concrete `/Comment c` does not)
  list[Span] comments = [ <c.src.offset, c.src.offset + c.src.length>
                        | /Tree c:appl(prod(lex("Comment"), _, _), _) := tree ];
  if (!countDocTags) {
    comments += [ <t.src.offset, t.src.offset + t.src.length> | /Tag t := tree, "<t.name>" in docTags ];
  }
  set[int] code = codeLines(text, comments);

  list[tuple[str, loc]] parts = [];
  Module m = tree.top;
  for (Import i <- m.header.imports, i is \syntax) {
    parts += [<declName("<i.\syntax.defined>"), i.src>];
  }
  for (Toplevel t <- m.body.toplevels) {
    Declaration d = t.declaration;
    str name;
    if (d is function) name = "<d.functionDeclaration.signature.name>";
    else if (d is variable) name = intercalate(",", [ "<v.name>" | Variable v <- d.variables ]);
    else if (d is \alias || d is \data || d is dataAbstract) name = "<d.user.name>";
    else name = "<d.name>";
    parts += [<declName(name), t.src>];
  }

  // a line goes to the first declaration that covers it, the rest of the header to <header>
  map[str, set[int]] byName = ();
  list[str] order = [];
  set[int] taken = {};
  for (<str name, loc l> <- parts) {
    set[int] ls = (linesOf(l) & code) - taken;
    taken += ls;
    if (name notin byName) { byName[name] = {}; order += [name]; }
    byName[name] += ls;
  }
  set[int] rest = code - taken;
  if (rest != {}) {
    if (file.file == debugFile) println("<file>: \<header\> lines <sort(toList(rest))>");
    byName["\<header\>"] = rest; // module line, imports and comments-free leftovers
    order = ["\<header\>"] + order;
  }
  return [ <n, byName[n]> | str n <- order ];
}

@synopsis{A file that is not Rascal: one declaration, comments by its extension.}
list[Decl] otherDecls(loc file) {
  str text = readFile(file);
  list[Span] comments = file.extension == "py" ? pyComments(text) : cComments(text, file.extension == "js");
  return [<"\<file\>", codeLines(text, comments)>];
}

@synopsis{`/* ... */` and, for js, `//` comments, outside string literals.}
list[Span] cComments(str text, bool lineComments) {
  list[Span] out = [];
  int i = 0;
  int n = size(text);
  str quote = "";
  while (i < n) {
    str ch = text[i];
    if (quote != "") {
      if (ch == "\\") { i += 2; continue; }
      if (ch == quote) quote = "";
      i += 1;
    } else if (ch == "\"" || ch == "\'" || ch == "`") {
      quote = ch; i += 1;
    } else if (text[i..i+2] == "/*") {
      int e = findFirst(text[i+2..], "*/");
      int to = e < 0 ? n : i + 2 + e + 2;
      out += [<i, to>]; i = to;
    } else if (lineComments && text[i..i+2] == "//") {
      int e = findFirst(text[i..], "\n");
      int to = e < 0 ? n : i + e;
      out += [<i, to>]; i = to;
    } else {
      i += 1;
    }
  }
  return out;
}

@synopsis{`#` comments of Python, outside string literals.}
list[Span] pyComments(str text) {
  list[Span] out = [];
  int i = 0;
  int n = size(text);
  str quote = "";
  while (i < n) {
    str ch = text[i];
    if (quote != "") {
      if (ch == "\\") { i += 2; continue; }
      if (text[i..i+size(quote)] == quote) { i += size(quote); quote = ""; continue; }
      i += 1;
    } else if (text[i..i+3] == "\"\"\"" || text[i..i+3] == "\'\'\'") {
      quote = text[i..i+3]; i += 3;
    } else if (ch == "\"" || ch == "\'") {
      quote = ch; i += 1;
    } else if (ch == "#") {
      int e = findFirst(text[i..], "\n");
      int to = e < 0 ? n : i + e;
      out += [<i, to>]; i = to;
    } else {
      i += 1;
    }
  }
  return out;
}

// ---------------------------------------------------------------- count

@synopsis{Which version of the DSL a file is part of, from its name (sloc/files.csv can override it).}
@description{
  `PlainX.rsc` is the twin, without holes, of `X.rsc`: the first is only in the DSL
  without Spacetime, the second only in the DSL with Spacetime. `*Env.rsc` is the
  contract, only with Spacetime. Any other file is in both.
}
str inferVariant(str file) {
  loc f = root + file;
  if (startsWith(f.file, "Plain")) return "plain";
  if (endsWith(f.file, "Env.rsc") || exists(f.parent + "Plain<f.file>")) return "st";
  return "both";
}

list[Row] count(bool countDocTags) {
  list[list[str]] files = readCsv(here + "sloc/files.csv");
  map[tuple[str, str], list[str]] mapping = ();
  for ([str file, str decl, str category, str field, *str rest] <- readCsv(here + "sloc/mapping.csv")) {
    mapping[<file, decl>] = [category, field, rest == [] ? "" : intercalate(",", rest)];
  }

  map[str, list[Decl]] cache = ();
  list[Row] rows = [];
  for ([str dsl, str file, *str rest] <- files) {
    str variant = rest == [] || rest[0] == "" ? inferVariant(file) : rest[0];
    if (file notin cache) {
      loc f = root + file;
      cache[file] = f.extension == "rsc" ? rascalDecls(f, countDocTags) : otherDecls(f);
    }
    for (<str name, set[int] lines> <- cache[file]) {
      list[str] m = ["unmapped", "", ""];
      if (<file, name> in mapping) m = mapping[<file, name>];
      else if (<file, "*"> in mapping) m = mapping[<file, "*">];
      str field = m[1];
      str origin = field in paperFields ? paperFields[field].origin : "";
      rows += [<dsl, file, variant, name, m[0], field, origin, size(lines), m[2]>];
    }
  }
  // mapping lines that match no declaration: probably a renamed function
  set[tuple[str, str]] seen = { <r.file, r.decl> | Row r <- rows };
  for (<str file, str decl> <- mapping, decl != "*", <file, decl> notin seen) {
    println("warning: mapping.csv names <file>,<decl>, which is not a declaration");
  }
  return rows;
}

void writeRows(loc out, str commit, list[Row] rows) {
  list[str] ls = ["commit,dsl,file,variant,declaration,category,field,origin,sloc,note"];
  for (Row r <- rows) {
    ls += [intercalate(",", [ csvField(s) | str s <- [commit, r.dsl, r.file, r.variant, r.decl, r.category, r.field, r.origin, "<r.sloc>", r.note] ])];
  }
  writeFile(out, intercalate("\n", ls) + "\n");
}

// ---------------------------------------------------------------- summary tables

int total(list[Row] rows) = (0 | it + r.sloc | Row r <- rows);

str table(list[str] header, list[list[str]] body) {
  list[list[str]] allRows = [header] + body;
  list[int] w = [ max([ size(row[i]) | list[str] row <- allRows ]) | int i <- index(header) ];
  // numbers to the right, text to the left
  set[int] text = { i | int i <- index(header), any(list[str] row <- body, /^-?[0-9]+$/ !:= row[i]) };
  str fmt(list[str] row) = intercalate("  ", [ i in text ? left(row[i], w[i]) : right(row[i], w[i]) | int i <- index(row) ]);
  return intercalate("\n", [fmt(header), intercalate("  ", [ left("", x, "-") | int x <- w ])] + [ fmt(r) | r <- body ]) + "\n";
}

str summary(str commit, list[Row] rows) {
  list[Row] everything = rows;
  list[str] dsls = dup([ r.dsl | Row r <- rows, r.dsl != "framework", r.dsl != "meta" ]);
  list[Row] counted = [ r | Row r <- rows, r.category notin notCounted ];
  list[Row] withoutST = [ r | Row r <- counted, r.variant != "st" ];   // the DSL without Spacetime
  list[Row] withST = [ r | Row r <- counted, r.variant != "plain" ];   // the DSL with Spacetime
  str s = "RQ3 SLOC summary, commit <commit>\n\n";

  // Overview: the framework reused by all, each DSL without and with Spacetime
  int fwTotal = total([ r | r <- counted, r.dsl == "framework" ]);
  s += "Overview\n";
  s += "  Spacetime common part (framework, reused by every DSL, without meta-DSL): <fwTotal>\n";
  s += "  without Spacetime: grammar + semantics, with plain values (Plain*.rsc where the DSL uses holes)\n";
  s += "  with Spacetime:    grammar + semantics, with holes where the DSL uses them + contract (Env.rsc)\n";
  s += "  added = with - without = contract + semantics change (holes, adoption; negative: holes save code)\n";
  list[list[str]] ov = [];
  for (str d <- dsls) {
    int wo = total([ r | r <- withoutST, r.dsl == d ]);
    int wi = total([ r | r <- withST, r.dsl == d ]);
    int contract = total([ r | r <- withST, r.dsl == d, r.category in contractParts ]);
    str holes = any(r <- withoutST, r.dsl == d, r.variant == "plain") ? "yes" : "no";
    ov += [[d, holes, "<wo>", "<wi>", "<wi - wo>", "<wo == 0 ? 0 : round(100.0 * (wi - wo) / wo)>%",
            "<contract>", "<wi - wo - contract>"]];
  }
  s += table(["dsl", "holes", "without Spacetime", "with Spacetime", "added", "added / without",
              "contract", "semantics change"], ov);

  s += "\nC0: SLOC of each DSL without Spacetime, by part\n";
  s += table(["dsl"] + dslParts + ["total"],
    [ [d] + [ "<total([ r | r <- withoutST, r.dsl == d, r.category == p ])>" | p <- dslParts ]
          + ["<total([ r | r <- withoutST, r.dsl == d ])>"] | d <- dsls ]);

  // The other tables are about the DSL with Spacetime
  rows = withST;

  s += "\nC1: SLOC of each DSL with Spacetime, by part (without the contract and adoption)\n";
  s += table(["dsl"] + dslParts + ["total"],
    [ [d] + [ "<total([ r | r <- rows, r.dsl == d, r.category == p ])>" | p <- dslParts ]
          + ["<total([ r | r <- rows, r.dsl == d, r.category in dslParts ])>"] | d <- dsls ]);

  s += "\nC2: SLOC of each contract field (0: the default)\n";
  s += table(["dsl"] + [ paperFields[f].paper | f <- fieldOrder ] + ["contract-glue", "other-field"],
    [ [d] + [ "<total([ r | r <- rows, r.dsl == d, r.category == "contract", r.field == f ])>" | f <- fieldOrder ]
          + [ "<total([ r | r <- rows, r.dsl == d, r.category == c ])>" | c <- ["contract-glue", "other-field"] ] | d <- dsls ]);

  s += "\nC3: SLOC of adoption (holes, validity checks, typeCheck)\n";
  s += table(["dsl", "adoption", "of which"],
    [ [d, "<total([ r | r <- rows, r.dsl == d, r.category == "adoption" ])>",
       intercalate(" ", [ "<r.decl>:<r.sloc>" | r <- rows, r.dsl == d, r.category == "adoption", r.sloc > 0 ])] | d <- dsls ]);

  if ("QL" in dsls && "small-step QL" in dsls) {
    s += "\nC4: small-step QL minus QL\n";
    list[str] cats = dslParts + [ paperFields[f].paper | f <- fieldOrder ];
    int part(str d, str c) = c in dslParts
      ? total([ r | r <- rows, r.dsl == d, r.category == c ])
      : total([ r | r <- rows, r.dsl == d, r.category == "contract", r.field in paperFields, paperFields[r.field].paper == c ]);
    s += table(["what"] + cats, [["delta"] + [ "<part("small-step QL", c) - part("QL", c)>" | c <- cats ]]);
  }

  s += "\nC5: C2 grouped by origin\n";
  list[str] origins = ["Live", "Omni", "Expl", "join"];
  s += table(["dsl"] + origins,
    [ [d] + [ "<total([ r | r <- rows, r.dsl == d, r.category == "contract", r.origin == og ])>" | og <- origins ] | d <- dsls ]);

  s += "\nF: framework SLOC by mechanism\n";
  list[Row] fw = [ r | r <- rows, r.dsl == "framework" || r.dsl == "meta" ];
  list[str] mechs = sort(toList({ r.category | r <- fw }));
  s += table(["mechanism", "sloc", "files"],
    [ [c, "<total([ r | r <- fw, r.category == c ])>", intercalate(" ", sort(toList({ r.file | r <- fw, r.category == c })))] | c <- mechs ]
    + [["total framework (without meta)", "<total([ r | r <- fw, r.dsl == "framework" ])>", ""]]);

  s += "\nL: largest override of each field (reason: write it by hand)\n";
  list[list[str]] lrows = [];
  for (str f <- fieldOrder) {
    map[str, int] per = ( d : total([ r | r <- rows, r.dsl == d, r.category == "contract", r.field == f ]) | d <- dsls );
    int mx = max([0] + toList(range(per)));
    lrows += [[paperFields[f].paper, mx == 0 ? "-" : intercalate(" ", [ d | d <- dsls, per[d] == mx ]), "<mx>"]];
  }
  s += table(["field", "dsl", "sloc"], lrows);

  list[Row] un = [ r | r <- everything, r.category == "unmapped", r.sloc > 0 ];
  if (un != []) {
    s += "\nUNMAPPED (add them to sloc/mapping.csv)\n";
    s += table(["file", "declaration", "sloc"], dup([ [r.file, r.decl, "<r.sloc>"] | r <- un ]));
  }
  return s;
}

// ---------------------------------------------------------------- LaTeX table of the paper

// the DSLs of the table, in its order, with their name in the paper
lrel[str dsl, str tex] texDsls = [
  <"Logo", "\\dsl">,
  <"small-step Logo", "\\dsl{} (small-step)">,
  <"QL", "QL">,
  <"SML", "SML">,
  <"Kata", "Kata">,
  <"Callysto", "Callysto">
];

str texInt(int n) = n < 0 ? "-<texInt(-n)>"
                  : n < 1000 ? "<n>"
                  : "<texInt(n / 1000)>{,}<right("<n % 1000>", 3, "0")>";

// the macro of each contract field in the paper, in the order of the columns
map[str, str] texFields = (
  "safePoint":    "$\\safe$",
  "migrateModel": "$\\migrate$",
  "nesting":      "$\\nesting$",
  "compareView":  "$\\cview$",
  "migrateMsg":   "$\\mact$",
  "align":        "$\\mathit{align}$"
);

// 0 lines: the field keeps its default
str texField(int n) = n == 0 ? "--" : texInt(n);

@synopsis{The table of the paper: each DSL without Spacetime, the lines added for the tool, and the size of each field's override.}
str latexTable(list[Row] rows) {
  list[Row] counted = [ r | Row r <- rows, r.category notin notCounted ];
  int sizeOf(str d, str leftOut) = total([ r | Row r <- counted, r.dsl == d, r.variant != leftOut ]);
  int fieldOf(str d, str f) = total([ r | Row r <- counted, r.dsl == d, r.variant != "plain",
                                          r.category == "contract", r.field == f ]);
  int framework = total([ r | Row r <- counted, r.dsl == "framework" ]);

  list[str] body = [];
  for (<str d, str name> <- texDsls) {
    int wo = sizeOf(d, "st");
    int added = (0 | it + fieldOf(d, f) | str f <- fieldOrder);
    body += ["<name> & <texInt(wo)> & <texInt(added)> & "
             + intercalate(" & ", [ texField(fieldOf(d, f)) | str f <- fieldOrder ]) + " \\\\"];
  }

  return intercalate("\n", [
    "\\begin{table}[t]",
    "\\small",
    "\\centering",
    "\\caption{The six DSLs, in source lines of code. The first two columns give the size of the DSL without Spacetime and the total size of its six contract field overrides. The other columns give the size of each override. A dash indicates the default. All DSLs reuse the framework (<texInt(framework)> lines).}",
    "\\label{tab:eval-fields}",
    "\\begin{tabular}{@{}lrr@{\\qquad}rrrrrr@{}}",
    "\\toprule",
    "DSL & DSL & Added & " + intercalate(" & ", [ texFields[f] | str f <- fieldOrder ]) + " \\\\",
    "\\midrule"
  ] + body + [
    "\\bottomrule",
    "\\end{tabular}",
    "\\end{table}"
  ]) + "\n";
}

int main(str commit = "unknown", bool countDocTags = false, str debug = "") {
  debugFile = debug;
  list[Row] rows = count(countDocTags);
  writeRows(here + "results/sloc.csv", commit, rows);
  str s = summary(commit, rows);
  writeFile(here + "results/sloc-summary.txt", s);
  writeFile(here + "results/sloc-table.tex", latexTable(rows));
  println(s);
  return 0;
}
