module Variables

import State;

// A variable can hold a function. A call must read its current value.
int imported() = current();
int qualified() = State::current();
list[int] variables() {
  a = imported();
  b = qualified();
  change(7);
  c = [a, b, imported(), qualified(), State::fixed()];
  change(1);
  return c;
}
