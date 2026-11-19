module spacetime::App

import salix::Core;
import salix::App;
import salix::Index;

import spacetime::VM;
import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::view::View;

@synopsis{Subscriptions of the program at `trace.head`, whatever is selected. None while paused.}
Subs[STModel[&RTS,&Code]] wrapSubs(DSLContract[&RTS,&Code] _, Subs[&RTS] subs) // the contract binds &Code
  = list[Sub] (STModel[&RTS,&Code] m) {
      return m.paused ? [] : mapSubs(Msg::subMessage, m.trace.states[m.trace.head].rts, subs);
    };

@synopsis{The SpaceTime web app around a DSL.}
@description{
  `static` must contain `spacetime/spacetime.css` and `spacetime/layout.js`, i.e. be
  this project's `src/main/rascal`. Session images are saved to `imageDir`.
  With `autoDraft = false`, a code edit waits for the Migrate button.
}
App[STModel[&RTS,&Code]] spacetime(str appId,
                          &Code startingCode,
                          DSLContract[&RTS, &Code] dslContract,
                          loc static,
                          list[str] addCss = [],
                          Subs[&RTS] subs = list[Sub](&RTS _) {return [];},
                          loc imageDir = |cwd:///images/|,
                          bool autoDraft = true)
  = webApp(
      makeApp(appId, wrapModel(startingCode, dslContract, imageDir = imageDir, autoDraft = autoDraft),
        withIndex("SpaceTime", appId, STView, css = ["/spacetime/spacetime.css"]+addCss,
                  scripts = ["/spacetime/layout.js"]), STUpdate
        , subs = wrapSubs(dslContract, subs)
        ),
      static
    );

@synopsis{The DSL alone, as a plain salix app without SpaceTime.}
SalixApp[&RTS] plainApp(str appId, &Code code, DSLContract[&RTS, &Code] dslContract,
                        list[str] css = [],
                        Subs[&RTS] subs = list[Sub](&RTS _) {return [];})
  = makeApp(appId,
      &RTS() { return dslContract.init(code); },
      withIndex(appId, appId, partial(dslContract.view, code), css = css),
      &RTS(Msg msg, &RTS m) { return dslContract.update(msg, code, m); },
      subs = subs);
