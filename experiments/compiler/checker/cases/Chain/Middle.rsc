module chain::Middle
extend chain::Base;
data Exp = add(Exp l, Exp r);
int eval(add(l, r)) = eval(l) + eval(r) + hidden();
