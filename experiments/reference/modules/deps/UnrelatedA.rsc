module deps::UnrelatedA
import Type;
data Coin = coin(int n);
Coin coinA() = coin(1);
bool acceptA(Coin c) = c == coin(1);
type[Coin] coinTypeA() = #Coin;
