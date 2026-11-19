module spacetime::demo::kata::Check

import spacetime::demo::kata::Kata;

import Message;
import String;
import List;
import IO;
import ParseTree;

syntax Type = "*unknown*";

alias TEnv = lrel[str, Type];


set[Message] checkKata(k:(start[Kata])`<Class* classes>`) {
    set[Message] msgs = {};

    lrel[str, loc] classDefs = [ <"<class.name>", class.name.src> | Class class <- classes ];

    rel[str, str] inheritance = { <"<a>", "<b>"> | (Class)`class <Id a>: <Id b> <Field* _>` <- classes };
    
    msgs += { error("cyclic inheritance", l) | <str x, x> <- inheritance+,
                <x, loc l> <- classDefs };

    msgs += { error("undefined class", b.src) | (Class)`class <Id _>: <Id b> <Field* _>` <- classes
                ,  "<b>" notin classDefs<0> };

    msgs += { error("duplicate class definition", l) | <str x, loc l> <- classDefs, size(classDefs[x]) > 1 };

    msgs += { *check(class, k, classDefs) | Class class <- classes };

    return msgs;
}


// this terminates in the presence of cyclic inheritance
tuple[set[str], list[Field]] inheritedFields(Class class, start[Kata] kata, lrel[str, loc] defs) {
    set[str] flds = {};
    list[Field] theFields = [];

    solve (flds) {
        if (Id sup <- getExtends(class), "<sup>" in defs<0>) {
            Class c = findClass(sup, kata);
            flds += {"<f.name>" | Field f <- c.fields };
            theFields += [ f | Field f <- c.fields ];
            class = c;
        }
    }

    return <flds, theFields>;
}

set[Message] check(Class class, start[Kata] kata, lrel[str, loc] defs) {
    set[Message] msgs = {};

    lrel[str, loc] fieldDefs = [ <"<f.name>", f.name.src> | Field f <- class.fields ];

    msgs += { error("override of inherited field", l) | <str f, loc l> <- fieldDefs
            , f in inheritedFields(class, kata, defs)[0] };

    msgs += { error("duplicate field definition", l) | <str x, loc l> <- fieldDefs, size(fieldDefs[x]) > 1 };
    
    list[Field] allFields = inheritedFields(class, kata, defs)[1] + [ f | Field f <- class.fields ];
    
    map[str, loc] computed = ( "<f.name>": f.src | Field f <- allFields, f has expr );

    rel[str, str] deps = { <"<f.name>", "<dep>"> | Field f <- allFields, f has expr
                ,  /(Expr)`<Id dep>` := f.expr };

    msgs += { error("cyclic computed field", computed[dep]) | <str dep, dep> <- deps+ };

    TEnv tenv = [ <"<f.name>", f.\type> | Field f <- allFields ];
    msgs += { *check(f, defs, tenv) | Field f <- class.fields };
    return msgs;
}

set[Message] checkType((Type)`<Id x>`, lrel[str, loc] defs) 
    = { error("undefined class", x.src) | "<x>" notin defs<0> };

set[Message] checkType((Type)`<Id x>*`, lrel[str, loc] defs) 
    = checkType((Type)`<Id x>`, defs);

default set[Message] checkType(Type _, lrel[str, loc] _) = {}; 


set[Message] check(Field f, lrel[str, loc] defs, TEnv env) {
    set[Message] msgs = checkType(f.\type, defs);
    if (f has expr) {
        msgs += check(f.expr, env);
        msgs += { error("invalid expression for field", f.expr.src) | Type t := typeOf(f.expr, env), t !:= f.\type };
    }
    return msgs;
}

default Type typeOf(Expr _, TEnv env) = (Type)`*unknown*`;

Type typeOf((Expr)`<Id x>`, TEnv env) = t
    when <"<x>", Type t> <- env;

Type typeOf((Expr)`(<Expr e>)`, TEnv env) = typeOf(e, env);

Type typeOf((Expr)`<Int _>`, TEnv env) = (Type)`int`;

