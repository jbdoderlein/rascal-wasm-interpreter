module CombinedGrammar
import SpaceGrammar;
import CommentGrammar;
layout Underscores = [_]* !>> [_];
start syntax Combined = Alpha Beta;
