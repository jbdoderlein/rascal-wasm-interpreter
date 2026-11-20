module MatchingGrammar
layout WS=[\ ]* !>> [\ ];
lexical Id=[a-zA-Z]+;
syntax Class="class" Id name;
start syntax Kata=Class* classes;
Class findClass(Id c,start[Kata] k)=klass
    when Class klass <- k.top.classes, c := klass.name;
