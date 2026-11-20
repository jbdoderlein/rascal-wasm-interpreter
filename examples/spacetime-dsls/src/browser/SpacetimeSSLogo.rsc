module browser::SpacetimeSSLogo

import Content;
extend spacetime::demo::logo::SSEnv;

Content main() = spacetime("SSLogo", example(), spaceTimeContract, staticRoot, addCss=[logoCss]);
