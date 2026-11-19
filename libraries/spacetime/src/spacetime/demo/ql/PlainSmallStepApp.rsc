module spacetime::demo::ql::PlainSmallStepApp

// Small-step QL without Spacetime: SmallStepApp.rsc with plain values instead of holes.
// The baseline "DSL without Spacetime" of RQ3 (eval/Sloc.rsc).

import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

extend spacetime::demo::ql::PlainBase;

import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::ql::QL;
import ParseTree;
import util::Maybe;
import List;
import Map;
import Type;

alias Cond = tuple[Expr cond, bool val];
alias Conds = list[Cond];


alias Pending = map[str, str];


data Item = item(Question q, Conds conds);

data Conf
  = running(int pass, list[Item] todo, Maybe[Item] focus, Pending pending, bool dirty)
  | done();

// order lists the questions in form order for the view (maybe to add to non small step semantic)
data Model = model(Env env, Types types, Display display, Prompt prompt, list[str] order, Conf conf);

data Msg
  = doStep()
  | startForm() // the first evaluation, asked for by init
  ;

@synopsis{An empty form, which asks for its first evaluation: as a message, it is a step of its own.}
Model init(start[Form] f){
  Env e = initialEnv(f);
  do(send(startForm()));
  return model(e, initialTypes(f), initialDisplay(f), initialPrompt(f), questionOrder(f), done());
}

@synopsis{While evaluation runs, ask for the next step.}
Model next(Model m) {
  if (m.conf is running) {
    do(send(doStep()));
  }
  return m;
}

// Nothing is shown before the first pass reaches it.
Display initialDisplay(start[Form] f) = ( "<q.name>": false | /Question q := f, q has name);

list[str] questionOrder(start[Form] f) = dup([ "<q.name>" | /Question q := f, q has name ]);

Conf startPass(start[Form] f, Pending pending, int n)
  = running(n, [ item(q, []) | Question q <- f.top.questions ], nothing(), pending, false);



@synopsis{One step: visit the next question. Pure (no command), so that it can be used outside update.}
@description{
  What comes before a question (blocks, ifs, the end of a pass, the start of the next
  one) is not a step of its own: it is run with the question before it (see `settle`).
  So the step that visits the last question is the one that ends the evaluation.
}
Model step(start[Form] f, Model m) {
  m = settle(f, m);
  if (running(_, [Item cur, *rest], _, _, _) := m.conf) {
    m.conf.todo = rest;
    m = reduce(cur.q, cur.conds, m);
  }
  return settle(f, m);
}

@synopsis{Run what comes before the next question: blocks, ifs, and the passes that end (or start again, if a value changed).}
Model settle(start[Form] f, Model m) {
  while (m.conf is running) {
    if (m.conf.todo == []) {
      m.conf = m.conf.dirty ? startPass(f, m.conf.pending, m.conf.pass + 1) : done();
      continue;
    }
    Item cur = m.conf.todo[0];
    if (cur.q has name) {
      return m;
    }
    m.conf.todo = m.conf.todo[1..];
    m = reduce(cur.q, cur.conds, m);
  }
  return m;
}

Model reduce((Question)`{<Question* qs>}`, Conds conds, Model m) {
  m.conf.todo = [ item(q, conds) | Question q <- qs ] + m.conf.todo;
  return m;
}

Model reduce((Question)`if (<Expr e>) <Question q>`, Conds conds, Model m)
  = branch(e, q, (Question)`{}`, conds, m);

Model reduce((Question)`if (<Expr e>) <Question q> else <Question q2>`, Conds conds, Model m)
  = branch(e, q, q2, conds, m);

Model reduce(q:(Question)`<Str p> <Id x>: <Type _> = <Expr e>`, Conds conds, Model m) {
  m = focusOn("<x>", "<p>", item(q, conds), m);
  return assign("<x>", evalOp(e, m.env), m);
}

// An answer is read when its question is visited
Model reduce(q:(Question)`<Str p> <Id x>: <Type _>`, Conds conds, Model m) {
  m = focusOn("<x>", "<p>", item(q, conds), m);
  if ("<x>" in m.conf.pending) {
    str v = m.conf.pending["<x>"];
    m.conf.pending = delete(m.conf.pending, "<x>");
    m = assign("<x>", parseInput(m.types["<x>"], v, m.env["<x>"]), m);
  }
  return m;
}

Model branch(Expr e, Question thenQ, Question elseQ, Conds conds, Model m) {
  bool truth = typeCast(#bool, evalOp(e, m.env));
  for (/Question sq := (truth ? elseQ : thenQ), sq has name) {
    m.display["<sq.name>"] = false;
  }
  m.conf.todo = [item(truth ? thenQ : elseQ, conds + [<e, truth>])] + m.conf.todo;
  return m;
}

Model focusOn(str x, str p, Item cur, Model m) {
  m.display[x] = true;
  m.prompt[x] = p;
  m.conf.focus = just(cur);
  return m;
}

@synopsis{Store a question's value; a change makes the pass dirty, so another one follows.}
Model assign(str x, value v, Model m) {
  if (v != m.env[x]) {
    m.env[x] = v;
    m.conf.dirty = true;
  }
  return m;
}

Model update(Msg msg, start[Form] f, Model m) {
  bool wasRunning = m.conf is running;
  switch (msg) {
    case updateQuestion(str q, str v): {
      Pending pending = m.conf is running ? m.conf.pending : ();
      m.conf = startPass(f, pending + (q: v), 1);
    }
    case doStep(): m = step(f, m);
    case startForm(): m.conf = startPass(f, (), 1);
  }
  // an answer during an evaluation restarts it; the doStep already on its way goes on
  // with it, so no second chain of doSteps is started
  if (msg is updateQuestion && wasRunning) {
    return m;
  }
  return next(m);
}



str focusName(running(_, _, just(item(Question q, _)), _, _)) = "<q.name>";
default str focusName(Conf _) = "";

str status(done()) = "stable";
str status(running(int n, _, Maybe[Item] focus, Pending pending, bool dirty))
  = "running";


void myView(start[Form] _, Model m) {
  str focused = focusName(m.conf);
  div(() {
    p(status(m.conf));
    table(style(("border": "solid 1px", "border-collapse": "collapse")), () {
        thead(() {
            tr(() {
                th("Question");
                th("Value");
            });
        });
        tbody(() {
            for (str q <- m.order, m.display[q]) {
                if (q == focused) {
                  tr(style(("background": "#fff3b0")), () { questionRow(q, m); });
                } else {
                  tr(() { questionRow(q, m); });
                }
            }
        });
    });
  });
}

void questionRow(str q, Model m) {
  td(m.prompt[q]);
  td(() {
    field(m.types[q], m.env[q], partial(updateQuestion, q));
  });
}

public DSLContract[Model,start[Form]] plainContract = dslcontract(
  #start[Form],
  #value, // #Model crashes the interpreter (Maybe[Item]): no state edit, rascal/typepal bug to fix
  init,
  update,
  myView
);

// served from this project: its salix.js has the `send` command
App[Model] QLPlainSmallStepWebApp() = webApp(plainApp("QL", example(), plainContract), staticRoot);
