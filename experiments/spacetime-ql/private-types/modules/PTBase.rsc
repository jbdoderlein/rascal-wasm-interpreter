module PTBase
private alias Count = int;
private alias Bag[&T] = list[&T];
private alias Columns = tuple[map[int,int] grp, map[int,set[int]] members, map[int,int] col, map[int,set[tuple[int,int]]] succ];
private data Hidden = hidden(int n);
private data SecretBox[&T] = secretBox(&T item);
private data Token;
public Count increment(Count x) = x + 1;
public Bag[&T] identity(Bag[&T] xs) = xs;
private Count helper(Count x) = x + 2;
public Count localUse(Count x) = helper(x);
public int column(Columns c, int key) = c.col[key];
public Hidden makeHidden(int n) = hidden(n);
public SecretBox[&T] makeBox(&T x) = secretBox(x);
public int ordinary = 7;
private int secretVariable = 9;
