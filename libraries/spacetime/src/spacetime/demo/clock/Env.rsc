module spacetime::demo::clock::Env

extend spacetime::demo::clock::App;


// public for meta experiment
public DSLContract[Model,start[Clock]] spaceTimeContract = dslcontract(
  #start[Clock],
  #Model,
  init,
  update,
  myView // ffs, namespace thing is so annoying
);


App[STModel[Model,start[Clock]]] SpaceTimeClockWebApp()
  = spacetime("Clock", example(), spaceTimeContract, staticRoot,
              subs = subs,
              imageDir = demos + "clock/images/");
