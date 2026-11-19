module spacetime::demo::sml::Env

extend spacetime::demo::sml::App;

import spacetime::demo::sml::Check;
import Message;


Model migrateMachine(start[Machine] _, start[Machine] newCode, Model old) {
    Model newState = init(newCode);
    set[str] states = { "<s.name>" | State s <- newCode.top.states };
    // migrate current
    if (old.current in states) {
        newState.current = old.current;
    }
    // migrate vars
    for(s<-old.vars, s in newState.vars){
        newState.vars[s] = migrate(old.vars[s], newState.vars[s]);
    }
    // migrate visited
    for(s<-old.visited, s in newState.visited){
        newState.visited[s] = old.visited[s];
    }
    return newState;
}

list[Msg] migrateMsgs(start[Machine] _, start[Machine] newCode, Model oldM, Model newM, msg:fire(str event)){
    return (event in getTransitions(newCode, newM.current))?[msg]:[];
}

// warnings (unreachable states) do not block an edit
bool typeCheck(start[Machine] m) = !any(Message msg <- checkMachine(m), msg is error);


public DSLContract[Model, start[Machine]] spaceTimeContract
    = dslcontract(
          #start[Machine], #Model, init, update, myView,
          migrateModel = migrateMachine,
          migrateMsg = migrateMsgs,
          typeCheck = typeCheck
      );

App[STModel[Model, start[Machine]]] STMSpaceTimeApp()
    = spacetime("STM", example(), spaceTimeContract, staticRoot,
                imageDir = demos + "sml/images/");
