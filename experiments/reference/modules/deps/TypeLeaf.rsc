module deps::TypeLeaf
alias LeafAlias = int;
alias LeafList[&T] = list[&T];
data LeafADT = leafValue(int n);
LeafADT makeLeaf() = leafValue(1);
public int leafPublic = 3;
