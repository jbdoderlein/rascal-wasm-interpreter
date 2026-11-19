module IDLocal
import IDX;
int f(int x) = 300+x;
int localCall(int x) = f(x);
str importedAlternative() = f("a");
value(value) retain() = f;
tuple[value,int] shadow() { value(value) saved = f; int(int) f = int(int n) { return 900+n; }; return <saved(2),f(2)>; }
