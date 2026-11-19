module spacetime::demo::itlogo::Env

extend spacetime::demo::itlogo::App;

import spacetime::meta::ControlMeta;
import spacetime::lib::alignment::EditDistance;


void compare(start[Logo] _, start[Logo] _, Model before, Model after) {
    toolbar(() { return; });
    canvas(() {
        lines(before.canvas & after.canvas, "#023963aa", "1.2"); // Common line
        lines(before.canvas - after.canvas, "#630a02", "1.4"); //Line from before
        lines(after.canvas - before.canvas, "#146302", "1.4"); // Line from after
        turtle(before, "1.4", 4, "#7e0c02", "0.4");
        turtle(after, "1.4", 4, "#197b03", "0.4");
    });
}

// public for meta experiment
public DSLContract[Model,start[Logo]] spaceTimeContract = dslcontract(
  #start[Logo],
  #Model,
  init,
  update,
  myView, // ffs, namespace thing is so annoying
  compareView=compare
);


App[STModel[Model,start[Logo]]] spacetimeITLogo()
  = spacetime("ITLogo", example(), spaceTimeContract, staticRoot,
              imageDir = demos + "itlogo/images/");

App[STModel[STModel[Model,start[Logo]],start[Control]]] spacetime2ITLogo()
  = spacetime2("ITLogo2", example(), spaceTimeContract, staticRoot);


// Here we defien alternative to test control features

Model resetMigrate(start[Logo] _, start[Logo] _, Model m) = model(<10,10>, 0, m.canvas);
Model hardResetMigrate(start[Logo] _, start[Logo] _, Model _) = model(<10,10>, 0, []);


list[Msg] dropReverseMigrate(start[Logo] _, start[Logo] _, Model _, Model _, Msg m) = (m:=do())?[m]:[];
list[Msg] doubleMigrate(start[Logo] _, start[Logo] _, Model _, Model _, Msg m) = [m,m];

AlignMethod EDAlign1 = makeAlignFromRTSDistance(
  bool(Model m1,Model m2){return m1.pos==m2.pos;},
  int(Model _,Model _){return 10;}, // subst (10 so no susbt ?)
  int(Model _) {return 1;}, //add
  int(Model _) {return 1;}  //delete
);

AlignMethod EDAlign2 = makeAlignFromRTSDistance(
  bool(Model m1,Model m2){return m1.pos==m2.pos;},
  int(Model m1,Model m2){return m1.pos==m2.pos?1:0;}, // subst
  int(Model m1) {return 1;}, //add
  int(Model m1) {return 1;}  //delete
);

App[STModel[STModel[Model,start[Logo]],start[Control]]] controlITLogo()
  = spacetimeControl("ITLogoControl"
    , example()
    , spaceTimeContract
    , staticRoot
    , migrateModels = ("reset": resetMigrate, "hard_reset": hardResetMigrate)
    , migrateMsgs = ("dropReverse": dropReverseMigrate, "double": doubleMigrate)
    , aligns = ("align1": EDAlign1, "align2": EDAlign2));
