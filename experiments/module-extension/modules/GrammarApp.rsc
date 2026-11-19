module GrammarApp
extend GrammarBase;
import ParseTree;
syntax Atom = "b";
bool accepts() = parse(#Atom, "a") != parse(#Atom, "b");
