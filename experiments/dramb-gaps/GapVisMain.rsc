module GapVisMain

import ParseTree;
import GapVisMid;

syntax V = "v";

// The definitions of #V show which syntax definitions this module can see.
set[str] visibleSorts() = {n | sort(str n) <- (#V).definitions};
