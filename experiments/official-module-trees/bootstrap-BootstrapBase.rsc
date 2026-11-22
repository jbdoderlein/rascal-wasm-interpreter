@bootstrapParser
module BootstrapBase
import ParseTree;
syntax Letter = item: "x";
int answer()=42;
str explicitParse()="<parse(#Letter,"x")>";
