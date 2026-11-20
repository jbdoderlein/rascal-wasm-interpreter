module CommentGrammar
lexical HashComment = "#" [a-z]* "\n";
layout Comments = HashComment*;
start syntax Beta = "c" "d";
