module FailDiffer
import IO;
int doFailIf() { if (_ <- [1,2,3]) { do { fail; } while (false); } else return 5; return 6; }
default int doFailIf() = 7;
int doFailFor() { int r = 0; for (i <- [1,2,3]) { do { r += i; fail; } while (false); r += 100; } return r; }
default int doFailFor() = 7;
int doFailCase() { switch (3) { case int _: { do { fail; } while (false); return 1; } default: return 2; } return 3; }
default int doFailCase() = 7;
int whileFailIf() { if (_ <- [1,2,3]) { w: while (true) { fail; } } else return 5; return 6; }
default int whileFailIf() = 7;
// > doFailIf();
// > doFailFor();
// > doFailCase();
// > whileFailIf();
