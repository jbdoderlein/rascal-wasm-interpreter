module spacetime::meta::Generate

// Turns a spacetime program (spacetime::meta::SpaceTimeDSL) into a Rascal module
// `stdsl::<name>` that builds its DSLContract and its SpaceTime app, written to
// `target/stdsl/` of the language's project. Running the program evaluates that module
// in a fresh Rascal runtime: the language module is only known as a location, so it
// cannot be imported statically here.

import spacetime::meta::SpaceTimeDSL;

import IO;
import List;
import Message;
import ParseTree;
import String;
import ValueIO;
import Content;
import Node;
import Type;
import util::Eval;
import util::Maybe;
import util::Reflective;

@synopsis{The parts of the contract, in the order of DSLContract, and how each one is written as
a function: its return type and parameters. `&RTS` and `&Code` stand for the `model` and
`syntax` types of the program; a `rascal` body sees the parameters under these names.}
lrel[str name, str ret, str params] signatures = [
  <"init", "&RTS", "&Code code">,
  <"update", "&RTS", "Msg msg, &Code code, &RTS rts">,
  <"view", "void", "&Code code, &RTS rts">,
  <"safePoint", "bool", "&Code code, &RTS rts">,
  <"compareView", "void", "&Code oldCode, &Code newCode, &RTS oldRts, &RTS newRts">,
  <"nesting", "NestedWord", "Msg msg, &Code code, &RTS rts">,
  <"migrateModel", "&RTS", "&Code oldCode, &Code newCode, &RTS rts, list[Msg] history = []">,
  <"migrateMsg", "list[Msg]", "&Code oldCode, &Code newCode, &RTS oldRts, &RTS newRts, Msg msg">,
  <"align", "rel[int,int]", "Trace[&RTS,Msg,&Code] oldTrace, Trace[&RTS,Msg,&Code] newTrace, list[int] oldIds, list[int] newIds, rel[int,int] aligned, map[Msg, Maybe[list[Msg]]] msgMigration">,
  <"migrateWithHistory", "bool", "">,
  <"typeCheck", "bool", "&Code code">,
  <"parser", "&Code", "str source">,
  <"printer", "str", "&Code code">,
  <"parseRegion", "&Code", "&Code code, str region, str source">,
  <"editor", "void", "&Code code, str key, bool readonly">
];

map[str, tuple[str ret, str params]] signatureOf = ( n : <r, p> | <str n, str r, str p> <- signatures );

@synopsis{Parts that are values rather than functions: a `rascal` body computes the value.}
set[str] valueParts = {"migrateWithHistory"};

