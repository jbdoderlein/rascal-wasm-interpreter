module spacetime::demo::polyglot::Env

import spacetime::demo::polyglot::LangA;
import spacetime::demo::polyglot::LangB;

import spacetime::meta::Polyglot;
import spacetime::VM;
import spacetime::meta::Compose;
import spacetime::demo::Demo;

import salix::App;
import salix::HTML;

list[Part] polyglotExample()
    = [
          dsl(
              "minima",
              spacetime::demo::polyglot::LangA::plainContractA,
              spacetime::demo::polyglot::LangA::example()
          ),
          dsl(
              "minimb",
              spacetime::demo::polyglot::LangB::plainContractB,
              spacetime::demo::polyglot::LangB::example()
          )
      ];

void grid(map[str, void()] views) {
    div(
        style(
            (
            "display"               : "grid",                                 
            "grid-template-columns" : "repeat(auto-fill, minmax(320px, 1fr))",
            "gap"                   : "12px"                                  
            )
        ), ( ){
        for (str n <- ["minima", "minimb"]) {
            div(
                class("st-part"),
                style(("border"        : "1px solid var(--st-border)",
                       "border-radius" : "6px",                       
                       "padding"       : "8px"                        )), ( ){
                div(class("st-part-label"), n);
                views[n]();
                });
        }
        });
}

App[STModel[PolyglotModel, list[value]]] polyglotExampleApp()
    = spacetimePolyglotCompose("Polyglot", polyglotExample(), staticRoot, assemble = grid);