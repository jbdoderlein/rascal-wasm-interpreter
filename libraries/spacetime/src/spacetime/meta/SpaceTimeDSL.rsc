module spacetime::meta::SpaceTimeDSL

// `extend` (not `import`): grammar rules of imported modules are not visible
// transitively, so `#start[SpaceTimeDSL]` taken from another module would miss
// FunctionBody & co. We also reuse Rascal's LAYOUTLIST rather than
// lang::std::Layout, so only one layout is in scope.
// Our nonterminals are prefixed with ST: this module extends the Rascal grammar,
// which already has `Header`, `Field`, `Body`...
extend lang::rascal::\syntax::Rascal;
extend lang::std::Id;

// A spacetime program describes a DSLContract: the module of the language (where
// its init, update, view... live), the program to start from, then one line per
// part of the contract. Running it starts SpaceTime on that contract (see
// spacetime::meta::Generate).
start syntax SpaceTimeDSL = "spacetime" Id name "{"
    "language" LocationLiteral language ";"
    STType* types
    "code" LocationLiteral code ";"
    STField* fields
  "}";

// The code and model types of the contract. Each is optional: one not declared is read
// off the first of init, update and view given as an expression.
syntax STType
  = codeType: "syntax" Type declared ";"
  | modelType: "model" Type declared ";"
  ;

// A part of the contract is `default` (the contract's own default), a Rascal
// expression (e.g. a function of the language module), or the body of a function
// whose parameters are named after the part (see `signatures` in Generate).
syntax STField
  = field: STFieldName name ":" STValue val ";"
  | editDistance: "align" ":" "editDistance" "{" STEditPart* parts "}" ";"
  ;

syntax STEditPart = STEditName name ":" STValue val ";";

syntax STValue
  = \default: "default"
  | body: "rascal" FunctionBody body
  | expr: Expression expr
  ;

lexical STFieldName
  = "init" | "update" | "view"
  | "safePoint" | "compareView" | "nesting"
  | "migrateModel" | "migrateMsg" | "align" | "migrateWithHistory"
  | "typeCheck" | "parser" | "printer" | "parseRegion" | "editor"
  ;

lexical STEditName = "equal" | "subst" | "add" | "remove";
