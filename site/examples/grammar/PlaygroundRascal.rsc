module PlaygroundRascal

// Print the highlighting tokens of a Rascal module. The official Rascal grammar parses the module.
// This module is separate from Playground, because the Rascal grammar and a user grammar can declare the same nonterminals.
import ParseTree;
import IO;
import lang::rascal::\syntax::Rascal;
import PlaygroundTokens;

void highlight(str input) { println(tokens(parse(#start[Module], input), true)); }
