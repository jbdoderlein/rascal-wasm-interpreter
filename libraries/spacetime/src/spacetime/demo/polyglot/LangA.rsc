module spacetime::demo::polyglot::LangA

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;
import spacetime::meta::Polyglot;

import salix::HTML;
import salix::Core;
import salix::App;

import spacetime::demo::polyglot::Syntax;

import ParseTree;
import String;
import IO;
import util::Maybe;

data Model = model(
    map[str name, int val] base,
    map[str name, int val] incr);


data Msg = incrVar(str name);

Model initialModel = model((), ());

Model init(start[Prog] code) {
    Model result = eval(code, initialModel);
    return result;
}

Model eval(start[Prog] code, Model model) = eval(code.top, model);

Model eval((Prog)`<Stat* code>`, Model model) {
    for (stmt <- code) {
        model = eval(stmt, model);
    }
    return model;
}

Model eval((Stat) `var <Id varDecl> = <Expr expr>`, Model model) {
    int exprResult = eval(expr, model);
    str varName = "<varDecl>";
    if (varName in model.base ){ //&& model.base[varName] != exprResult) {
        do(send(exportVar(varName, exprResult)));
    }
    model.base[varName] = exprResult;
    if(!(varName in model.incr)){
        model.incr[varName] = 0;
    }
    return model;
}

Model eval((Stat) `print <Expr expr>`, Model model) {
    //println(eval(expr, model));
    return model;
}

Model eval((Stat) `button <Id id>`, Model model) {
    return model;
}


int eval((Expr) `<Int const>`, Model model) {
    return toInt("<const>");
}

int eval((Expr) `<Id varRef>`, Model model) {
    if(!("<varRef>" in model.base)){
        return 0;// To fix ?
    }
    return model.base["<varRef>"] + model.incr["<varRef>"];
}

int eval((Expr) `<Expr left> + <Expr right>`, Model model) {
    return eval(left, model) + eval(right, model);
}


Model update(Msg::incrVar(str name), start[Prog] code, Model model) {
    model.incr[name] = model.incr[name] + 1;
    return eval(code, model);
}

Model update(Msg::msgVar(str name, value v), start[Prog] _, Model model) {
    if(!(v in model.base)){
        model.base[name] = typeCast(#int,v);
        model.incr[name] = 0;
    }
    return model;
}


void myView(start[Prog] code, Model model) {
    div(( ) {
        for (Stat stmt <- code.top.statements) {
            viewStmt(stmt, model);
        }
    });
}

void viewStmt((Stat)`var <Id name> = <Expr expr>`, Model model) {
    int val = model.base["<name>"] + model.incr["<name>"];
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

start[Prog] example() = parse(#start[Prog], demos + "polyglot/minia.prog");

public DSLContract[Model, start[Prog]] plainContractA
    = dslcontract(#start[Prog], #Model, init, update, myView);

App[Model] MinimWebApp() = webApp(plainApp("Minim", example(), plainContractA), staticRoot);