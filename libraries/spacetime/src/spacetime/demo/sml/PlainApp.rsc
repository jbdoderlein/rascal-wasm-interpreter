module spacetime::demo::sml::PlainApp

// SML without Spacetime: App.rsc with plain values instead of holes.
// The baseline "DSL without Spacetime" of RQ3 (eval/Sloc.rsc).

import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::sml::StateMachine;

import ParseTree;
import List;
import String;

data Model = model(str current, map[str, value] vars, map[str,int] visited);

data Msg = fire(str event);


value evalOp((Expr)`<Id name>`, map[str, value] env) = env["<name>"];
value evalOp((Expr)`<Int x>`, map[str, value] env) = toInt("<x>");
value evalOp((Expr)`<Str x>`, map[str, value] env) = "<x>"[1..-1]; // without the quotes, as typed answers
value evalOp((Expr)`<Bool x>`, map[str, value] env) = "<x>"=="true";
value evalOp((Expr)`(<Expr x>)`, map[str, value] env) = evalOp(x,env);
value evalOp((Expr)`!<Expr e>`, map[str, value] env) = !typeCast(#bool,evalOp(e,env));
value evalOp((Expr)`<Expr lhs> * <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) * typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> / <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) / typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> - <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) - typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> + <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) + typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> == <Expr rhs>`, map[str, value] env) = evalOp(lhs,env) == evalOp(rhs,env);
value evalOp((Expr)`<Expr lhs> != <Expr rhs>`, map[str, value] env) = evalOp(lhs,env) != evalOp(rhs,env);
value evalOp((Expr)`<Expr lhs> \> <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) > typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> \< <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) < typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> \<= <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) <= typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> \>= <Expr rhs>`, map[str, value] env) = typeCast(#int,evalOp(lhs,env)) >= typeCast(#int,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> && <Expr rhs>`, map[str, value] env) = typeCast(#bool,evalOp(lhs,env)) && typeCast(#bool,evalOp(rhs,env));
value evalOp((Expr)`<Expr lhs> || <Expr rhs>`, map[str, value] env) = typeCast(#bool,evalOp(lhs,env)) || typeCast(#bool,evalOp(rhs,env));

default value evalOp(Expr e, map[str, value] env){
  throw "Not implemented";
}

str initialState(start[Machine] m) = "<s.name>"
    when State s <- m.top.states;


Model init(start[Machine] code) {
    Model m = model(initialState(code), (), ("<s.name>":0 | /State s := code));
    for(/Decl d := code){
        m.vars["<d.name>"] = evalOp(d.e, m.vars);
    }
    return m;
}

map[str,str] getTransitions(start[Machine] m, str stateId){
    for(/State s := m, "<s.name>"==stateId){
        return ("<t.event>": "<t.target>" | t <- s.transitions);
    }
    return ();
}

Model update(fire(str event), start[Machine] m, Model model) {
    map[str, str] transitions = getTransitions(m, model.current);
    if(event in transitions){
        model.current = transitions[event];
    } // else : this is invalid
    return model;
}


void myView(start[Machine] m, Model model) {
    div(() {
        p("Current state: <model.current>");
        // a button for each transition out of the current state
        for (str event <- getTransitions(m, model.current)) {
            button(onClick(fire(event)), event);
        }
        // all states and their transitions, current one in bold
        ul(() {
            for (Decl d <- m.top.vars) {
                str name = "<d.name>";
                p("<name> : <model.vars[name]>");
            }
        });
        ul(() {
            for (State s <- m.top.states) {
                str name = "<s.name>";
                li(() {
                    span(style(("font-weight": "<name>" == model.current ? "bold" : "normal")), "<name> (<model.visited[name]>)");
                    ul(() {
                        for (Trans t <- s.transitions) {
                            li("<t.event> =\> <t.target>");
                        }
                    });
                });
            }
        });
    });
}


start[Machine] example() = parse(#start[Machine], demos + "sml/doors.stm");

public DSLContract[Model, start[Machine]] plainContract
    = dslcontract(#start[Machine], #Model, init, update, myView);

App[Model] STMPlainWebApp() = webApp(plainApp("STM", example(), plainContract), staticRoot);
