module deps::Diamond
import deps::Left;
import deps::Right;
import deps::State;
int initializedDiamond = mark("diamond");
bool diamond() = left() == 7 && right() == 7;
list[str] trace() = history();
