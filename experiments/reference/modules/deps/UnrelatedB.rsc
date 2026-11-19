module deps::UnrelatedB
import Type;
data Coin = coin(int n);
Coin coinB() = coin(1);
bool acceptB(Coin c) = c == coin(1);
type[Coin] coinTypeB() = #Coin;
