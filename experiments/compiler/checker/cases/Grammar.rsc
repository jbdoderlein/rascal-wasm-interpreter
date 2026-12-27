module Grammar

syntax A = B "x" | C;
syntax A = a: Undefined;
syntax E = E "+" E > E "*" F;
lexical L = [a-z]+ | L;
syntax P[&T] = &T "," &T;
syntax Q = P[A] | P[A, A] | "q" X;
data A = a(int n);
