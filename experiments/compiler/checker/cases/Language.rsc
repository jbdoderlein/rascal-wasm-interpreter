module Language

import ParseTree;

layout Space = [\ \t\n]* !>> [\ \t\n];
lexical Id = ([a-z] !<< [a-z][a-z0-9]* !>> [a-z0-9]) \ Reserved;
lexical Num = [0-9]+ !>> [0-9];
keyword Reserved = "if" | "then" | "end";
start syntax Program = program: Statement+ statements;
syntax Statement = assign: Id name ":=" Exp value ";" | cond: "if" Exp test "then" {Statement ";"}* body "end";
syntax Exp = var: Id | number: Num | bracket "(" Exp ")"
  > left (mul: Exp l "*" Exp r | div: Exp l "/" Exp r)
  > left (add: Exp l "+" Exp r | right sub: Exp l "-" Exp r)
  > non-assoc eq: Exp "==" Exp;

data ADT = program(list[value] items);

int eval((Exp)`<Num n>`) = 1;
int eval((Exp)`<Exp a> + <Exp b>`) = eval(a) + eval(b);
int eval((Exp)`<Exp a> * <Id b>`) = eval(a) * eval(b);
default int eval(Exp e) = 0;
start[Program] parseProgram(str text) = parse(#start[Program], text);
list[str] names(Program p) = ["<name>" | /(Statement)`<Id name> := <Exp _>;` := p];
str wrongField(Statement s) = s.unknown;
bool wrongPattern(Exp e) = (Statement)`if <Exp c> then end` := e;
