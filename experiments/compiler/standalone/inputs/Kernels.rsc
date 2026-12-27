module Kernels

import IO;

int loops() {
  int total = 0;
  for (int i <- [0 .. 300], int j <- [0 .. 300], (i + j) % 3 == 0) {
    total += i * j;
  }
  return total;
}

int sieve() {
  set[int] composite = {};
  int count = 0;
  for (int n <- [2 .. 3000]) {
    if (n notin composite) {
      count += 1;
      int m = n * n;
      while (m < 3000) {
        composite += m;
        m += n;
      }
    }
  }
  return count;
}

int frequencies() {
  map[int, int] counts = ();
  for (int i <- [0 .. 20000]) {
    counts[i % 97] ? 0 += 1;
  }
  return counts[5];
}

data Exp = con(int n) | var(str name) | add(Exp l, Exp r) | mul(Exp l, Exp r);

Exp make(0) = var("x");
default Exp make(int d) = d % 2 == 0 ? add(make(d - 1), con(d)) : mul(make(d - 1), make(d - 2 < 0 ? 0 : d - 2));

int eval(con(int n), map[str, int] env) = n;
int eval(var(str name), map[str, int] env) = env[name];
int eval(add(Exp l, Exp r), map[str, int] env) = (eval(l, env) + eval(r, env)) % 10007;
int eval(mul(Exp l, Exp r), map[str, int] env) = (eval(l, env) * eval(r, env)) % 10007;

Exp expression = make(24);
int evaluator() = eval(expression, ("x": 3));

Exp simplify(add(con(int a), con(int b))) = con(a + b);
Exp simplify(mul(con(1), Exp e)) = e;
default Exp simplify(Exp e) = e;
Exp optimized() = visit (expression) { case Exp e => simplify(e) };
bool rewrite() = optimized() == expression;

list[int] place(int x, []) = [x];
list[int] place(int x, [int y, *int rest]) = x <= y ? [x, y, *rest] : [y, *place(x, rest)];
list[int] sorting() {
  list[int] result = [];
  for (int i <- [0 .. 120]) {
    result = place((i * 7919) % 1009, result);
  }
  return result;
}

int comprehension() = (0 | it + x | int x <- [a * b | int a <- [0 .. 200], int b <- [0 .. 100], a % 7 == b % 5]);

str text() {
  str result = "";
  for (int i <- [0 .. 2000]) {
    result += "<i>:<i * i>;";
  }
  return result;
}
int textual() = size([c | int c <- [0 .. 10], /1/ := text()]);
int size(list[int] xs) = (0 | it + 1 | _ <- xs);

// No name in the program contains this function.
int unused() = loops() + sieve();

int main() {
  println(loops());
  println(sieve());
  println(frequencies());
  println(evaluator());
  println(rewrite());
  println(sorting()[0 .. 5]);
  println(comprehension());
  println(textual());
  return 7;
}
