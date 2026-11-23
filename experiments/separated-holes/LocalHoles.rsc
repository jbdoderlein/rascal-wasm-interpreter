module LocalHoles
import ParseTree;
import List;
layout Spaces = [\ \t]*;
lexical Digit = [0-9];
lexical Comma = ",";
syntax Item = digit: Digit digit;
syntax Root = items: "[" {Item ","}* elements "]";
syntax NonEmpty = items: "[" {Item ","}+ elements "]";
syntax NamedSeparator = items: "[" {Item Comma}* elements "]";
syntax Tokens = items: "[" {Digit ","}* elements "]";
bool starNonempty(){Root subject=(Root) `[1, 2,3]`;return (Root) `[<{Item ","}* values>]` := subject && "<values>"=="1, 2,3";}
bool starEmpty(){Root subject=(Root) `[]`;if((Root) `[<{Item ","}* values>]` := subject){Root copy=(Root) `[<{Item ","}* values>]`;return "<values>"=="" && "<copy>"=="[]";}return false;}
bool plusNonempty(){NonEmpty subject=(NonEmpty) `[1,2]`;return (NonEmpty) `[<{Item ","}+ values>]` := subject && "<values>"=="1,2";}
bool reconstruct(){Root subject=(Root) `[1, 2]`;if((Root) `[<{Item ","}* values>]` := subject){Root copy=(Root) `[<{Item ","}* values>]`;return "<copy>"=="[1, 2]";}return false;}
bool namedSeparator(){NamedSeparator subject=(NamedSeparator) `[1,2]`;return (NamedSeparator) `[<{Item Comma}* values>]` := subject && "<values>"=="1,2";}
bool lexicalElements(){Tokens subject=(Tokens) `[1, 2]`;return (Tokens) `[<{Digit ","}* values>]` := subject && "<values>"=="1, 2";}
bool wildcard(){Root subject=(Root) `[1,2]`;return (Root) `[<{Item ","}* _>]` := subject;}
bool enumerate(){Root subject=(Root) `[1,2]`;if((Root) `[<{Item ","}* values>]` := subject)return ["<item>"|Item item<-values]==["1","2"];return false;}
bool plusRejectsEmpty(){Root subject=(Root) `[]`;return !((Root) `[<{Item ","}+ values>]` := subject);}
bool wrongSeparator(){Root subject=(Root) `[1,2]`;return !((Root) `[<{Item ";"}* values>]` := subject);}
bool starMatchesPlus(){NonEmpty subject=(NonEmpty) `[1,2]`;return (NonEmpty) `[<{Item ","}* values>]` := subject && "<values>"=="1,2";}
bool spacedType(){Root subject=(Root) `[1,2]`;return (Root) `[<{ Item "," } * values>]` := subject && "<values>"=="1,2";}
bool unicodeSeparator(){Root subject=(Root) `[1,2]`;return (Root) `[<{Item "\u002c"}* values>]` := subject && "<values>"=="1,2";}
bool plusMatchesStar(){Root subject=(Root) `[1,2]`;return (Root) `[<{Item ","}+ values>]` := subject && "<values>"=="1,2";}
