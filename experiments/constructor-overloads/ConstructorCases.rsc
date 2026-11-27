module ConstructorCases

extend ParseTree;

data Choice = choose(int number, int stamp=1) | choose(str text, int stamp=2);
data Flag = choose(bool enabled);
data ExtraProduction = prod(bool confirmed);

bool matchNumber(choose(int number)) = number == 42;
default bool matchNumber(Choice _) = false;
