module demo::Notes

import salix::App;
import salix::Core;
import salix::HTML;
import salix::Index;
import IO;
import String;

alias Model = tuple[list[str] notes, str draft];

data Msg = edit(str text) | add();

Model init() = <[l | l <- readFileLines(|project://rascal-wasm-example/src/main/rascal/demo/notes.txt|), trim(l) != ""], "">;

Model update(Msg msg, Model m) {
  switch (msg) {
    case edit(str text): m.draft = text;
    case add(): m = <m.notes + m.draft, "">;
  }
  return m;
}

void view(Model m) {
  h2("Notes");
  ul(() {
    for (str note <- m.notes) {
      li(note);
    }
  });
  input(\value(m.draft), onInput(edit));
  button(onClick(add()), "Add");
}

App[Model] notesWebApp()
  = webApp(makeApp("notes", init, withIndex("Notes", "notes", view, css = ["/demo/style.css"]), update),
           |project://rascal-wasm-example/src/main/rascal|);