Type typeOf((Expr)`<Bool _>`, TEnv env) = (Type)`bool`;

Type typeOf((Expr)`<Str _>`, TEnv env) = (Type)`str`;

Type typeOf((Expr)`<Expr _> + <Expr _>`, TEnv env) = (Type)`int`;

Type typeOf((Expr)`<Expr _> * <Expr _>`, TEnv env) = (Type)`int`;
Type typeOf((Expr)`<Expr _> / <Expr _>`, TEnv env) = (Type)`int`;
Type typeOf((Expr)`<Expr _> - <Expr _>`, TEnv env) = (Type)`int`;

Type typeOf((Expr)`<Expr _> \< <Expr _>`, TEnv env) = (Type)`bool`;
Type typeOf((Expr)`<Expr _> \> <Expr _>`, TEnv env) = (Type)`bool`;
Type typeOf((Expr)`<Expr _> \>= <Expr _>`, TEnv env) = (Type)`bool`;
Type typeOf((Expr)`<Expr _> \<= <Expr _>`, TEnv env) = (Type)`bool`;
Type typeOf((Expr)`<Expr _> == <Expr _>`, TEnv env) = (Type)`bool`;
Type typeOf((Expr)`<Expr _> != <Expr _>`, TEnv env) = (Type)`bool`;
Type typeOf((Expr)`<Expr _> && <Expr _>`, TEnv env) = (Type)`bool`;
Type typeOf((Expr)`<Expr _> || <Expr _>`, TEnv env) = (Type)`bool`;


// when the other cases fail, there are no errors
default set[Message] check(Expr _, TEnv env) = {};

set[Message] check(e:(Expr)`<Id x>`, TEnv env) = {error("undefined field", x.src)}
    when "<x>" notin env<0>;

set[Message] check((Expr)`(<Expr e>)`, TEnv env) = check(e, env);


set[Message] checkArith(Expr x, Expr y, TEnv env)
    = { error("invalid operand", x.src) | (Type)`int` !:= typeOf(x, env) }
    + { error("invalid operand", y.src) | (Type)`int` !:= typeOf(y, env) }
    + check(x, env) + check(y, env);

set[Message] check((Expr)`<Expr x> + <Expr y>`, TEnv env) = checkArith(x, y, env);

set[Message] check(e:(Expr)`<Expr x> * <Expr y>`, TEnv env) = checkArith(x, y, env);

set[Message] check(e:(Expr)`<Expr x> - <Expr y>`, TEnv env) = checkArith(x, y, env);

set[Message] check((Expr)`<Expr x> \< <Expr y>`, TEnv env) = checkArith(x, y, env);

set[Message] check((Expr)`<Expr x> \> <Expr y>`, TEnv env) = checkArith(x, y, env);

set[Message] check((Expr)`<Expr x> \<= <Expr y>`, TEnv env) = checkArith(x, y, env);

set[Message] check((Expr)`<Expr x> \>= <Expr y>`, TEnv env) = checkArith(x, y, env);

set[Message] checkEqNeq(Expr e, Expr x, Expr y, TEnv env)
    = { error("incompatible operand types", e.src) | Type t := typeOf(x, env), t !:= typeOf(y, env) }
    + check(x, env) + check(y, env);

set[Message] check(e:(Expr)`<Expr x> == <Expr y>`, TEnv env) = checkEqNeq(e, x, y, env);

set[Message] check(e:(Expr)`<Expr x> != <Expr y>`, TEnv env) = checkEqNeq(e, x, y, env);

set[Message] checkLogic(Expr x, Expr y, TEnv env) 
    = { error("invalid operand", x.src) | (Type)`bool` !:= typeOf(x, env) }
    + { error("invalid operand", y.src) | (Type)`bool` !:= typeOf(y, env) }
    + check(x, env) + check(y, env);

set[Message] check(e:(Expr)`<Expr x> && <Expr y>`, TEnv env) = checkLogic(x, y, env);

set[Message] check(e:(Expr)`<Expr x> || <Expr y>`, TEnv env) = checkLogic(x, y, env);

