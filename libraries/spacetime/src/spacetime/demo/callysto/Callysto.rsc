module spacetime::demo::callysto::Callysto

extend lang::std::Layout;
extend lang::std::Id;

start syntax Notebook = Cell* cells;

syntax Cell = "[" Int id "]" Content content;

syntax Content
    = MarkdownCell
    | PythonCell
    ;

syntax MarkdownCell = "{markdown}" "£" AnyText text "£";

syntax PythonCell = "{python}" "£" AnyText text "£";

lexical Int = [\-]? [0-9]+;
lexical AnyText = ![£]* !>> ![£];// Prioritize longest match to avoid ambiguity
                                 