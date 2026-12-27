module Variables
// Module variables, defaults, and overloads in more than one module.
import IO;
import util::Memo;
extend Settings;

int count = 0;
int unset;
list[int] squares = [n * n | int n <- [1 .. 5]];
map[str, int(int)] operations = ("twice": twice, "next": next);
str banner = "<name>: <squares>";
private int hidden = count + 10;

int next(int n) = n + 1;
int twice(int n) = 2 * n;
int choose(3) = 30;

data Node(int weight = 1, int twice = 2 * weight)
  = leaf(str text, str label = "\<<text>\>")
  | pair(Node left, Node right, int sum = left.weight + right.weight);

int bump(int by = step, int times = by * 2) {
  count += by * times;
  return count;
}
str show(Node n) = "<n.weight> <n.twice> <n.label>";

@memo={maximumSize(10)}
int slow(int n) {
  count += 1;
  return n;
}

int main() {
  println(banner);
  println(<bump(), bump(by = 1), bump(times = 1), count, hidden>);
  println([show(leaf("a")), show(leaf("b", weight = 5)), show(leaf("c", label = "x", twice = 0))]);
  println([pair(leaf("a"), leaf("b", weight = 4)).sum, pair(leaf("a"), leaf("b"), sum = 9).sum]);
  println([operations["twice"](21), operations["next"](1)]);
  println([choose(i) | i <- [1 .. 5]]);
  println(<slow(1), slow(1), slow(2), count, options()>);
  println(leaf("a").weight?);
  unset = 40;
  squares[1] = unset;
  println(squares);
  return 7;
}
