module SalixEncoding

alias Encoding = tuple[int id, map[int, value] from, map[value, int] to, map[int, value] closures];

Encoding state = <0, (), (), ()>;

map[str, Encoding] apps = ();

void switchTo(str appId) {
  if (appId notin apps) {
    apps[appId] = <0, (), (), ()>;
  }
  state = apps[appId];
  stack = [];
}

void switchFrom(str appId) {
   apps[appId] = state;
}

private int _encode(value x) {
  //Encoding enc = state[contexts[id]];
  if (x notin state.to) {
    state.id += 1;
    state.from[state.id] = x;
    state.to[x] = state.id; 
  }
  return state.to[x];
}

private &T(&V) _partial(list[value] key, &T(&V) closure) {
  int h = _encode(key);
  if (h notin state.closures) {
    state.closures[h] = closure; 
  }
  //if (&T(&V) f := state[contexts[id]].closures[h]) {
  if (&T(&V) f := state.closures[h]) {
    return f;
  }
  assert false: "couldn\'t find closure";
  
  throw "couldn\'t find closure";
}

&T(&V) partial(&T(&U0, &V) f, &U0 u0) 
  = _partial([f, u0], &T(&V v) { return f(u0, v); });
  
&T(&V) partial(&T(&U0, &U1, &V) f, &U0 u0, &U1 u1) 
  = _partial([f, u0, u1], &T(&V v) { return f(u0, u1, v); });
   
&T(&V) partial(&T(&U0, &U1, &U2, &V) f, &U0 u0, &U1 u1, &U2 u2) 
  = _partial([f, u0, u1, u2], &T(&V v) { return f(u0, u1, u2, v); });
   
&T(&V) partial(&T(&U0, &U1, &U2, &U3, &V) f, &U0 u0, &U1 u1, &U2 u2, &U3 u3) 
  = _partial([f, u0, u1, u2, u3], &T(&V v) { return f(u0, u1, u2, u3, v); });
