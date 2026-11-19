module deps::ExtendB
import deps::Shared;
data Message = second(str text);
Message makeSecond() = second("x");
bool acceptsSecond(Message m) = m is second;
