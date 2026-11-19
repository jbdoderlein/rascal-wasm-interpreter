module spacetime::demo::ql::SmallStepEnv

extend spacetime::demo::ql::SmallStepApp;


bool safePoint(start[Form] _, Model m) = m.conf is done;
NestedWord nesting(Msg _, start[Form] _, Model m) {
  if (running(1, _, nothing(), _, _) := m.conf) {
    return open();
  }
  if (m.conf is done) {
    return close();
  }
  return plain();
}


Model migrateModel(start[Form] _, start[Form] newCode, Model oldM){
  assert oldM.conf is done;
  Env e = initialEnv(newCode);
  Model newM = model(e, schemaOf(e), initialDisplay(newCode), initialPrompt(newCode), questionOrder(newCode), done());
  newM.env = migrateRecord(oldM.env,newM.schema);
  newM.conf = startPass(newCode, (), 1);
  return next(newM);
}

list[Msg] migrateMsgs(start[Form] _, start[Form] _, Model _, Model _, msg:startForm())
  = [msg];

list[Msg] migrateMsgs(start[Form] _, start[Form] _, Model _, Model _, msg:doStep())
  = [msg];

list[Msg] migrateMsgs(start[Form] _, start[Form] _, Model oldM, Model newM, msg:updateQuestion(str q, str v))
  = migrateAnswer(oldM.schema, newM.schema, q, v);


public DSLContract[Model,start[Form]] smallStepContract = dslcontract(
  #start[Form],
  #value, // #Model crashes the interpreter (Maybe[Item]): no state edit, rascal/typepal bug to fix
  init,
  update,
  myView,
  safePoint = safePoint,
  nesting = nesting,
  migrateModel = migrateModel,
  migrateMsg = migrateMsgs
);

App[STModel[Model,start[Form]]] QLSmallStepSpaceTimeApp()
  = spacetime("QLSmallStep", example(), smallStepContract, staticRoot,
              imageDir = demos + "ql/images/",
              autoDraft = false);
