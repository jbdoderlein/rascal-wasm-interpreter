module deps::Types
import Type;
alias Count = int;
alias Sequence[&T] = list[&T];
data Box[&T] = box(&T item);
data Recursive = end() | next(Recursive tail);
