module deps::ExtendA
import deps::Shared;
data Message = first(int n);
Message makeFirst() = first(1);
bool acceptsFirst(Message m) = m is first;
