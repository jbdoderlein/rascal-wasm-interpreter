module spacetime::demo::clock::Clock

extend lang::std::Layout;
extend lang::std::Id;

lexical Int = [\-]?[0-9]+;


start syntax Clock = "incr" Int incr;
