module FailLabels
// The label of a `fail` must exist, also if a case is the target of the `fail`.
public int unknown(int n) { switch (n) { case 1: { if (n == 1) { fail none; } return 1; } case int _: return 2; } return 3; }
public int unknownLater(int n) { switch (n) { case int k: { if (k > 5) fail none; return 1; } default: return 2; } }
public int inLoop(int n) { for (int i <- [1,2]) { switch (n) { case 1: { fail none; } case int _: return 2; } } return 3; }
public int inCollection(int n) { for (int i <- ({ switch (n) { case 1: { fail none; } case int _: n = 5; } [n]; })) { return i; } return 3; }
public int known(int n) { here: if (n > 0) { switch (n) { case 1: { fail here; } case int _: return 2; } } return 3; }
public int own(int n) { switch (n) { case 1: { fail own; } case int _: return 2; } return 3; }
public default int own(int n) = 4;
public value inVisit(int n) = visit ([n, 2]) { case 1: { fail none; } case int k => k + 10 };
public int inIf(int n) { if (int k <- [n, 3]) { fail none; } else { return 1; } return 2; }
// > unknown(1)
// > unknown(2)
// > unknownLater(6)
// > unknownLater(1)
// > inLoop(1)
// > inCollection(1)
// > known(1)
// > known(2)
// > own(1)
// > own(2)
// > inVisit(1)
// > inIf(1)
