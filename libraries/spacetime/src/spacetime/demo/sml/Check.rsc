module spacetime::demo::sml::Check

import spacetime::demo::sml::StateMachine;

import Message;
import ParseTree;
import List;
import analysis::graphs::Graph;

// unknown: the type of an ill-typed expression, so that one mistake is reported once
data SType = tint() | tbool() | tstr() | tunknown();

alias TEnv = map[str, SType];

SType toSType((Type)`int`) = tint();
SType toSType((Type)`bool`) = tbool();
SType toSType((Type)`str`) = tstr();

str label(tint()) = "int";
str label(tbool()) = "bool";
str label(tstr()) = "str";
str label(tunknown()) = "unknown";

set[Message] checkMachine(start[Machine] m) = checkMachine(m.top);

set[Message] checkMachine(Machine m) {
    set[Message] msgs = {};

    lrel[str, loc] stateDefs = [ <"<s.name>", s.name.src> | State s <- m.states ];
    lrel[str, loc] varDefs = [ <"<d.name>", d.name.src> | Decl d <- m.vars ];

    if (stateDefs == []) {
        msgs += { error("a machine needs at least one state", m.name.src) };
    }
    msgs += { error("duplicate state", l) | <str x, loc l> <- stateDefs, size(stateDefs[x]) > 1 };
    msgs += { error("duplicate variable", l) | <str x, loc l> <- varDefs, size(varDefs[x]) > 1 };

    TEnv env = ();
    for (Decl d <- m.vars) {
        env["<d.name>"] = toSType(d.typ);
    }

    msgs += { *check(d.e, env), *expect(d.e, toSType(d.typ), env) | Decl d <- m.vars };

    set[str] states = { x | <str x, _> <- stateDefs };
    msgs += { *check(s, states, env) | State s <- m.states };

    // the first state is the initial one
    if (State first <- m.states) {
        rel[str, str] edges = { <"<s.name>", "<t.target>"> | State s <- m.states, Trans t <- s.transitions };
        set[str] reached = {"<first.name>"} + reach(edges, {"<first.name>"});
        msgs += { warning("unreachable state", l) | <str x, loc l> <- stateDefs, x notin reached };
    }

    return msgs;
}

set[Message] check(State s, set[str] states, TEnv env) {
    set[Message] msgs = {};

    for (Stmt st <- s.statements) {
        str x = "<st.name>";
        msgs += check(st.e, env);
        if (x in env) {
            msgs += expect(st.e, env[x], env);
        } else {
            msgs += { error("undefined variable", st.name.src) };
        }
    }

    lrel[str, loc] events = [ <"<t.event>", t.event.src> | Trans t <- s.transitions ];
    msgs += { error("duplicate transition on <x>", l) | <str x, loc l> <- events, size(events[x]) > 1 };
    msgs += { error("undefined state", t.target.src) | Trans t <- s.transitions, "<t.target>" notin states };

    return msgs;
}

set[Message] expect(Expr e, SType t, TEnv env) {
    SType found = typeOf(e, env);
    return { error("expected <label(t)>, found <label(found)>", e.src) | found != tunknown(), found != t };
}

default SType typeOf(Expr _, TEnv _) = tunknown();

SType typeOf((Expr)`<Id x>`, TEnv env) = env["<x>"] ? tunknown();
SType typeOf((Expr)`<Int _>`, TEnv _) = tint();
SType typeOf((Expr)`<Str _>`, TEnv _) = tstr();
SType typeOf((Expr)`<Bool _>`, TEnv _) = tbool();
SType typeOf((Expr)`(<Expr e>)`, TEnv env) = typeOf(e, env);
SType typeOf((Expr)`!<Expr _>`, TEnv _) = tbool();

SType typeOf((Expr)`<Expr _> * <Expr _>`, TEnv _) = tint();
SType typeOf((Expr)`<Expr _> / <Expr _>`, TEnv _) = tint();
SType typeOf((Expr)`<Expr _> + <Expr _>`, TEnv _) = tint();
SType typeOf((Expr)`<Expr _> - <Expr _>`, TEnv _) = tint();

SType typeOf((Expr)`<Expr _> == <Expr _>`, TEnv _) = tbool();
SType typeOf((Expr)`<Expr _> != <Expr _>`, TEnv _) = tbool();
SType typeOf((Expr)`<Expr _> \> <Expr _>`, TEnv _) = tbool();
SType typeOf((Expr)`<Expr _> \< <Expr _>`, TEnv _) = tbool();
SType typeOf((Expr)`<Expr _> \<= <Expr _>`, TEnv _) = tbool();
SType typeOf((Expr)`<Expr _> \>= <Expr _>`, TEnv _) = tbool();
SType typeOf((Expr)`<Expr _> && <Expr _>`, TEnv _) = tbool();
SType typeOf((Expr)`<Expr _> || <Expr _>`, TEnv _) = tbool();

// literals have no errors
default set[Message] check(Expr _, TEnv _) = {};

set[Message] check((Expr)`<Id x>`, TEnv env) = { error("undefined variable", x.src) | "<x>" notin env };
set[Message] check((Expr)`(<Expr e>)`, TEnv env) = check(e, env);
set[Message] check((Expr)`!<Expr e>`, TEnv env) = operands([e], tbool(), env);

set[Message] check((Expr)`<Expr x> * <Expr y>`, TEnv env) = operands([x, y], tint(), env);
set[Message] check((Expr)`<Expr x> / <Expr y>`, TEnv env) = operands([x, y], tint(), env);
set[Message] check((Expr)`<Expr x> + <Expr y>`, TEnv env) = operands([x, y], tint(), env);
set[Message] check((Expr)`<Expr x> - <Expr y>`, TEnv env) = operands([x, y], tint(), env);
set[Message] check((Expr)`<Expr x> \> <Expr y>`, TEnv env) = operands([x, y], tint(), env);
set[Message] check((Expr)`<Expr x> \< <Expr y>`, TEnv env) = operands([x, y], tint(), env);
set[Message] check((Expr)`<Expr x> \<= <Expr y>`, TEnv env) = operands([x, y], tint(), env);
set[Message] check((Expr)`<Expr x> \>= <Expr y>`, TEnv env) = operands([x, y], tint(), env);

set[Message] check((Expr)`<Expr x> && <Expr y>`, TEnv env) = operands([x, y], tbool(), env);
set[Message] check((Expr)`<Expr x> || <Expr y>`, TEnv env) = operands([x, y], tbool(), env);

set[Message] check(e:(Expr)`<Expr x> == <Expr y>`, TEnv env) = sameType(e, x, y, env);
set[Message] check(e:(Expr)`<Expr x> != <Expr y>`, TEnv env) = sameType(e, x, y, env);

set[Message] operands(list[Expr] es, SType t, TEnv env)
    = { *check(e, env), *expect(e, t, env) | Expr e <- es };

set[Message] sameType(Expr e, Expr x, Expr y, TEnv env) {
    SType tx = typeOf(x, env);
    SType ty = typeOf(y, env);
    return check(x, env) + check(y, env)
         + { error("cannot compare <label(tx)> with <label(ty)>", e.src)
           | tx != tunknown(), ty != tunknown(), tx != ty };
}
