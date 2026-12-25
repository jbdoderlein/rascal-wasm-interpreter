module ValuesDiffer
import IO;
import List;
import Set;
import String;
import util::Math;
alias Nat = int;
data P = p(int x, list[int] ys) | q(P l, P r);
int red2(list[int] l) = (0 | it + x | x <- l, it < 3);
int red5(list[int] l) = (0 | x | x <- l, x > it);
// > red2([1,2,3,4]);
// > red5([1,5,3]);
