module spacetime::demo::ql::Env

extend spacetime::demo::ql::App;

import spacetime::meta::ControlMeta;


void compare(start[Form] _, start[Form] _, Model old, Model m) {
    table(style(("border": "solid 1px", "border-collapse": "collapse")), () {
        thead(() {
            tr(() {
                th("Question (always new prompt)");
                th("Value");
                th("Previous Value");
            });
        });
        tbody(() {
            for (str q <- sort([ k | str k <- old.env + m.env])) {
                tr(() {
                    // Question
                    if(q in old.env && q notin m.env){
                      td(style(("background": "lightgray")),old.prompt[q]);
                    } else {
                      td(m.prompt[q]);
                    }
                    // Value
                    if(q in m.env && m.display[q]){
                      td(() {
                          Msg(str) questionUpdate = partial(updateQuestion,q);
                          fieldHole(m.env[q], questionUpdate);
                        }
                      );
                    } else{
                      td(style(("background": "lightgray")),"");
                    }

                    // Previous Value
                    if(q in old.env && old.display[q]){
                      td(() {
                        displayHole(old.env[q]);

                        }
                      );
                    } else {
                      td(style(("background": "lightgray")),"");
                    }

                });
            }
        });
    });
}


Model migrateModel(start[Form] _, start[Form] newCode, Model oldM){
  Model newM = init(newCode);
  newM.env = migrateRecord(oldM.env,newM.schema);
  return newM;
}

list[Msg] migrateMsgs(start[Form] _, start[Form] _, Model oldM, Model newM, msg:updateQuestion(str q, str v)){
  // here I take a different decision than Kata, I choosed to kepp msg without hole
  // Now I have to reconciliate the string with the newt type

  // First check q is still here
  if(q notin newM.schema){
    return [];
  }

  // here is a migration for fun : If previous was bool and new is str, be simulate mesg of typing true or false :)
  if(oldM.schema[q] == vbool() && newM.schema[q] == vstr()){
    if(v=="true"){
      return [updateQuestion(q,"t"),updateQuestion(q,"r"),updateQuestion(q,"u"),updateQuestion(q,"e")];
    } else{
      return [updateQuestion(q,"f"),updateQuestion(q,"a"),updateQuestion(q,"l"),updateQuestion(q,"s"),updateQuestion(q,"e")];
    }
  }

  // Is migrated parsed value plausible ?
  // problem : every migrate is valid, just  it will default to default so it s not interresting
  return migrateAnswer(oldM.schema, newM.schema, q, v);
}


public DSLContract[Model,start[Form]] spaceTimeContract = dslcontract(
  // Basic Dsl feature
  #start[Form],
  #Model,
  init,
  update,
  myView,
  compareView=compare,
  migrateModel = migrateModel, // How the model should be migrate on code change
  migrateMsg = migrateMsgs // How the sequence of Msg should be migrate on code change
);

App[STModel[Model,start[Form]]] QLSpaceTimeApp()
  = spacetime("QL", example(), spaceTimeContract, staticRoot,
              imageDir = demos + "ql/images/");

App[STModel[STModel[Model,start[Form]],start[Control]]] QLSpaceTime2App()
  = spacetime2("QL2", example(), spaceTimeContract, staticRoot);
