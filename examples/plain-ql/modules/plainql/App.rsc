module plainql::App

// QL without Spacetime: App.rsc with plain values instead of holes.
// The baseline "DSL without Spacetime" of RQ3 (eval/Sloc.rsc).





extend plainql::Base;

import salix::HTML;
import salix::Core;
import salix::App;
import salix::Index;
import Content;

import plainql::QL;
import ParseTree;
import List;
import Type;

data Model = model(Env env, Types types, Display display, Prompt prompt);

Model init(start[Form] f)
  = eval(f, model(initialEnv(f), initialTypes(f), initialDisplay(f), initialPrompt(f)));

Display initialDisplay(start[Form] f) = ( "<q.name>": true | /Question q := f, q has name);

// Iterate to a fixpoint: needed for forward references
Model eval(start[Form] f, Model m){
  Model old;
  do {
    old = m;
    for (Question q <- f.top.questions) {
        m = eval(q, m);
    }
  } while (m != old);
  return m;
}

Model eval((Question)`{<Question* qs>}`, Model m){
  for (Question q <- qs) {
      m = eval(q, m);
  }
  return m;
}

Model eval((Question)`if (<Expr e>) <Question q>`, Model m){
  bool res = typeCast(#bool,evalOp(e, m.env));
  for(/Question sq := q, sq has name){
    m.display["<sq.name>"] = res;
  }
  return eval(q,m);
}

Model eval((Question)`if (<Expr e>) <Question q> else <Question q2>`, Model m){
  bool res = typeCast(#bool,evalOp(e, m.env));
  for(/Question sq := q, sq has name){
    m.display["<sq.name>"] = res;
  }
  for(/Question sq := q2, sq has name){
    m.display["<sq.name>"] = !res;
  }
  return eval(q2,eval(q,m));
}

Model eval((Question)`<Str p> <Id x>: <Type t> = <Expr e>`, Model m){
  m.env["<x>"] = evalOp(e, m.env);
  m.prompt["<x>"] = "<p>";
  return m;
}

Model eval((Question)`<Str p> <Id x>: <Type _>`, Model m){
  m.prompt["<x>"] = "<p>";
  return m;
}

Model update(Msg msg, start[Form] f, Model m) {
    switch (msg) {
        case updateQuestion(str q, str v): m.env[q] = parseInput(m.types[q], v, m.env[q]);
    }
    return eval(f,m);
}

void myView(start[Form] _, Model m) {
    table(style(("border": "solid 1px", "border-collapse": "collapse")), () {
        thead(() {
            tr(() {
                th("Question");
                th("Value");
            });
        });
        tbody(() {
            for (str q <- sort([ k | str k <- m.env, m.display[k]])) {
                tr(() {
                    td(m.prompt[q]);
                    td(() {
                      field(m.types[q], m.env[q], partial(updateQuestion, q));
                    });
                });
            }
        });
    });
}

// Use the Salix factory directly. Retain the program in the callbacks.
SalixApp[Model] plainQLApp() {
  start[Form] f = example();
  return makeApp("QL",
    Model() { return init(f); },
    withIndex("QL", "QL", void(Model m) { myView(f, m); }),
    Model(Msg msg, Model m) { return update(msg, f, m); });
}

Content main() = webApp(plainQLApp(), |example:///|);
