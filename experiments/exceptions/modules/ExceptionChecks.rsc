module ExceptionChecks

public int trace=0;
data Problem=problem(str reason);
int raiseInt(){throw 7;}
int raiseProblem(){throw problem("zero");}
bool typedCatch(){try{raiseInt();}catch str _:return false;catch int n:return n==7;return false;}
bool defaultCatch(){try{throw [1,2];}catch:return true;return false;}
bool constructorCatch(){try{raiseProblem();}catch problem(str reason):return reason=="zero";return false;}
bool orderedCatch(){try{throw 2;}catch int n:return n==2;catch:return false;return false;}
bool nestedCatch(){try{try{throw 2;}catch str _:return false;}catch int n:return n==2;return false;}
bool handlerThrows(){try{try{throw 1;}catch int _:throw "second";catch:return false;}catch str s:return s=="second";return false;}
int returnFinally(){trace=0;try{return 4;}catch:return -1;finally{trace=9;}}
int overrideReturn(){try{return 4;}catch:return -1;finally{return 8;}}
int overrideThrow(){try{throw 4;}catch str _:return -1;finally{return 8;}}
bool throwFinally(){try{try{return false;}catch:return false;finally{throw 9;}}catch int n:return n==9;return false;}
bool normalFinally(){trace=0;try{trace=1;}catch:trace=-1;finally{trace+=2;}return trace==3;}
bool caughtFinally(){trace=0;try{throw 3;}catch int n:trace=n;finally{trace+=2;}return trace==5;}
bool uncaughtFinally(){trace=0;try{try{throw 3;}catch str _:trace=-1;finally{trace=4;}}catch int n:return n==3&&trace==4;return false;}
bool breakFinally(){trace=0;while(true){try{break;}catch:trace=-1;finally{trace+=1;}}return trace==1;}
bool continueFinally(){trace=0;int n=0;while(n<3){n+=1;try{continue;}catch:trace=-1;finally{trace+=1;}}return trace==3;}
bool finallyOverridesBreak(){trace=0;while(true){try{break;}catch:trace=-1;finally{return true;}}return false;}
bool catchBacktracking(){trace=0;try{throw [1,2];}catch [*int prefix,*int suffix]:{trace+=1;if(prefix==[1])return suffix==[2];fail;}return false;}
bool catchFailNext(){try{throw 2;}catch int n:{fail;}catch int n:return n==2;return false;}
bool catchBecomes(){try{throw <1,"x">;}catch whole:<int n,str text>:return whole==<1,"x">&&n==1&&text=="x";return false;}
bool capturedCatch(){int() result=int(){return -1;};try{throw 7;}catch int n:result=int(){return n;};return result()==7;}
bool missingBinding(){try{throw 7;}catch int onlyHere:;return onlyHere==7;}
bool catchIndex(){try{[1][8];}catch IndexOutOfBounds(int i):return i==8;catch:return false;return false;}
bool catchKey(){try{("yes":1)["no"];}catch NoSuchKey(value key):return key=="no";catch:return false;return false;}
str divisionMessage(){try{1/0;}catch ArithmeticException(str message):return message;return "none";}
bool catchAssert(){try{assert false;}catch AssertionFailed():return true;catch:return false;return false;}
bool catchAssertLabel(){try{assert false:"label";}catch AssertionFailed(str label):return label=="label";catch:return false;return false;}
bool genericRuntime(){try{[1][8];}catch e:return e.index==8;return false;}
bool catchStatic(){try{unknownName;}catch:return false;return true;}
bool finallyStatic(){try{unknownName;}catch:return false;finally{return true;}}
int uncaught(){throw problem("uncaught");}
bool catchNoMatch(){try{throw 4;}catch str _:return false;return true;}
bool throwUndefined(){try{raiseInt();}catch int _:return (raiseInt()?9)==9;return false;}
bool defaultHandlerFail(){try{try{throw 1;}catch:fail;catch int _:return false;}catch:return false;return true;}
bool ifCatchElse(){trace=0;try{throw 1;}catch int n:if(n==1)trace=2;else trace=3;return trace==2;}
bool finallyIfElse(){trace=0;try{trace=1;}catch:trace=-1;finally if(true)trace=2;else trace=3;return trace==2;}

public int() saved=int(){return -1;};
void keepCatchClosure(){try{throw 12;}catch int n:saved=int(){return n;};}
bool useCatchClosure()=saved()==12;
void keepThrownClosure(){int n=13;try{throw int(){return n;};}catch int() action:saved=action;}
bool useThrownClosure()=saved()==13;
bool shadowCatch(){int n=4;try{throw 7;}catch int n:return n==7;return false;}

int declaredThrows() throws Problem {throw 5;}
int unknownThrows() throws NotDeclared {return 3;}
bool throwsAnnotation(){try{declaredThrows();}catch int n:return n==5;return false;}