@synopsis{The positional parts of the contract. The contract has no default for them: a
missing or `default` one is the language module's function of that name.}
list[str] required = ["init", "update", "view"];

@synopsis{The cost functions of `align : editDistance`, given to `makeAlignFromRTSDistance`,
with what a missing or `default` one is.}
map[str, tuple[str ret, str params, str dflt]] editParts = (
  "equal": <"bool", "&RTS a, &RTS b", "a == b">,
  "subst": <"int", "&RTS a, &RTS b", "1">,
  "add": <"int", "&RTS a", "1">,
  "remove": <"int", "&RTS a", "1">
);
list[str] editOrder = ["equal", "subst", "add", "remove"];

loc locOf(LocationLiteral l) = readTextValueString(#loc, "<l>");

str partName(STField f) = f is field ? "<f.name>" : "align";

set[Message] check(start[SpaceTimeDSL] st) {
  set[Message] msgs = {};
  for (<LocationLiteral l, str what> <- [<st.top.language, "module">, <st.top.code, "file">],
       !exists(locOf(l))) {
    msgs += error("No such <what>: <l>", l.src);
  }
  msgs += repeated([ f | STField f <- st.top.fields ], partName, str(str n) { return "<n> is set twice"; });
  for (STField f <- st.top.fields, f is editDistance) {
    msgs += repeated([ p | STEditPart p <- f.parts ], str(STEditPart p) { return "<p.name>"; },
                     str(str n) { return "<n> is set twice"; });
  }
  msgs += repeated([ t | STType t <- st.top.types ], str(STType t) { return t is codeType ? "syntax" : "model"; },
                   str(str _) { return "This type is declared twice"; });
  bool declared = any(STType t <- st.top.types, t is codeType) && any(STType t <- st.top.types, t is modelType);
  if (!declared && requiredExprs(st) == []) {
    msgs += error("Declare `syntax` and `model`: init, update and view are all `rascal` bodies, they cannot be read off them",
                  st.top.name.src);
  }
  return msgs;
}

@synopsis{An error on every element of `xs` with the same key as an earlier one.}
set[Message] repeated(list[&T <: Tree] xs, str(&T) key, str(str) message) {
  set[Message] msgs = {};
  set[str] seen = {};
  for (&T x <- xs) {
    str k = key(x);
    if (k in seen) {
      msgs += error(message(k), x.src);
    }
    seen += {k};
  }
  return msgs;
}

@synopsis{init, update and view as Rascal expressions, with where to report them: a missing
or `default` one is the language module's function of that name. `rascal` bodies are left out.}
lrel[str name, str expr, loc at] requiredExprs(start[SpaceTimeDSL] st) {
  map[str, STField] given = ( "<f.name>" : f | STField f <- st.top.fields, f is field );
  return [ n notin given ? <n, n, st.top.name.src>
         : given[n].val is \default ? <n, n, given[n].val.src>
         : <n, "<given[n].val.expr>", given[n].val.src>
         | str n <- required, !(n in given && given[n].val is body) ];
}

@synopsis{The values of `requiredExprs` in the session's runtime, in its current scope: where
the language module is imported, or the debugger's host module (see spacetime::meta::Debug).}
lrel[str name, value fn, loc at] requiredValues(start[SpaceTimeDSL] st, Session s) {
  lrel[str, value, loc] fns = [];
  for (<str n, str expr, loc at> <- requiredExprs(st)) {
    try {
      if (result(value fn) := s.runtime.eval(#value, "<expr>;")) {
        // e.g. salix::SVG has a view(value...), which a language module may import
        if (typesIn(n, typeOf(fn)) == <\void(), \void()>) {
          throw {error(expr == n ? "<n> is not set, and the <n> of <s.langModule> is not one: its type is <rascalType(typeOf(fn))>"
                                 : "<expr> is not a <n>: its type is <rascalType(typeOf(fn))>", at)};
        }
        fns += [<n, fn, at>];
      }
    }
    catch StaticError(str m, loc _): {
      m = split("\n", m)[0]; // drop the Advice line
      throw {error(expr == n ? "<n> is not set, and <s.langModule> has no <n>: <m>" : m, at)};
    }
  }
  return fns;
}

data Types = types(str code, str model);

@synopsis{The code and model types of the contract: the declared ones, the others read off
the type of the first of init, update and view that is not a `rascal` body.}
Types typesOf(start[SpaceTimeDSL] st, lrel[str name, value fn, loc at] fns) {
  map[str, str] declared = ( (t is codeType ? "code" : "model") : "<t.declared>" | STType t <- st.top.types );
  if ("code" in declared, "model" in declared) {
    return types(declared["code"], declared["model"]);
  }
  if (<str n, value fn, loc at> <- fns) {
    if (<Symbol code, Symbol model> := typesIn(n, typeOf(fn))) {
      return types(declared["code"] ? rascalType(code), declared["model"] ? rascalType(model));
    }
    throw {error("Cannot read the syntax and model types off <typeOf(fn)>: declare them", at)};
  }
  throw {error("Declare `syntax` and `model`", st.top.name.src)};
}

tuple[Symbol, Symbol] typesIn("init", \func(Symbol ret, [Symbol c], _)) = <c, ret>;
tuple[Symbol, Symbol] typesIn("update", \func(Symbol ret, [_, Symbol c, _], _)) = <c, ret>;
tuple[Symbol, Symbol] typesIn("view", \func(_, [Symbol c, Symbol m], _)) = <c, m>;
default tuple[Symbol, Symbol] typesIn(str _, Symbol _) = <\void(), \void()>;

@synopsis{A type as written in Rascal.}
str rascalType(Symbol s) {
  switch (s) {
    case \label(_, Symbol t): return rascalType(t);
    case \set(Symbol t): return "set[<rascalType(t)>]";
    case \list(Symbol t): return "list[<rascalType(t)>]";
    case \map(Symbol k, Symbol v): return "map[<rascalType(k)>, <rascalType(v)>]";
    // keep field names: bodies may use them
    case \tuple(list[Symbol] ts):
      return "tuple[<intercalate(", ", [ \label(str n, Symbol t) := e ? "<rascalType(t)> <n>" : rascalType(e) | Symbol e <- ts ])>]";
    case \adt(str n, list[Symbol] ps): return n + typeArgs(ps);
    case \alias(str n, list[Symbol] ps, _): return n + typeArgs(ps);
    case \start(Symbol t): return "start[<rascalType(t)>]";
    case \sort(str n): return n;
    case \lex(str n): return n;
    case \layouts(str n): return n;
    case \keywords(str n): return n;
    case \parameterized-sort(str n, list[Symbol] ps): return n + typeArgs(ps);
    case \parameterized-lex(str n, list[Symbol] ps): return n + typeArgs(ps);
    case \parameter(str n, _): return "&<n>";
    case \reified(Symbol t): return "type[<rascalType(t)>]";
    case \func(Symbol ret, list[Symbol] ps, _): return "<rascalType(ret)>(<intercalate(", ", [ rascalType(p) | Symbol p <- ps ])>)";
  }
  if (arity(s) == 0) {
    return getName(s); // int, str, value...
  }
  throw "Cannot write <s> as a Rascal type";
}

str typeArgs([]) = "";
default str typeArgs(list[Symbol] ps) = "[<intercalate(", ", [ rascalType(p) | Symbol p <- ps ])>]";

str typed(str s, str model, str code) = replaceAll(replaceAll(s, "&RTS", model), "&Code", code);

@synopsis{The function a `rascal` body becomes: a closure, so that the contract is one expression.}
str closure(str ret, str params, str body, str model, str code)
  = "<typed(ret, model, code)> (<typed(params, model, code)>) <body>";

@synopsis{Where a piece of the program was copied to in its generated module: `length`
characters at `offset`, which are `text`, from `src`.}
data Origin = origin(int offset, int length, str text, loc src);

@synopsis{A generated module, with its contract and starting code as expressions.}
data GenModule = genModule(str text, list[Origin] origins, str contract = "", str code = "");

// Copied pieces are wrapped in these while the module is written, then unmarked.
str markOpen = "\u0002";
str markSep = "\u0003";
str markClose = "\u0004";

@synopsis{The text without its marks, and where each marked piece ended up.}
GenModule unmark(str s, list[loc] srcs) {
  str out = "";
  list[Origin] origins = [];
  int b = findFirst(s, markOpen);
  while (b >= 0) {
    out += s[..b];
    int sep = findFirst(s, markSep);
    int e = findFirst(s, markClose);
    str text = s[sep + 1..e];
    origins += [origin(size(out), size(text), text, srcs[toInt(s[b + 1..sep])])];
    out += text;
    s = s[e + 1..];
    b = findFirst(s, markOpen);
  }
  return genModule(out + s, origins);
}

@synopsis{What a generated module imports: the names the Rascal code of a program sees, wherever
it is evaluated (see also the host module of spacetime::meta::Debug).}
public str generatedImports =
  "import spacetime::VM;
  'import spacetime::App;
  'import spacetime::core::Contract;
  'import spacetime::core::Trace;
  'import spacetime::lib::alignment::EditDistance;
  'import salix::Core;
  'import salix::App;
  'import ParseTree;
  'import IO;
  'import util::Maybe;";

@synopsis{The Rascal module of a spacetime program, given the name of its language module,
its types and the directories of static files and of session images. Its contract is one
expression, with the `rascal` bodies as closures (see spacetime::meta::Debug).}
GenModule generate(start[SpaceTimeDSL] st, str moduleName, str langModule, Types tys, loc static, loc imageDir) {
  list[loc] srcs = [];
  str mark(Tree t) {
    srcs += [t.src];
    return "<markOpen><size(srcs) - 1><markSep><t><markClose>";
  }
  str name = "<st.top.name>";
  str model = tys.model;
  str code = tys.code;
  map[str, str] args = ();
  for (STField f <- st.top.fields, f is field, !(f.val is \default)) {
    str n = "<f.name>";
    if (f.val is expr) {
      args[n] = mark(f.val.expr);
    }
    else {
      str c = closure(signatureOf[n].ret, signatureOf[n].params, mark(f.val.body), model, code);
      args[n] = n in valueParts ? "(<c>)()" : c;
    }
  }
  for (STField f <- st.top.fields, f is editDistance) {
    map[str, STValue] given = ( "<p.name>" : p.val | STEditPart p <- f.parts );
    list[str] costs = [];
    for (str n <- editOrder) {
      if (n in given, given[n] is expr) {
        costs += mark(given[n].expr);
      }
      else {
        str body = n in given && given[n] is body ? mark(given[n].body) : "{ return <editParts[n].dflt>; }";
        costs += closure(editParts[n].ret, editParts[n].params, body, model, code);
      }
    }
    args["align"] = "makeAlignFromRTSDistance(<intercalate(", ", costs)>)";
  }
  for (str n <- required, n notin args) {
    args[n] = n;
  }
  list[str] kws = [ "<n> = <args[n]>" | <str n, _, _> <- signatures, n notin required, n in args ];
  str load = "parser" in args
    ? "st_contract().parser(readFile(<st.top.code>))"
    : "parse(#<code>, <st.top.code>)";
  str contract = "dslcontract(#<code>, #<model>, <intercalate(", ", [ args[n] | str n <- required ] + kws)>)";

  // The arguments of the contract are at column 0: an interpolation indents the lines of a
  // multi-line value to its own column, which would shift the origins of a `rascal` body.
  str text = "module <moduleName>
         '
         '// Generated from <st.src.top> by spacetime::meta::Generate: do not edit.
         '
         '// extend, not import: the grammar and the imports of the language module are needed
         '// to write its types.
         'extend <langModule>;
         '
         '<generatedImports>
         '
         'DSLContract[<model>, <code>] st_contract() = dslcontract(#<code>, #<model>,
         '<intercalate(",\n", [ args[n] | str n <- required ] + kws)>);
         '
         '<code> st_code() = <load>;
         '
         'App[STModel[<model>, <code>]] st_app() = spacetime(\"<name>\", st_code(), st_contract(),
         '  <static>, imageDir = <imageDir>);
         '";
  GenModule gm = unmark(text, srcs);
  gm.contract = unmark(contract, srcs).text;
  gm.code = unmark(replaceFirst(load, "st_contract()", "(<contract>)"), srcs).text;
  return gm;
}

@synopsis{`at`, a location in the generated module, as a location in the program: the same
code if it is inside a piece copied from it, or else the piece it overlaps (e.g. an error on
`migrateMsg = 42` is on `42`).}
Maybe[loc] toProgram(loc at, list[Origin] origins) {
  for (origin(int offset, int length, str text, loc src) <- origins,
       offset <= at.offset, at.offset + at.length <= offset + length) {
    int b = at.offset - offset;
    int e = b + at.length;
    return just(src.top(src.offset + b, at.length, position(src, text[..b]), position(src, text[..e])));
  }
  for (Origin piece <- origins, piece.offset < at.offset + at.length, at.offset < piece.offset + piece.length) {
    return just(piece.src);
  }
  return nothing();
}

@synopsis{The line and column after `prefix`, a prefix of the text at `src`.}
tuple[int, int] position(loc src, str prefix) {
  list[str] lines = split("\n", prefix + "."); // the dot keeps a trailing empty line
  return size(lines) == 1
    ? <src.begin.line, src.begin.column + size(prefix)>
    : <src.begin.line + size(lines) - 1, size(lines[-1]) - 1>;
}

@synopsis{The root of the project holding `l`: the closest parent with a pom or a Rascal manifest.}
loc projectRoot(loc l) {
  loc d = l.parent;
  while (!(exists(d + "pom.xml") || exists(d + "META-INF/RASCAL.MF"))) {
    if (d.path == "/" || d.path == "") {
      throw "No project around <l>";
    }
    d = d.parent;
  }
  return d;
}

@synopsis{The name of the module in `file`, from its `module` line.}
str moduleName(loc file) {
  for (str line <- readFileLines(file), /^\s*module\s+<n:[^\s;]+>/ := line) {
    return n;
  }
  throw "No module declaration in <file>";
}

@synopsis{The module of a program, written to `file`, to evaluate in the runtime of `session`.}
data Generated = generated(Session session, str moduleName, loc file, list[Origin] origins);

@synopsis{A runtime where the language module of a program is imported, with where its
generated modules go, the static files and the session images.}
data Session = session(RascalRuntime runtime, PathConfig pcfg, str langModule, loc gen, loc static, loc images);

@synopsis{A fresh runtime for a spacetime program, in the project of its language module.}
Session newSession(start[SpaceTimeDSL] st) {
  loc lang = locOf(st.top.language);
  loc root = projectRoot(lang);
  loc gen = root + "target/stdsl";
  PathConfig pcfg = getProjectPathConfig(root, mode = interpreter());
  pcfg.srcs += [gen];
  // spacetime() serves its css and scripts from the source folder that has them
  list[loc] statics = [ s | loc s <- pcfg.srcs, exists(s + "spacetime/spacetime.css") ];
  if (statics == []) {
    throw "No source folder with spacetime/spacetime.css in <pcfg.srcs>";
  }
  RascalRuntime rt = createRascalRuntime(pcfg = pcfg);
  str langModule = moduleName(lang);
  rt.eval(#void, "import <langModule>;");
  return session(rt, pcfg, langModule, gen, statics[0], st.src.top.parent + "images");
}

@synopsis{The module `stdsl::<name>` of a spacetime program, for the session's runtime: the
types not declared are read there.}
GenModule generateIn(Session s, start[SpaceTimeDSL] st, str name)
  = generate(st, "stdsl::<name>", s.langModule, typesOf(st, requiredValues(st, s)), s.static, s.images);

@synopsis{Writes the module of a spacetime program, in the project of its language module,
with a fresh session to evaluate it in. The language module is already imported there.}
Generated generateModule(start[SpaceTimeDSL] st) {
  Session s = newSession(st);
  str name = "<st.top.name>";
  GenModule gm = generateIn(s, st, name);
  loc file = s.gen + "stdsl/<name>.rsc";
  writeFile(file, gm.text);
  return generated(s, "stdsl::<name>", file, gm.origins);
}

@synopsis{Messages on the generated module moved to the program where they are on a piece
copied from it. The others stay where they are, or with `onName` are errors on the
program name (and warnings are dropped).}
set[Message] toProgram(set[Message] msgs, Generated g, start[SpaceTimeDSL] st, bool onName = false) {
  set[Message] out = {};
  for (Message m <- msgs) {
    if (m.at.path == g.file.path || endsWith(m.at.path, "/<g.moduleName>.rsc"), just(loc at) := toProgram(m.at, g.origins)) {
      m.at = at;
      out += m;
    }
    else if (!onName) {
      out += m;
    }
    else if (m is error) {
      out += error("In the generated <g.moduleName>: <m.msg>", st.top.name.src);
    }
  }
  return out;
}

@synopsis{Runtimes with the Rascal type checker loaded, by path configuration: loading it is slow.}
map[PathConfig, RascalRuntime] checkers = ();

RascalRuntime checker(PathConfig pcfg) {
  if (pcfg notin checkers) {
    // the checker ships in the Rascal jar, next to the library, with TypePal
    list[loc] compiler = [ s.parent + "compiler" | loc s <- pcfg.srcs, s.file == "library", exists(s.parent + "compiler") ];
    if (compiler == []) {
      throw "No Rascal type checker next to the library in <pcfg.srcs>";
    }
    PathConfig withChecker = pcfg;
    withChecker.srcs += [compiler[0], compiler[0].parent + "typepal"];
    RascalRuntime rt = createRascalRuntime(pcfg = withChecker);
    rt.eval(#void, "import lang::rascalcore::check::Checker;");
    rt.eval(#void, "import lang::rascalcore::check::RascalConfig;");
    checkers[pcfg] = rt;
  }
  return checkers[pcfg];
}

@synopsis{What the Rascal type checker says about the Rascal code of a spacetime program, i.e.
about its generated module, on the program. The first check of a project takes a while:
it checks all the modules the language module uses.}
set[Message] typeCheckProgram(start[SpaceTimeDSL] st) {
  try {
    Generated g = generateModule(st);
    str config = "rascalCompilerConfig(<g.session.pcfg>, warnUnusedFormals = false)";
    if (result(set[Message] msgs) := checker(g.session.pcfg).eval(#set[Message],
          "{ *ms | program(loc src, set[Message] ms) \<- check([<g.file>], <config>), src.path == \"<g.file.path>\" };")) {
      return toProgram(msgs, g, st, onName = true);
    }
    return {};
  }
  catch StaticError(str m, loc at): {
    return {error(split("\n", m)[0], st.top.name.src)};
  }
}

@synopsis{The SpaceTime app of a spacetime program, built in a fresh Rascal runtime.
Throws the messages of the program, or of its generated module, when it cannot be built.}
Content runSpacetime(start[SpaceTimeDSL] st) {
  set[Message] msgs = check(st);
  if (msgs != {}) {
    throw msgs;
  }
  Generated g;
  try {
    g = generateModule(st);
  }
  catch StaticError(str m, loc at): {
    throw {error(m, at)};
  }
  try {
    g.session.runtime.eval(#void, "import <g.moduleName>;");
    if (result(Content c) := g.session.runtime.eval(#Content, "<g.moduleName>::st_app();")) {
      return c;
    }
    throw {error("st_app() returned no app", g.file)};
  }
  catch StaticError(str m, loc at): {
    throw toProgram({error(m, at)}, g, st);
  }
  catch ModuleLoadMessages(list[Message] ms): {
    throw toProgram(toSet(ms), g, st);
  }
}
