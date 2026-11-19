module deps::Leaf
import deps::State;
int initialized = mark("leaf");
public int exposed() = 7;
private int hidden() = 9;
public int internalHidden() = hidden();
