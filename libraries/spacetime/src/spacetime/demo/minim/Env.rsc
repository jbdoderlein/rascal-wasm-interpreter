module spacetime::demo::minim::Env

extend spacetime::demo::minim::App;


void compare(start[Prog] _, start[Prog] _, Model before, Model after) {
    div(class("st-split"), ( ){
        div(class("st-half"), ( ){
            for (Stat stmt <- before.code) {
                viewStmt(stmt, before);
            }
            });
        div(class("st-half"), ( ){
            for (Stat stmt <- after.code) {
                viewStmt(stmt, after);
            }
            });
        });
}

Model migrateMinimModel(start[Prog] _, start[Prog] newCode, Model _) {
    return init(newCode);
}

list[Msg] migrateMinimMsg(
    start[Prog] _, start[Prog] _, Model _, Model newModel, msg: incrVar(str name)) {
    if (name notin newModel.variables) {
        return [];
    }
    return [msg];
}

public DSLContract[Model, start[Prog]] spaceTimeContract
    = dslcontract(
          // Basic Dsl feature
          #start[Prog], #Model, init, update, myView,
          compareView = compare,
          migrateModel = migrateMinimModel,
          migrateMsg = migrateMinimMsg
      );

App[STModel[Model, start[Prog]]] MinimSpaceTimeApp()
    = spacetime("Minim", example(), spaceTimeContract, staticRoot,
                imageDir = demos + "minim/images/");
