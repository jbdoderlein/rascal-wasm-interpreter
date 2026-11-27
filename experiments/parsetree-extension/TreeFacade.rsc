module TreeFacade

extend ParseTree;

lexical Word = [a-z]+;

str own() = "<parse(#Word, "hello")>";
