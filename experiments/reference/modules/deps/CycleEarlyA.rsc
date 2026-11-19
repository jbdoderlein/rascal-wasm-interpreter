module deps::CycleEarlyA
import deps::CycleEarlyB;
int earlyA() = 1;
int throughB() = earlyB();
