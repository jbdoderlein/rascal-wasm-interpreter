module RepeatedSyntax

import ParseTree;

layout Spaces = [\ ]*;
lexical Token = [a-z];
syntax Item = Token;
syntax Input = items: "[" Item* entries "]";
syntax Alternate = items: "{" Item* entries "}";
syntax Series = series: "[" {Item ","}* entries "]";

int countStar(Item* entries) = (0 | it + 1 | _ <- entries);
int countPlus(Item+ entries) = (0 | it + 1 | _ <- entries);

int countEntries(Tree tree) {
  switch (tree) {
    case Input::\items(Item* entries): return countStar(entries);
    default: return -1;
  }
}

str tokenName(Tree tree) {
  switch (tree) {
    case [Token] /^<letter:[a-z]>$/: return letter;
    default: return "miss";
  }
}

int countSeparated({Item ","}+ entries) = (0 | it + 1 | _ <- entries);
