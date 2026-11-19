module spacetime::demo::minim::App

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::minim::Minim;

import ParseTree;
import String;
import IO;

data Model = model(Variables variables, Code code);

alias Variables = map[str name, int val];

alias Code = list[Stat];

data Msg = incrVar(str name);

Model initialModel = model((), []);

Model init(start[Prog] code) {
    Model result = eval(code, initialModel);
    return result;
}

Model eval(start[Prog] code, Model model) = eval(code.top, model);

Model eval((Prog)`<Stat* code>`, Model model) {
    model.code = [s | s <- code];
    for (stmt <- model.code) {
        model = eval(stmt, model);
    }
    return model;
}

Model eval((Stat) `var <Id varDecl> = <Expr expr>`, Model model) {
    int exprResult = eval(expr, model);
    str varName = "<varDecl>";
    if (varName in model.variables) {
        throw "Variable <varName> is being declared multiple times";
    }
    model.variables[varName] = exprResult;
    return model;
}

Model eval((Stat) `print <Expr expr>`, Model model) {
    println(eval(expr, model));
    return model;
}

Model eval((Stat) `button <Id id>`, Model model) {
    return model;
}

int eval((Expr) `<Int const>`, Model model) {
    return toInt("<const>");
}

int eval((Expr) `<Id varRef>`, Model model) {
    return model.variables["<varRef>"];
}

int eval((Expr) `<Expr left> + <Expr right>`, Model model) {
    return eval(left, model) + eval(right, model);
}

// TODO: decrement buttons?
Model update(Msg msg, start[Prog] _, Model model) {
    switch(msg) {
        case incrVar(name):
            model = incrementVar(name, model);
    }
    return model;
}

Model incrementVar(str varName, Model model) {
    model.variables[varName] = model.variables[varName] + 1;
    return model;
}

void myView(start[Prog] _, Model model) {
    div(( ) {
        for (Stat stmt <- model.code) {
            viewStmt(stmt, model);
        }
    });
}

void viewStmt((Stat)`var <Id name> = <Expr expr>`, Model model) {
    int val = model.variables["<name>"];
    p("<name> = <val>");
}

void viewStmt((Stat)`print <Expr expr>`, Model model) {
    p("<eval(expr, model)>");
}

void viewStmt((Stat)`button <Id name>`, Model model) {
    p(( ) {
        button(onClick(incrVar("<name>")), "increment <name>");
    });
}

start[Prog] example() = parse(#start[Prog], demos + "minim/minimal.prog");

public DSLContract[Model, start[Prog]] plainContract
    = dslcontract(#start[Prog], #Model, init, update, myView);

App[Model] MinimWebApp() = webApp(plainApp("Minim", example(), plainContract), staticRoot);
