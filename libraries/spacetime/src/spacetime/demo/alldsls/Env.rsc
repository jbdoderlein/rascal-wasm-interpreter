module spacetime::demo::alldsls::Env

// Every DSL of the demos on one trace.

import spacetime::VM;
import spacetime::meta::Compose;
import spacetime::demo::Demo;

import salix::App;
import salix::HTML;

import spacetime::demo::itlogo::Env;
import spacetime::demo::clock::Env;
import spacetime::demo::ql::Env;
import spacetime::demo::kata::Env;
import spacetime::demo::minim::Env;
import spacetime::demo::sml::Env;
import spacetime::demo::callysto::Env;

// All the demos define `spaceTimeContract` and `example`: refer to them qualified.

list[Part] allDSLs() = [
  dsl("logo", spacetime::demo::itlogo::Env::spaceTimeContract, spacetime::demo::itlogo::Env::example()),
  dsl("clock", spacetime::demo::clock::Env::spaceTimeContract, spacetime::demo::clock::Env::example(),
       subs = spacetime::demo::clock::Env::subs),
  dsl("ql", spacetime::demo::ql::Env::spaceTimeContract, spacetime::demo::ql::Env::example()),
  dsl("kata", spacetime::demo::kata::Env::spaceTimeContract, spacetime::demo::kata::Env::example()),
  dsl("minim", spacetime::demo::minim::Env::spaceTimeContract, spacetime::demo::minim::Env::example()),
  dsl("sml", spacetime::demo::sml::Env::spaceTimeContract, spacetime::demo::sml::Env::example()),
  dsl("callysto", spacetime::demo::callysto::Env::spaceTimeContract, spacetime::demo::callysto::Env::example())
];

void grid(map[str, void()] views) {
  div(style(("display": "grid", "grid-template-columns": "repeat(auto-fill, minmax(320px, 1fr))", "gap": "12px")), () {
    for (str n <- ["logo", "clock", "ql", "kata", "minim", "sml", "callysto"]) {
      div(class("st-part"), style(("border": "1px solid var(--st-border)", "border-radius": "6px", "padding": "8px")), () {
        div(class("st-part-label"), n);
        views[n]();
      });
    }
  });
}

App[STModel[list[value], list[value]]] allDSLsApp()
  = spacetimeCompose("AllDSLs", allDSLs(), staticRoot,
                     assemble = grid,
                     addCss = ["/spacetime/demo/kata/kata.css", "/spacetime/demo/callysto/callysto.css"]);
