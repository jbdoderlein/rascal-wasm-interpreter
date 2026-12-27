@synopsis{Write the function names of each library module. scripts/package-maven-plugin.py --names runs this.}
module rascalwasm::Names

import rascalwasm::Syntax;
import lang::rascal::\syntax::Rascal;
import util::Reflective;
import util::FileSystem;
import IO;
import List;
import Set;

int main(list[str] args) {
  list[str] rows = [];
  for (loc f <- sort(find(|file:///| + args[0], "rsc"))) {
    m = parseModule(f);
    names = {plain(d.signature.name) | d <- functions(m), !(d.visibility is \private)};
    rows += intercalate("\t", [plain(m.header.name)] + sort(names));
  }
  writeFile(|file:///| + args[1], intercalate("\n", rows) + "\n");
  return 0;
}
