module PTQualified
import PTBase;
public PTBase::Count qualifiedAlias(PTBase::Count x) = PTBase::increment(x);
public PTBase::Bag[int] qualifiedGeneric(PTBase::Bag[int] xs) = xs;
public PTBase::Hidden qualifiedData(int n) = PTBase::hidden(n);
public PTBase::SecretBox[int] qualifiedBox(int n) = PTBase::secretBox(n);
