module chain::Base
data Exp = lit(int n);
default int eval(Exp e) = 0;
int eval(lit(n)) = n;
private int hidden() = 1;
