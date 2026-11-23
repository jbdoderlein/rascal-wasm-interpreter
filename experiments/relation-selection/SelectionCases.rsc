module SelectionCases
public rel[int a,str b,int c,str d] r={<1,"x",10,"a">,<1,"y",20,"b">,<2,"x",30,"c">,<1,"x",10,"d">};
public lrel[int a,str b,int c] rows=[<1,"x",10>,<1,"x",10>,<2,"x",20>,<1,"y",30>];
public rel[int,str,int] empty={};
public lrel[int,str,int] emptyRows=[];
public rel[set[int],str,int] nested={<{1},"x",7>,<{2},"x",8>};
public int count=0; int key(int x){count=count*10+x;return x;} public rel[int,int,int] numbers={<1,2,3>};
public rel[num,str,int] promoted={<1,"x",7>};
bool commentCatch(){try{throw 1;}catch _: /* ignore when this fails */;return true;}
