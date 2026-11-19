module deps::UseShared
import deps::Shared;
import deps::ExtendA;
import deps::ExtendB;
import Type;
bool sharedIdentity() = echo(makeFirst()) == first(1) && echo(makeSecond()) == second("x");
bool sharedPatterns() = Message m := makeFirst() && acceptsFirst(m) && !acceptsSecond(m);
type[Message] combinedType() = #Message;
bool sameReified() = sharedType() == #Message;
bool sharedAlternatives() = /label("first",_) := #Message.definitions && /label("second",_) := #Message.definitions;
