module chain::Top
extend chain::Middle;
import IO;
data Exp = mul(Exp l, Exp r);
int eval(mul(l, r)) = eval(l) * eval(r);
str show(Exp e) = eval(e);
void main() { println(eval(mul(lit(1), add(lit(2), lit(3))))); }
