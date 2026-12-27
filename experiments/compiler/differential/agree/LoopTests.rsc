module LoopTests
// A jump in the collection or the condition of a loop has a target outside that loop.
public list[int] nextOuter() { list[int] r = []; for (int i <- [1,2]) { for (int x <- ({ if (i == 1) continue; [i]; })) { r += x; } r += 10; } return r; }
public list[int] stopOuter() { list[int] r = []; for (int i <- [1,2,3]) { for (int x <- ({ if (i == 2) break; [i]; })) { r += x; } r += 10; } return r; }
public list[int] second() { list[int] r = []; for (int i <- [1,2]) { for (int y <- [5,6], int x <- ({ if (i == 1, y == 6) continue; [i]; })) { r += x; } r += 10; } return r; }
public list[int] noTarget() { list[int] r = []; for (int x <- ({ if (true) break; [1]; })) { r += x; } r += 10; return r; }
public list[int] whileNoTarget() { list[int] r = []; int n = 0; while (({ n += 1; if (n == 2) continue; n < 4; })) { r += n; } return r; }
public list[int] whileOuter() { list[int] r = []; for (int i <- [1,2,3]) { int n = 0; while (({ n += 1; if (n == i) continue; n < 3; })) { r += n; } r += 10; } return r; }
public list[int] whileStop() { list[int] r = []; for (int i <- [1,2,3]) { int n = 0; while (({ n += 1; if (i == 2) break; n < 3; })) { r += n; } r += 10; } return r; }
public list[int] doOuter() { list[int] r = []; for (int i <- [1,2,3]) { int n = 0; do { n += 1; r += n; } while (({ if (i == 2) continue; n < 2; })); r += 10; } return r; }
public list[int] doStop() { list[int] r = []; int k = 0; do { k += 1; do { r += k; } while (({ if (k == 2) break; false; })); r += 10; } while (k < 4); return r; }
public list[int] doNoTarget() { list[int] r = []; do { r += 1; } while (({ if (true) break; false; })); return r; }
public list[int] labels() { list[int] r = []; outer: for (int i <- [1,2,3]) { inner: for (int x <- ({ if (i == 2) continue outer; [i]; })) { r += x; } r += 10; } return r; }
public list[int] ownLabel() { list[int] r = []; inner: for (int x <- ({ if (true) continue inner; [1]; })) { r += x; } return r; }
public list[int] labeledOuter() { list[int] r = []; outer: for (int i <- [1,2]) { for (int x <- ({ if (i == 1) continue; [i]; })) { r += x; } r += 10; } return r; }
public list[int] failFor() { list[int] r = []; for (int i <- [1,2]) { for (int x <- ({ switch (i) { case 1: r += 7; } fail; [i]; })) { r += x; } r += 10; } return r; }
public int failFunction(int n) { for (int x <- ({ fail; [n]; })) { return x; } return 0; }
public default int failFunction(int n) = -n;
public int failWhile(int n) { while (({ fail; n > 0; })) { return 1; } return 0; }
public default int failWhile(int n) = -n;
public list[value] appended() { return for (int x <- ({ append 7; [1,2]; })) { append x; }; }
public list[value] appendedWhile() { int n = 0; return while (({ n += 1; append -n; n < 3; })) { append n; }; }
public str template() { str r = ""; for (int i <- [1,2,3]) { r += "<for (int x <- ({ if (i == 2) continue; [i]; })) {><x>;<}>"; } return r; }
public list[int] inVisit() { list[int] r = []; for (int i <- [1,2]) { visit ([1,2]) { case int k: { for (int x <- ({ if (k == 1) continue; [k]; })) { r += x; } r += 10; } } r += 20; } return r; }
// > nextOuter()
// > stopOuter()
// > second()
// > noTarget()
// > whileNoTarget()
// > whileOuter()
// > whileStop()
// > doOuter()
// > doStop()
// > doNoTarget()
// > labels()
// > ownLabel()
// > labeledOuter()
// > failFor()
// > failFunction(3)
// > failWhile(3)
// > appended()
// > appendedWhile()
// > template()
// > inVisit()
