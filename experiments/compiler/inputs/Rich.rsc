module Rich

import List;
import Set;
import Map;

data Exp = con(int n) | add(Exp l, Exp r) | mul(Exp l, Exp r) | var(str name) | let(str name, Exp val, Exp body);

alias Env = map[str, int];

int eval(con(int n), Env _) = n;
int eval(add(Exp l, Exp r), Env env) = eval(l, env) + eval(r, env);
int eval(mul(Exp l, Exp r), Env env) = eval(l, env) * eval(r, env);
int eval(var(str x), Env env) = env[x] ? 0;
int eval(let(str x, Exp v, Exp b), Env env) = eval(b, env + (x : eval(v, env)));

set[str] free(Exp e) {
  set[str] result = {};
  visit (e) {
    case var(str x): result += {x};
  }
  return result;
}

Exp simplify(Exp e) = innermost visit (e) {
  case add(con(0), Exp r) => r
  case add(Exp l, con(0)) => l
  case mul(con(1), Exp r) => r
  case mul(Exp l, con(1)) => l
};

rel[int, int] squares(int n) = { <i, i * i> | i <- [0 .. n], i % 2 == 0 };

map[str, list[int]] group(lrel[str, int] pairs) {
  map[str, list[int]] m = ();
  for (<str k, int v> <- pairs) {
    m[k] = (m[k] ? []) + [v];
  }
  return m;
}

str show(Exp e) {
  switch (e) {
    case con(int n): return "<n>";
    case add(Exp l, Exp r): return "(<show(l)> + <show(r)>)";
    case mul(Exp l, Exp r): return "<show(l)> * <show(r)>";
    case var(str x): return x;
    default: return "?";
  }
}

int total(list[int] xs) = (0 | it + x | x <- xs);
bool ordered(list[int] xs) = !any([*_, int a, int b, *_] := xs, a > b);
