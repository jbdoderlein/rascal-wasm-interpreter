module MemoCases
import util::Memo;
int calls=0;
@memo
int basic(int x){ calls+=1; return x+calls; }
bool reuse() = basic(10)==11 && basic(10)==11 && calls==1;
bool distinct() = basic(20)==22 && basic(20)==22 && calls==2;
int kwCalls=0;
@memo={maximumSize(20),expireAfter(minutes=5)}
int kw(int x,int k=0){ kwCalls+=1; return x+k+kwCalls; }
bool keywords() = kw(1)==2 && kw(1)==2 && kw(1,k=0)==3 && kw(1,k=0)==3 && kw(1,k=2)==6 && kwCalls==3;
int errors=0;
@memo
int broken(int x){ errors+=1; throw x; }
bool exceptions(){ try{broken(7);}catch int _: { ; } try{broken(7);}catch int _: { ; } return errors==2; }
int voids=0;
@memo
void action(int x){voids+=1;}
bool voidResults(){action(1);action(1);return voids==1;}
int boundedCalls=0;
@memo=maximumSize(1)
int bounded(int x){boundedCalls+=1;return x;}
bool boundedCache(){bounded(1);bounded(2);bounded(1);return boundedCalls==3;}
int genericCalls=0;
@memo
&T generic(&T x){genericCalls+=1;return x;}
bool numerics() = generic(1)==1 && generic(1.0)==1.0 && generic(1)==1 && genericCalls==2;
int collectionCalls=0;
@memo
int collection(value x){ collectionCalls+=1;return collectionCalls; }
bool collectionKeys() = collection({1,2})==1 && collection({2,1})==1 && collection(("a":1,"b":2))==2 && collection(("b":2,"a":1))==2;
int factories=0;
@memo
int(int) factory(int x){factories+=1;return int(int y){return x+y;};}
bool cachedClosure() = factory(4)(3)==7 && factory(4)(5)==9 && factories==1;
int defaultEffects=0;
int next(){ defaultEffects+=1;return defaultEffects; }
@memo
int defaults(int x=next())=x;
bool keywordDefaults() = defaults()==1 && defaults()==1 && defaultEffects==1;
bool cachedClosureLater() = factory(4)(6)==10 && factories==1;
int uncappedCalls=0;
@memo=maximumSize(0)
int uncapped(int x){uncappedCalls+=1;return x;}
bool zeroMaximum(){uncapped(1);uncapped(2);uncapped(1);return uncappedCalls==2;}
int noExpiryCalls=0;
@memo=expireAfter(seconds=0)
int noExpiry(int x){noExpiryCalls+=1;return x;}
bool zeroExpiry(){noExpiry(1);noExpiry(1);return noExpiryCalls==1;}
int argCalls=0;
@memo
int varargs(int xs...){argCalls+=1;return argCalls;}
str packedVarargs() = "<varargs(1,2)>:<varargs([1,2])>:<varargs(1,2)>:<argCalls>";
MemoExpireConfiguration configure()=maximumSize(2+3);
@memo=configure()
int configured(int x)=x;
bool configurationExpression() = configured(1)==1 && configured(2)==2;
int failures=0;
@memo
int alternate(int n){failures+=1;if(failures==1)fail alternate;return n;}
default int alternate(int n)=0;
bool backtracking() = alternate(7)==0 && alternate(7)==7 && alternate(7)==7 && failures==2;
