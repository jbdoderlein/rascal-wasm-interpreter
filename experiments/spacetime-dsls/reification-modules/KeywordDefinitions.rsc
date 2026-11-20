module KeywordDefinitions
import ParseTree;
public data Eleven = eleven(int safePoint = 0, int compareView = 0, int nesting = 0, int migrateModel = 0, int migrateMsg = 0, int align = 0, int typeCheck = 0, int parser = 0, int printer = 0, int parseRegion = 0, int editor = 0);
public data Collision = collision(int Aa=0, int BB=0, int a=0, int q=0, int z=0);
public data Common(int Aa=0, int a=0) = common(int BB=0, int q=0, int z=0) | sibling(int local=0);
public data ReversedCommon(int BB=0, int q=0, int z=0) = reversedCommon(int Aa=0, int a=0);
public data Size12 = size12(int k0=0, int k1=0, int k2=0, int k3=0, int k4=0, int k5=0, int k6=0, int k7=0, int k8=0, int k9=0, int k10=0, int k11=0);
public data Size13 = size13(int k0=0, int k1=0, int k2=0, int k3=0, int k4=0, int k5=0, int k6=0, int k7=0, int k8=0, int k9=0, int k10=0, int k11=0, int k12=0);
public data Size24 = size24(int k0=0, int k1=0, int k2=0, int k3=0, int k4=0, int k5=0, int k6=0, int k7=0, int k8=0, int k9=0, int k10=0, int k11=0, int k12=0, int k13=0, int k14=0, int k15=0, int k16=0, int k17=0, int k18=0, int k19=0, int k20=0, int k21=0, int k22=0, int k23=0);
public data Size25 = size25(int k0=0, int k1=0, int k2=0, int k3=0, int k4=0, int k5=0, int k6=0, int k7=0, int k8=0, int k9=0, int k10=0, int k11=0, int k12=0, int k13=0, int k14=0, int k15=0, int k16=0, int k17=0, int k18=0, int k19=0, int k20=0, int k21=0, int k22=0, int k23=0, int k24=0);
public data Generic[&T](list[&T] history=[]) = leaf(&T item, &T(&T) transform = &T(&T x) { return x; }) | branch(list[Generic[&T]] children, int( Generic[&T]) inspect = int(Generic[&T] _) { return 0; });
public data Recursive = recursive(list[Recursive] children, int(Recursive) inspect = int(Recursive _) { return 0; }, list[Recursive] more = []);
public data Defaults = defaults(int first = 1 / 0, str second = "");
public data Collision9 = collision9(int AaAaAaAa=0, int AaAaAaBB=0, int AaAaBBAa=0, int AaAaBBBB=0, int AaBBAaAa=0, int AaBBAaBB=0, int AaBBBBAa=0, int AaBBBBBB=0, int BBAaAaAa=0);
public data Collision10 = collision10(int AaAaAaAa=0, int AaAaAaBB=0, int AaAaBBAa=0, int AaAaBBBB=0, int AaBBAaAa=0, int AaBBAaBB=0, int AaBBBBAa=0, int AaBBBBBB=0, int BBAaAaAa=0, int BBAaAaBB=0);
public data Collision11 = collision11(int AaAaAaAa=0, int AaAaAaBB=0, int AaAaBBAa=0, int AaAaBBBB=0, int AaBBAaAa=0, int AaBBAaBB=0, int AaBBBBAa=0, int AaBBBBBB=0, int BBAaAaAa=0, int BBAaAaBB=0, int BBAaBBAa=0);
public data MixedCapacity(int c0=0, int c1=0, int c2=0, int c3=0, int c4=0, int c5=0, int c6=0, int c7=0, int c8=0, int c9=0, int c10=0, int c11=0) = mixedCapacity(int x0=0, int x1=0, int x2=0, int x3=0, int x4=0, int x5=0, int x6=0, int x7=0, int x8=0, int x9=0, int x10=0, int x11=0, int x12=0);
public data Distributed(int Aa=0) = base();
public data Distributed = extra(int BB=0);
