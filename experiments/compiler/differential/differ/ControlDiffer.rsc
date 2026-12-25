module ControlDiffer
import IO;
int doBreakOuter() { int r = 0; outer: for (i <- [1,2,3]) { do { r += 1; break outer; } while (false); r += 10; } return r; }
int doContinueOuter() { int r = 0; outer: for (i <- [1,2,3]) { do { r += 1; if (r < 9) continue outer; r += 100; } while (r < 5); r += 10; } return r; }
// > doBreakOuter();
// > doContinueOuter();
