module ValueProbe

data Term = leaf(int number) | branch(Term left, Term right) | empty();
data Box[&T] = box(&T item);
data Mark = mark(int n, str label="default");
alias Numbers = list[int];
