module deps::CycleEarlyB
import deps::CycleEarlyA;
int earlyB() = 2;
public int earlyValue = earlyA();
