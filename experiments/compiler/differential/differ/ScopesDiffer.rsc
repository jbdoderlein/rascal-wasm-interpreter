module ScopesDiffer
import IO;
import List;
int elseAssign() { if (false) ; else x = 1; return x; }
int elseDeclare() { if (false) ; else int x = 1; return x; }
int forDeclare() { for (i <- [1,2]) int x = i; return 1; }
int doDeclare() { do int x = 1; while (false); return x; }
// > elseAssign();
// > elseDeclare();
// > forDeclare();
// > doDeclare();
