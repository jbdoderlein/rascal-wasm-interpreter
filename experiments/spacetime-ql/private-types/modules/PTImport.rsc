module PTImport
import PTBase;
private alias LocalCount = Count;
public LocalCount importedAlias(Count x) = increment(x);
public Bag[int] importedGeneric(Bag[int] xs) = identity(xs);
public Hidden importedData(int n) = hidden(n);
public SecretBox[int] importedBox(int n) = secretBox(n);
