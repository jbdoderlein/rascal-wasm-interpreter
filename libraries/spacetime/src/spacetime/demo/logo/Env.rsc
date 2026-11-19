module spacetime::demo::logo::Env

extend spacetime::demo::logo::App;
import spacetime::demo::logo::Diff;
import util::Maybe;
import Set;



// One row per slider of either side: name | before (read-only) | after | what changed.
// Before is red and after is green, like their lines on the canvas.
void compare(start[Logo] oldL, start[Logo] newL, Model before, Model after) {
  map[str,int] lits = promotedLiterals(oldL, newL);
  div(class("logo-compare"), () {
    div(class("logo-sliders"), () {
      span("");
      span(class("logo-before"), "before");
      span(class("logo-after"), "after");
      span("");
      for(x <- sort(domain(before.sliders) + domain(after.sliders))){
        tuple[str kind, str text] c = change(x, before.sliders, after.sliders, lits);
        span(class("logo-name"), x);
        sliderCell(x, before.sliders, true);
        sliderCell(x, after.sliders, false);
        span(class("logo-change logo-<c.kind>"), c.text);
      }
    });
    canvas(() {
        lines(before.canvas & after.canvas, "#023963aa", "1.2"); // Common line
        lines(before.canvas - after.canvas, "#630a02", "1.4"); //Line from before
        lines(after.canvas - before.canvas, "#146302", "1.4"); // Line from after
        turtle(before, "1.4", 4, "#7e0c02", "0.4");
        turtle(after, "1.4", 4, "#197b03", "0.4");
    });
  });
}

// A slider with its bounds and value, or a dash when this side has no such slider
void sliderCell(str x, map[str,Hole] sliders, bool ro) {
  if (x in sliders, hole(vrange(int lo, int hi), int v) := sliders[x]) {
    div(class(ro ? "logo-cell logo-before" : "logo-cell logo-after"), () {
      span(class("logo-bound"), "<lo>");
      slider(x, sliders[x], ro = ro);
      span(class("logo-bound"), "<hi>");
      span(class("logo-value"), "<v>");
    });
  } else {
    div(class("logo-cell logo-none"), "—");
  }
}

// Kind (for the color) and description of what happened to slider x
tuple[str, str] change(str x, map[str,Hole] bef, map[str,Hole] aft, map[str,int] lits) {
  if (x notin bef) return <"added", x in lits ? "new, was literal <lits[x]>" : "new">;
  if (x notin aft) return <"removed", "removed">;
  list[str] notes = [];
  if (hole(vrange(int lo1, int hi1), int v1) := bef[x], hole(vrange(int lo2, int hi2), int v2) := aft[x]) {
    if (<lo1, hi1> != <lo2, hi2>) notes += ["range <lo1>..<hi1> → <lo2>..<hi2>"];
    if (v1 != v2) notes += ["<v1> → <v2>"];
  }
  return notes == [] ? <"same", ""> : <"changed", intercalate(", ", notes)>;
}

// Slider kept with new bounds, or literal promoted to a slider: clamp into the range
value migrate(vrange(_, _), vrange(int lo, int hi), int v) = clamp(v, <lo, hi>);
value migrate(vint(), vrange(int lo, int hi), int v) = clamp(v, <lo, hi>);

// A new slider that replaces a literal starts from that literal
Maybe[Hole](str, VType) replacedLiteral(start[Logo] oldCode, start[Logo] newCode) {
  map[str,int] lits = promotedLiterals(oldCode, newCode);
  return Maybe[Hole] (str x, VType t) {
    return just(x in lits ? migrate(hole(vint(), lits[x]), t) : newHole(t));
  };
}

Model migrateModel(start[Logo] oldCode, start[Logo] newCode, Model m)
  = eval(newCode, fresh(migrateRecord(m.sliders, schema(newCode),
                                      onAdd = replacedLiteral(oldCode, newCode))));

list[Msg] migrateMsg(start[Logo] oldCode, start[Logo] newCode, Model _, Model _, move(str x, int v)){
  RecordSchema oldS = schema(oldCode);
  RecordSchema newS = schema(newCode);
  if (x in oldS, x in newS, int w := migrate(oldS[x], newS[x], v)) {
    return [move(x, w)];
  }
  return [];
}



// public for meta experiment
public DSLContract[Model,start[Logo]] spaceTimeContract = dslcontract(
  #start[Logo],
  #Model,
  init,
  update,
  myView,
  compareView=compare,
  migrateModel=migrateModel,
  migrateMsg=migrateMsg
);


App[STModel[Model,start[Logo]]] spacetimeLogo()
  = spacetime("Logo", example(), spaceTimeContract, staticRoot,
              imageDir = demos + "logo/images/");
