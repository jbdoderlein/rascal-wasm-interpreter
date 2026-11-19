module spacetime::meta::Meta

// A SpaceTime of SpaceTime: the model of the outer level is a session of the inner one
// (an STModel), and its code says which contract the inner one runs. Changing that code is
// a code change of the outer level, so at a past state it replays the inner session under
// the new contract. See spacetime::meta::ControlMeta (the code picks options of the
// contract) and spacetime::meta::Debug (the code is the whole contract).

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::view::View;

@synopsis{`m` running `c`. Generic so that the types are bound to those of the values: `m` may
statically be an STModel[value, value], while its field has the contract's own types.}
STModel[&R, &C] withContract(STModel[&R, &C] m, DSLContract[&R, &C] c) {
  m.dslContract = c;
  return m;
}

@synopsis{The contract of a meta level whose code, of type `meta`, gives the contract of the
inner level (`innerOf`); `init` starts the inner session for a given code.}
DSLContract[STModel[&RTS,&Code], &Meta] metaContract(type[&Meta] meta,
    STModel[&RTS,&Code](&Meta) init, DSLContract[&RTS,&Code](&Meta) innerOf)
  = dslcontract(
      meta,
      #STModel[&RTS,&Code], // a session holds functions (its contract): it cannot be typed in
      init,
      STModel[&RTS,&Code](Msg msg, &Meta code, STModel[&RTS,&Code] m) {
        return STUpdate(msg, withContract(m, innerOf(code)));
      },
      void(&Meta _, STModel[&RTS,&Code] m) { STView(m, level = 1); },
      compareView = void(&Meta _, &Meta _, STModel[&RTS,&Code] old, STModel[&RTS,&Code] new) {
        STCompareView(old, new, level = 1);
      },
      migrateModel = STModel[&RTS,&Code](&Meta _, &Meta new, STModel[&RTS,&Code] m) {
        return withContract(m, innerOf(new));
      }
    );

@synopsis{The css of the meta levels, to add to the app's.}
public str metaCss ="/spacetime/meta.css";
