@bootstrapParser
module util::Reflective
import lang::rascal::\syntax::Rascal;

@javaClass{org.rascalmpl.library.util.Reflective}
public java str getLineSeparator();
@javaClass{org.rascalmpl.library.util.Reflective}
public java bool inCompiledMode();
@javaClass{org.rascalmpl.library.util.Reflective}
public java start[Module] parseModuleWithSpaces(loc location);
public lang::rascal::\syntax::Rascal::Module parseModule(loc location) = parseModuleWithSpaces(location).top;
@javaClass{org.rascalmpl.library.util.Reflective}
public java lrel[str result, str out, str err] evalCommands(list[str] command, loc org);
