module spacetime::demo::ql::App

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

extend spacetime::demo::ql::Base;

import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::ql::QL;
import ParseTree;
import List;
import Type;

data Model = model(Env env, Schema schema, Display display, Prompt prompt);

Model init(start[Form] f){
  Env e = initialEnv(f);
  return eval(f, model(e, schemaOf(e), initialDisplay(f), initialPrompt(f)));
}

Display initialDisplay(start[Form] f) = ( "<q.name>": true | /Question q := f, q has name);

// Iterate to a fixpoint (replaces lipVM's dirty flag): needed for forward references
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
  m.env["<x>"] = put(m.env["<x>"], evalOp(e, m.env));
  m.prompt["<x>"] = "<p>";
  return m;
}

Model eval((Question)`<Str p> <Id x>: <Type _>`, Model m){
  m.prompt["<x>"] = "<p>";
  return m;
}


Model update(Msg msg, start[Form] f, Model m) {
    switch (msg) {
        case updateQuestion(str q, str v): m.env[q] = updateFromString(m.env[q], v);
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
                      Msg(str) questionUpdate = partial(updateQuestion,q);
                      fieldHole(m.env[q], questionUpdate);
                      }
                    );
                });
            }
        });
    });
}


public DSLContract[Model,start[Form]] plainContract = dslcontract(
  #start[Form],
  #Model,
  init,
  update, 
  myView
);

App[Model] QLWebApp() = webApp(plainApp("QL", example(), plainContract), staticRoot);
