module deps::CycleB
import deps::CycleA;
import deps::State;
int b() = 2;
int fromA() = a();
int markedB = mark("cycle-b");
