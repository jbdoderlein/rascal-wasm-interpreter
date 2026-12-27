@synopsis{Report the differences between JVM Rascal and rascal-wasm for one application.}
@description{
The script reads the modules that the application imports. It does not execute them.
Each rule is a function that returns problems. Add a rule to the check function to extend the report.
Do not write backquotes in this module. Rascal then generates a parser, which takes several seconds.
}
module rascalwasm::Check

import rascalwasm::Syntax;
import lang::rascal::\syntax::Rascal;
import util::Reflective;
import ParseTree;
import Exception;
import IO;
import List;
import Map;
import Set;
import String;

@synopsis{A problem that stops the application (blocks), or that can stop a part of it (warns).}
data Problem
  = blocks(str message, loc at)
  | warns(str message, loc at);

@synopsis{What rascal-wasm supports for one library module.}
data Support = support(str error, set[str] missing);

alias Library = map[str, Support];

Library readLibrary(loc file)
  = (name : support(error, toSet(split(",", missing)) - {""})
    | str line <- readFileLines(file), /^<name:[^\t]*>\t[a-z]*\t<error:[^\t]*>\t<missing:.*>$/ := line);

@synopsis{Arguments: library support file, report file, main module, number of project roots, source roots.}
int main(list[str] args) {
  library = readLibrary(file(args[0]));
  roots = [file(a) | a <- args[4..]];
  projectRoots = toInt(args[3]);
  str entry = args[2];

  map[str, loc] found = ();
  map[str, Module] modules = ();
  list[Problem] problems = [];
  list[tuple[str name, loc at]] todo = [<entry, |unknown:///|>];

  while (todo != []) {
    <<name, at>, todo> = pop(todo);
    if (name in found) {
      continue;
    }
    if (name in library) {
      if (library[name].error != "") {
        problems += blocks("Library module <name> is not supported. <library[name].error>", at);
      }
      continue;
    }
    if (just <- [r + "<replaceAll(name, "::", "/")>.rsc" | r <- roots, exists(r + "<replaceAll(name, "::", "/")>.rsc")]) {
      found[name] = just;
      try {
        m = parseModule(just);
        modules[name] = m;
        todo += [<n, i.at> | i <- imports(m), n := i.name];
      }
      catch ParseError(loc l): problems += blocks("The module has a syntax error.", l);
    }
    else {
      problems += blocks("Module <name> is not available in rascal-wasm or in the project dependencies.", at);
    }
  }

  declared = {plain(f.signature.name) | n <- modules, f <- functions(modules[n])};
  for (n <- sort(domain(modules))) {
    inProject = any(r <- roots[..projectRoots], startsWith(found[n].path, r.path));
    problems += check(modules[n], library, declared, inProject);
  }

  writeFile(file(args[1]), intercalate("\n",
    ["module\t<n>\t<found[n].path>" | n <- sort(domain(found))] + [row(p) | p <- dup(problems)]) + "\n");
  return 0;
}

loc file(str path) = |file:///| + path;

str row(Problem p) {
  hasLine = p.at.begin?;
  return "<getName(p)>\t<p.at.scheme == "unknown" ? "" : p.at.path>\t<hasLine ? p.at.begin.line : 0>\t<p.message>";
}

str getName(blocks(_, _)) = "blocks";
str getName(warns(_, _)) = "warns";

list[tuple[str name, loc at]] imports(Module m)
  = [<plain(i.\module.name), i@\loc> | Import i <- m.header.imports, i is \default || i is \extend];

list[Problem] check(Module m, Library library, set[str] declared, bool inProject)
  = javaFunctions(m)
  + unsupportedSyntax(m)
  + missingFunctions(m, library, declared)
  + (inProject ? localFiles(m) : []);

@synopsis{Java functions have no implementation in the browser.}
list[Problem] javaFunctions(Module m) {
  found = [f | f <- functions(m), FunctionModifier x <- f.signature.modifiers.modifiers, x is java];
  if (found == []) {
    return [];
  }
  names = intercalate(", ", dup([plain(f.signature.name) | f <- found]));
  return [blocks("Java functions cannot run in the browser: <names>.", found[0].signature@\loc)];
}

@synopsis{Syntax that the rascal-wasm parser rejects. Remove a rule when the parser accepts the syntax.}
list[Problem] unsupportedSyntax(Module m)
  = [blocks("A block closure cannot have a parameter with a qualified type: <p>.", p@\loc)
    | /Expression e := m.body, e is voidClosure, /Pattern p := e.parameters, p is typedVariable, contains("<p.\type>", "::")];

@synopsis{Calls to library functions that JVM Rascal has and rascal-wasm does not have.}
list[Problem] missingFunctions(Module m, Library library, set[str] declared) {
  missing = (f : i.name | i <- imports(m), i.name in library, f <- library[i.name].missing, f notin declared);
  if (missing == ()) {
    return [];
  }
  return [warns("Function <n> of module <missing[n]> is not available in rascal-wasm.", e@\loc)
    | /Expression e := m.body, e is callOrTree, n := last(split("::", plain(e.expression))), n in missing];
}

@synopsis{The browser cannot read files of the local computer.}
list[Problem] localFiles(Module m)
  = [warns("The browser cannot access local files: <l>", l@\loc)
    | /LocationLiteral l := m.body, /^\|(cwd|home|file):/ := "<l>"];
