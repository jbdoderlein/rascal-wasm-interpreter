module spacetime::demo::logo::SSEnv

extend spacetime::demo::logo::SSApp;
import spacetime::demo::logo::Diff;
import spacetime::lib::alignment::EditDistance;

bool safePoint(start[Logo] _, Model m) = m.k == None();

NestedWord nesting(updateVar(_,_), start[Logo] _, Model m) = m.k == None() ? plain() : open();
NestedWord nesting(doStep(), start[Logo] _, Model m) = m.k == None() ? close() : plain();


void compare(start[Logo] oldL, start[Logo] newL, Model before, Model after) {
    div(class("logo-toolbar"), () {
      map[str,tuple[int,int]] vars = getVars(oldL);
      for(v <- vars){
        p("<v> :");
        input(\type("range"), min("<vars[v][0]>"), max("<vars[v][1]>"), \value("<before.vars[v]>"), readonly(true));
      }
      map[str,tuple[int,int]] newVars = getVars(newL);
      for(v <- newVars){
        p("<v> :");
        Msg(str) varUpdate = partial(updateVar, v);
        input(\type("range"), min("<newVars[v][0]>"), max("<newVars[v][1]>"), \value("<after.vars[v]>"), onChange(varUpdate));
      }
    });
    canvas(() {
        lines(before.canvas & after.canvas, "#023963aa", "1.2"); // Common line
        lines(before.canvas - after.canvas, "#630a02", "1.4"); //Line from before
        lines(after.canvas - before.canvas, "#146302", "1.4"); // Line from after
        turtle(before, "1.4", 4, "#7e0c02", "0.4");
        turtle(after, "1.4", 4, "#197b03", "0.4");
    });
}

Model migrateModel(start[Logo] oldCode, start[Logo] newCode, Model rts){
  map[str,tuple[int,int]] oldVars = getVars(oldCode);
  map[str,tuple[int,int]] newVars = getVars(newCode);

  Model res = init(newCode);
  // sliders kept: keep their value, clamped to the new bounds
  for(v <- (domain(oldVars) & domain(newVars))){
    res.vars[v] = clamp(rts.vars[v], newVars[v]);
  }
  // new sliders replacing a literal: start from that literal
  map[str,int] promoted = promotedLiterals(oldCode, newCode);
  for(v <- (domain(newVars) - domain(oldVars)), v in promoted){
    res.vars[v] = clamp(promoted[v], newVars[v]);
  }
  return eval(newCode,res);
}


list[Msg] migrateMsg(start[Logo] _, start[Logo] newCode, Model _, Model _, msg:updateVar(str name, str val)){
  int v = toInt(val);
  map[str,tuple[int,int]] newVars = getVars(newCode);
  if(name in newVars && v >= newVars[name][0] && v <= newVars[name][1]){
    return [msg];
  } else {
    return [];
  }
}

list[Msg] migrateMsg(start[Logo] _, start[Logo] _, Model _, Model _, msg:doStep()) = [];


AlignMethod align = makeAlignFromRTSDistance(
  bool(Model a,Model b){
    return a.pos==b.pos;
  },
  int(Model a, Model b){
    int dx = a.pos.x - b.pos.x;
    int dy = a.pos.y - b.pos.y;
    return toInt(sqrt(dx * dx + dy * dy));
  },
  int(Model _){
    return 20;
  },
  int(Model _){
    return 20;
  }
);



// public for meta experiment
public DSLContract[Model,start[Logo]] spaceTimeContract = dslcontract(
  #start[Logo],
  #Model,
  init,
  update, 
  myView,
  safePoint = safePoint,
  nesting = nesting,
  compareView=compare,
  migrateModel=migrateModel,
  migrateMsg=migrateMsg,
  align=align
);


App[STModel[Model,start[Logo]]] spacetimeLogo()
  = spacetime("Logo", example(), spaceTimeContract, staticRoot,
              imageDir = demos + "logo/images/");
