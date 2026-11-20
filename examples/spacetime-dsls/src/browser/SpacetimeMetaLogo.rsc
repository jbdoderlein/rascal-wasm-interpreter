module browser::SpacetimeMetaLogo

import Content;
extend spacetime::demo::logo::Env;
import spacetime::meta::ControlMeta;

Content main() = spacetime2("MetaLogo", example(), spaceTimeContract, staticRoot, addCss=[logoCss]);
