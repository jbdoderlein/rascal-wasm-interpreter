module demo::DrAmbiguity

// Start Dr Ambiguity on an ambiguous expression grammar.
// The application runs unchanged from libraries/drambiguity.
import analysis::grammars::dramb::DrAmbiguity;
import analysis::grammars::dramb::Model;
import salix::App;

syntax E = "e" | E "+" E;

App[Model] main() = drAmbiguity(#E, "e+e+e");
