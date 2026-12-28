module Notes
// A Salix application that reads project files and has events with errors.
import salix::App;
import salix::Core;
import salix::HTML;
import salix::Index;
import IO;
import List;
import String;

alias Model = tuple[list[str] notes, int starts];

// The program reads this file when it starts.
str content = readFile(|project://notes/files/notes.txt|);
int starts = 0;

data Msg
  = add(str note)
  | remove(int at)
  | reload(str file)
  | loop()
  | recurse()
  | failure()
  | outside()
  | sorted(bool up);

App[Model] notesWebApp() {
  starts += 1;
  println("start <starts>");
  return webApp(makeApp("notes", init, withIndex("Notes", "notes", view), update), |project://notes/files|);
}
App[Model] missingWebApp() {
  readFile(|project://notes/files/missing.txt|);
  return notesWebApp();
}
App[Model] loopWebApp() {
  while (true) starts += 1;
  return notesWebApp();
}
int number() = 1;
value anything() = 1;

Model init() = <split("\n", trim(content)), starts>;

int depth(int n) = 1 + depth(n + 1);

Model update(Msg msg, Model m) {
  switch (msg) {
    case add(str note): m.notes += [note];
    case remove(int at): m.notes = delete(m.notes, at);
    case reload(str file): m.notes = split("\n", trim(readFile(|project://notes/files| + file)));
    case loop(): while (true) m.starts += 1;
    case recurse(): m.starts = depth(0);
    case failure(): throw "The note <size(m.notes)> has a problem";
    case outside(): m.notes += [m.notes[size(m.notes)]];
    case sorted(bool up): m.notes = sort(m.notes, bool(str a, str b) { return up ? a < b : b < a; });
  }
  return m;
}

void view(Model m) {
  h2("Notes <m.starts>");
  input(onChange(add));
  input(onChange(reload));
  input(\type("checkbox"), onCheck(sorted));
  ul(() {
    for (int i <- index(m.notes)) {
      li(() {
        text(m.notes[i]);
        button(onClick(remove(i)), "Remove");
      });
    }
  });
  button(onClick(loop()), "loop");
  button(onClick(recurse()), "recurse");
  button(onClick(failure()), "failure");
  button(onClick(outside()), "outside");
}

// The start expression can use a private function.
private Content hiddenWebApp() = notesWebApp();
