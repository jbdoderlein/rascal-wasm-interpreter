module spacetime::meta::ControlMeta

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::core::Trace;
import spacetime::meta::Meta;

import salix::Core;
import salix::App;
import ParseTree;
import util::Maybe;

// A SpaceTime of SpaceTime whose code chooses how the inner one works: each line picks,
// for a part of the inner contract, one of the options the DSL offers. `default` is
// always the inner contract's own, and so is a part no line chooses for.
//
//   migrateModel = reset

layout ControlLayout = [\ \t\n\r]* !>> [\ \t\n\r];

lexical ControlName = [a-zA-Z][a-zA-Z0-9_]* !>> [a-zA-Z0-9_];

lexical Choice = "migrateModel" | "migrateMsg" |  "align";

start syntax Control = ControlChoice* choices;

syntax ControlChoice = Choice part "=" ControlName option;

alias MigrateModel[&RTS,&Code] = &RTS(&Code, &Code, &RTS);
alias MigrateMsg[&RTS,&Code] = list[Msg](&Code, &Code, &RTS, &RTS, Msg);
alias Align[&RTS,&Code] = rel[int,int](Trace[&RTS, Msg, &Code], Trace[&RTS, Msg, &Code],
                                        list[int], list[int], rel[int, int], map[Msg, Maybe[list[Msg]]]);

DSLContract[STModel[&RTS,&Code], start[Control]] controlContract(
    &Code initCode, DSLContract[&RTS,&Code] inner,
    map[str, MigrateModel[&RTS,&Code]] migrateModels = (),
    map[str, MigrateMsg[&RTS,&Code]] migrateMsgs = (),
    map[str, Align[&RTS,&Code]] aligns = ()) {

  migrateModels["default"] = inner.migrateModel;
  migrateMsgs["default"] = inner.migrateMsg;
  aligns["default"] = inner.align;

  map[str, set[str]] offered = (
    "migrateModel": migrateModels<0>,
    "migrateMsg": migrateMsgs<0>,
    "align": aligns<0>
  );

  DSLContract[&RTS,&Code] configure(start[Control] code) {
    DSLContract[&RTS,&Code] c = inner;
    for (ControlChoice ch <- code.top.choices) {
      str opt = "<ch.option>";
      switch ("<ch.part>") {
        case "migrateModel": c.migrateModel = migrateModels[opt];
        case "migrateMsg": c.migrateMsg = migrateMsgs[opt];
        case "align": c.align = aligns[opt];
      }
    }
    return c;
  }

  bool typeCheck(start[Control] code)
    = !any(ControlChoice ch <- code.top.choices, "<ch.option>" notin offered["<ch.part>"]);

  DSLContract[STModel[&RTS,&Code], start[Control]] c = metaContract(#start[Control],
    STModel[&RTS,&Code](start[Control] code) { return wrapModel(initCode, configure(code))(); },
    configure);
  c.typeCheck = typeCheck;
  return c;
}

start[Control] defaultControl() = (start[Control])
`migrateModel = default
'migrateMsg = default
'align = default`;

@synopsis{The SpaceTime web app around a DSL, under a SpaceTime whose code chooses the DSL's contract.}
App[STModel[STModel[&RTS,&Code], start[Control]]] spacetimeControl(str appId,
                          &Code startingCode,
                          DSLContract[&RTS, &Code] dslContract,
                          loc static,
                          list[str] addCss = [],
                          map[str, MigrateModel[&RTS,&Code]] migrateModels = (),
                          map[str, MigrateMsg[&RTS,&Code]] migrateMsgs = (),
                          map[str, Align[&RTS,&Code]] aligns = (),
                          start[Control] control = defaultControl())
  = spacetime(appId,
      control,
      controlContract(startingCode, dslContract,
        migrateModels = migrateModels, migrateMsgs = migrateMsgs, aligns = aligns),
      static,
      addCss = [metaCss] + addCss);

@synopsis{The SpaceTime web app around the SpaceTime web app around a DSL: its contract is the
DSL's own, as the outer code (empty) chooses nothing.}
App[STModel[STModel[&RTS,&Code], start[Control]]] spacetime2(str appId,
                          &Code startingCode,
                          DSLContract[&RTS, &Code] dslContract,
                          loc static,
                          list[str] addCss = [])
  = spacetimeControl(appId, startingCode, dslContract, static,
      addCss = addCss,
      control = parse(#start[Control], ""));
