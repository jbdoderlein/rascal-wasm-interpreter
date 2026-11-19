module Base
import Helper;
public int count = 1;
private int secret = 7;
private int hidden() = secret;
default int dispatch(value x) = 10;
int inherited(int x) = dispatch(x) + count + hidden() + helper;
int increment() { count += 1; return count; }
alias Number = int;
data Item = item(Number n);
