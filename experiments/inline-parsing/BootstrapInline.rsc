@bootstrapParser
module BootstrapInline
import ParseTree;
syntax Module=local:"@@";
Module make()=[Module] "module DummyModule";
bool fixedGrammar()=make() has header && "<make().header.name>"=="DummyModule";
bool ordinaryExplicitParsing()="<parse(#Module,"@@")>"=="@@";
