module browser::SpacetimeLogo

import Content;
extend spacetime::demo::logo::Env;

Content main() = spacetime("Logo", example(), spaceTimeContract, staticRoot, addCss=[logoCss]);
