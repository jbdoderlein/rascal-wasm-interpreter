module Fail
import IO;
int doLabelFail() { if (_ <- [1,2,3]) { w: do { fail w; } while (false); } else return 5; return 6; }
default int doLabelFail() = 7;
int tryFail() { if (x <- [1,2,3]) { try { if (x < 3) fail; } catch: ; return x; } return 9; }
int tryFail2() { if (x <- [1,2,3]) { try { fail; } catch: ; return x; } return 9; }
int doNested() { int r = 0; for (i <- [1,2]) { int j = 0; do { j += 1; for (k <- [1,2]) { if (k == j) fail; r += 1; } } while (j < 2); } return r; }
int visitFail() { int r = 0; if (x <- [1,2]) { visit ([x]) { case int n: { r += n; fail; } case int n: r += 10; } if (x == 1) fail; } return r; }
// > doLabelFail();
// > tryFail();
// > tryFail2();
// > doNested();
// > visitFail();
