module deps::OverloadUse
import deps::OverloadA;
import deps::OverloadB;
bool calls() = choose(1) == "int" && choose("x") == "str";
str sameCall() = same(1);
