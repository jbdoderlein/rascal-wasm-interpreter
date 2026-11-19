module deps::UnrelatedC
import Type;
data Coin = other(str text);
Coin coinC() = other("x");
type[Coin] coinTypeC() = #Coin;
