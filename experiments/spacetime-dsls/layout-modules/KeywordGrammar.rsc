module KeywordGrammar
lexical Identifier = [a-z]+;
keyword Prim = "int" | "bool" | "str";
syntax Reference = Identifier class \ Prim;
