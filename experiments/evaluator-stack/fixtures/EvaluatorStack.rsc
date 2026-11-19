module EvaluatorStack

public int n=777;
int ordinary(int n)=n==0 ? 0 : 1+ordinary(n-1);
public int(int) recursiveClosure=int(int n){return n==0 ? 0 : 1+recursiveClosure(n-1);};
int withDefault(int n,int step=n+1)=n==0 ? step : step+withDefault(n-1);
int defaultValue(int n)=n+1;
int calledDefault(int n,int step=defaultValue(n))=n==0 ? step : step+calledDefault(n-1);
int keywordExplicit(int n,int step=1)=n==0 ? step : step+keywordExplicit(n-1,step=step);
&T generic(int n,&T item)=n==0 ? item : generic(n-1,item);
int pattern([])=0;
int pattern([int head,*int tail])=head+pattern(tail);
data Packet=packet(int number,int score=number+1);
int constructorDefault(int n)=n==0 ? packet(n).score : 1+constructorDefault(n-1);

public int() read=int(){return -1;};
int retainAndDescend(int n){
  int captured=n;
  read=int(){return captured;};
  captured+=1;
  return retainAndDescend(n+1);
}
int retainAndSpin(int n){
  int captured=0;
  if(n>0) return retainAndSpin(n-1);
  read=int(){return captured;};
  while(true){captured+=1;}
  return captured;
}
list[int()] makePair(){
  int captured=0;
  return [int(){return captured;},int(){captured+=1;return 1/(captured-1);}];
}

list[value] nestedCollection(int n)=n==0 ? [] : [nestedCollection(n-1)];
int loopBlock(int n){
  int local=n;
  while(local>0){
    { int next=local-1; return 1+loopBlock(next); }
  }
  return 0;
}
