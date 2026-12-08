module GapSyntax

syntax E = "e" | E "+" E;
syntax P = "p" | P "-" P | bracket "(" P ")";
