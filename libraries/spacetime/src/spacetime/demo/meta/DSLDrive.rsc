module spacetime::demo::meta::DSLDrive

// Runs lang/spacetime/meta/example.stdsl headlessly: checks it, generates its module,
// builds its app in a fresh runtime and asks that app for its page and its first render.
// Then programs that must fail, and others with declared types or editDistance.

import spacetime::meta::SpaceTimeDSL;
import spacetime::meta::Generate;
import spacetime::meta::IDE;
import spacetime::meta::Debug;
import spacetime::core::Contract;
import spacetime::core::Replay;
import spacetime::VM;
import spacetime::core::Trace;
import util::Maybe;
import Type;
import List;
import Map;
import util::LanguageServer;

import IO;
import ParseTree;
import String;
import Content;
import Node;
import Message;
import util::Benchmark;
import util::Eval;

start[SpaceTimeDSL] program(str types, str fields) = parse(#start[SpaceTimeDSL],
  "spacetime QL {
  '  language |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/ql/Env.rsc|;
  '  <types>
  '  code |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/ql/tax.myql|;
  '  <fields>
  '}", |unknown:///drive.stdsl|);

void expectFailure(str what, start[SpaceTimeDSL] st) {
  try {
    runSpacetime(st);
    println("<what>: ran, but should not");
  }
  catch set[Message] msgs: {
    println("<what>: <[ "<m.msg> at <m.at>" | Message m <- msgs ]>");
  }
}

void expectRun(str what, start[SpaceTimeDSL] st) {
  Response page = runSpacetime(st).callback(get("/"));
  println("<what>: <getName(page)>");
}

str contractLine(start[SpaceTimeDSL] st) = [ l | str l <- readFileLines(generateModule(st).file), startsWith(l, "DSLContract") ][0];

// The type checker on the Rascal code of programs, its messages moved onto them.
void typeErrors() {
  start[SpaceTimeDSL] example = parse(#start[SpaceTimeDSL], |project://lipvm-salix/src/main/rascal/lang/spacetime/meta/example.stdsl|);
  int t0 = realTime();
  println("example: <typeCheckProgram(example)> (<(realTime() - t0) / 1000>s)");
  start[SpaceTimeDSL] bad = program("",
    "view : rascal {
    '    int x = \"oops\";
    '    myView(code, rts);
    '  };
    'migrateModel : rascal { return rts.nope; };
    'migrateMsg : 42;");
  t0 = realTime();
  set[Message] msgs = typeCheckProgram(bad);
  println("bad, checked in <(realTime() - t0) / 1000>s:");
  str src = "<bad>";
  for (Message m <- msgs) {
    println("  <getName(m)> <m.at.begin>-<m.at.end> `<src[m.at.offset..m.at.offset + m.at.length]>`: <m.msg>");
  }
}

// The ITLogo variants of lang/spacetime/demo/itlogo: checked, type checked and run.
void itlogo() {
  for (str f <- ["reset", "hardreset"]) {
    start[SpaceTimeDSL] st = parse(#start[SpaceTimeDSL], |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/itlogo/<f>.stdsl|);
    println("<f>: check <check(st)>, types <typeCheckProgram(st)>");
    expectRun(f, st);
  }
}

// A session on each ITLogo variant: two steps, then a code edit on the first state,
// which migrates; then the inlined functions called on their own.
void itlogoMigrate() {
  for (str f <- ["reset", "hardreset"]) {
    start[SpaceTimeDSL] st = parse(#start[SpaceTimeDSL], |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/itlogo/<f>.stdsl|);
    Generated g = generateModule(st);
    g.session.runtime.eval(#void, "import <g.moduleName>;");
    g.session.runtime.eval(#void, "import spacetime::VM;");
    g.session.runtime.eval(#void, "import spacetime::core::Trace;");
    println("== <f>");
    lrel[str, list[str], str] sessions = [
      <"do do, edit on 0", ["do()", "do()"], "0">,
      <"do revdo do, edit on 0", ["do()", "revdo()", "do()"], "0">,
      <"do revdo, edit on 1", ["do()", "revdo()"], "1">,
      <"revdo, edit on 0", ["revdo()"], "0">,
      <"do do, edit on head", ["do()", "do()"], "2">
    ];
    // buildDraft without its catch-all, to see what fails
    str vm = readFile(|project://spacetime/src/main/rascal/spacetime/core/Replay.rsc|);
    for (str l <- split("\n", vm), /^import\s+<m:[^;]+>;/ := l) {
      g.session.runtime.eval(#void, "import <m>;");
    }
    int b = findFirst(vm, "Draft[&RTS,Msg,&Code] buildDraft(");
    str raw = vm[b..findFirst(vm[b..], "\n}\n") + b + 2];
    raw = replaceFirst(replaceFirst(raw, "buildDraft(", "buildDraftRaw("), "try{", "{");
    raw = replaceFirst(raw, "} catch: throw ModelMigrationFail();", "}");
    g.session.runtime.eval(#value, raw);
    g.session.runtime.eval(#value, "STModel[Model, start[Logo]] m = wrapModel(st_code(), st_contract())();");
    for (<str what, list[str] msgs, str at> <- sessions) {
      g.session.runtime.eval(#value, "m = wrapModel(st_code(), st_contract())();");
      for (str msg <- msgs) {
        g.session.runtime.eval(#value, "m = STUpdate(subMessage(<msg>), m);");
      }
      g.session.runtime.eval(#value, "m = STUpdate(selectState(\"<at>\"), m);");
      str edit = "st_contract().parser(\"turn -10 repeat 4 { forward 42 turn 91 }\")";
      for (int i <- [0..5]) {
        try {
          g.session.runtime.eval(#value, "d = buildDraftRaw(m.dslContract, m.trace, <at>, <edit>);");
          println("<what>: ok, aligned <g.session.runtime.eval(#value, "{ \<i, j\> | i \<- d.states, just(j) := d.states[i].align };")>");
        }
        catch value e: {
          println("<what>: FAILS <e>"[..700]);
        }
      }
    }
  }
}

// Debug on reset.stdsl: the app serves its page; then, on the outer contract, two inner steps
// and an edit of the program on the first outer state that makes update step twice.
value innerHead(STModel[value, value] inner) = inner.trace.states[inner.trace.head].rts;

void debug() {
  start[SpaceTimeDSL] p = parse(#start[SpaceTimeDSL], |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/itlogo/reset.stdsl|);
  Content c = spacetimeDebug(p);
  println("debug page: <getName(c.callback(get("/")))>");
  Response init = c.callback(get("/<c.id>/init"));
  println("debug init: <getName(init)>, renders both levels: <contains("<init>", "session.img")>");

  // the outer contract as the debugger builds it, in the runtime
  tuple[Session s, Builder builder] ds = debugSession(p);
  Session s = ds.s;
  Builder builder = ds.builder;
  DSLContract[STModel[value, value], start[SpaceTimeDSL]] dc;
  if (result(DSLContract[STModel[value, value], start[SpaceTimeDSL]](Builder, start[SpaceTimeDSL], Built, loc) f)
        := s.runtime.eval(#value, "spacetime::meta::Debug::debugContract;")) {
    dc = f(builder, p, builder(p, "first"), s.images);
  }
  STModel[STModel[value, value], start[SpaceTimeDSL]] m = wrapModel(p, dc)();
  m = STUpdate(subMessage(subMessage(doMsg(s))), m);
  m = STUpdate(subMessage(subMessage(doMsg(s))), m);
  println("before: outer states <size(m.trace.states)>, inner head <innerHead(m.trace.states[m.trace.head].rts)>");
  m = STUpdate(selectState("0"), m);
  str edited = replaceFirst("<p>", "    view : myView;", "    update : rascal { return update(msg, code, update(msg, code, rts)); };\n    view : myView;");
  m = STUpdate(sourceEdit(edited), m);
  println("edit: status <m.status>");
  if (just(Draft[STModel[value, value], Msg, start[SpaceTimeDSL]] d) := m.draft) {
    println("draft: outer states <size(d.states)>, inner head <innerHead(d.states[d.leaf].rts)>");
  }
  m = STUpdate(sourceEdit(replaceFirst(edited, "view : myView", "view : myVieww")), m);
  println("edit that does not build: status <m.status>");
  m = STUpdate(sourceEdit(replaceFirst(edited, "itlogo/Env.rsc", "itlogo/Nope.rsc")), m);
  println("edit with a missing module: status <m.status>");
}

@synopsis{`do()` of ITLogo, which only the session's runtime knows.}
Msg doMsg(Session s) = typeCast(#Msg, s.runtime.eval(#value, "do();").val);

int main(list[str] args) {
  if (args == ["debug"]) {
    debug();
    return 0;
  }
  if (args == ["migrate"]) {
    itlogoMigrate();
    return 0;
  }
  if (args == ["types"]) {
    typeErrors();
    return 0;
  }
  if (args == ["itlogo"]) {
    itlogo();
    return 0;
  }
  start[SpaceTimeDSL] st = parse(#start[SpaceTimeDSL], |project://lipvm-salix/src/main/rascal/lang/spacetime/meta/example.stdsl|);
  println("check: <check(st)>");
  println("lens: <[ <l, c.title> | <loc l, Command c> <- spacetimeCodeLensService(st) ]>");
  Generated g = generateModule(st);
  println(readFile(g.file));
  Content c = runSpacetime(st);
  Response page = c.callback(get("/"));
  println("page: <getName(page)> <c.id>");
  Response init = c.callback(get("/<c.id>/init"));
  println("init: <getName(init)>, renders the SpaceTime app: <contains("<init>", "session.img")>");

  expectFailure("set twice", program("", "view : myView; init : init; init : init;"));
  expectFailure("no view (SVG has one)", program("", "update : default;"));
  expectFailure("no such function", program("", "view : myVieww;"));
  expectRun("init and update from the module", program("", "update : default; view : myView;"));
  expectFailure("undeclared model type", program("model Modle;", "init : init; update : update; view : myView;"));
  expectFailure("nothing to read types from", program("model Model;",
    "init : rascal { return init(code); }; update : rascal { return update(msg, code, rts); }; view : rascal { myView(code, rts); };"));
  expectFailure("types twice", program("model Model; model Model;", "init : init; update : update; view : myView;"));

  start[SpaceTimeDSL] bodies = program("syntax start[Form]; model Model;",
    "init : rascal { return init(code); }; update : rascal { return update(msg, code, rts); }; view : rascal { myView(code, rts); };");
  println("declared: <contractLine(bodies)>");
  expectRun("declared", bodies);
  start[SpaceTimeDSL] fromView = program("", "init : rascal { return init(code); }; update : rascal { return update(msg, code, rts); }; view : myView;");
  println("from view: <contractLine(fromView)>");

  start[SpaceTimeDSL] ed = program("", "init : init; update : update; view : myView;
                                       'align : editDistance { equal : rascal { return a.env == b.env; }; add : rascal { return 2; }; };");
  println(readFile(generateModule(ed).file));
  expectRun("editDistance", ed);
  return 0;
}
