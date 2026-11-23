module InlineCases
import ParseTree;
import Exception;
import String;
layout Spaces=[\ ]*;
lexical Word=[ab]+;
start syntax Root=root:Word word;
alias RootAlias=Root;
loc resources=|project://inline/|;
bool stringInput() = ([Root] "ab") is root && "<([Root] "ab").word>" == "ab";
bool lexicalInput() = "<[Word] "ab">" == "ab";
bool aliasInput() = ([RootAlias] "ab") is root;
bool startInput() = "<[start[Root]] " ab ">" == " ab ";
int reads=0;
str input(){reads+=1;return "ab";}
bool operandOnce() = ([Root] input()) is root && reads==1;
bool sourceOrigin(){Root tree=[Root] "ab";return endsWith(tree.src.path,"InlineCases.rsc") && tree.src.offset==0 && tree.src.length==2 && tree.src.begin==<1,0> && tree.src.end==<1,2>;}
str expressionPrecedence() = [Word] "a" + "b";
bool resourceInput(){loc source=resources+"input.txt";return ([Root] source) is root;}
bool resourceRegion(){loc source=(resources+"region.txt")(2,2);Word tree=[Word] source;return "<tree>"=="ab" && tree.src.offset==0 && tree.src.uri==(resources+"region.txt").uri;}
tuple[int,int,int,int] rejected(){try{[Root] "c";}catch ParseError(loc where):return <where.offset,where.length,where.begin.line,where.begin.column>;return <-1,-1,-1,-1>;}
bool missingResource(){loc source=resources+"missing.txt";try{Root tree=[Root] source;}catch IO(str _):return true;return false;}
bool staticInputType(){value text="ab";Root tree=[Root] text;return false;}
void argumentBeforeType(){int result=[int] input();}
bool effectsKept()=reads==2;
