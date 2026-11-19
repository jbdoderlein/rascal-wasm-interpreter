module deps::CycleA
import deps::CycleB;
import deps::State;
int a() = 1;
int fromB() = b();
public int initialA = b();
int markedA = mark("cycle-a");
list[str] cycleTrace() = history();
