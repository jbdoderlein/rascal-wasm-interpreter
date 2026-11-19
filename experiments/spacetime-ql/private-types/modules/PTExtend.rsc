module PTExtend
extend PTBase;
public Count extendedAlias(Count x) = helper(x);
public Bag[int] extendedGeneric(Bag[int] xs) = identity(xs);
public Hidden extendedData(int n) = hidden(n);
data Token = token(int n);
public Token extendedToken(int n) = token(n);
