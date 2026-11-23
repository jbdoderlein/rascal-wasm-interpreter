module ReflectiveChecks
import util::Reflective;
import ParseTree;
import lang::rascal::\syntax::Rascal;

loc root=|project://reflective/|;
bool separator() = getLineSeparator() == "\n";
bool interpreterMode() = !inCompiledMode();
bool parsed() {
  start[Module] tree=parseModuleWithSpaces(root+"Valid.rsc");
  return "<tree>" == "  module Valid\nint answer() = 42;\n"
      && tree.top has header && "<tree.top.header.name>" == "Valid"
      && tree.src.uri == (root+"Valid.rsc").uri && tree.src.offset == 0;
}
bool direct() {
  Module tree=parseModule(root+"Valid.rsc");
  return "<tree>" == "module Valid\nint answer() = 42;"
      && tree has header && tree.src.offset == 2;
}
bool sourceRegion() {
  try { parseModuleWithSpaces((root+"Valid.rsc")(0,1)); }
  catch ParseError(loc where): { return where.uri == (root+"Valid.rsc").uri && where.offset == 1 && where.length == 0; }
  return false;
}
bool badInput() {
  try { parseModuleWithSpaces(root+"Invalid.rsc"); }
  catch ParseError(loc where): { return where.uri == (root+"Invalid.rsc").uri && where.offset >= 0; }
  return false;
}
bool missing() {
  try { parseModuleWithSpaces(root+"Missing.rsc"); }
  catch IO(str _): { return true; }
  return false;
}

bool noEvaluation() = "<parseModule(root+"NotExecuted.rsc").header.name>" == "NotExecuted";
bool unicode() = parseModuleWithSpaces(root+"Unicode.rsc").src.length == 32;
