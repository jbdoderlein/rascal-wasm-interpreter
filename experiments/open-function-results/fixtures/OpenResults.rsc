module OpenResults

data Payload[&Element] = payload(&Element item);
Payload[int] seed() = payload(1);
void view(Payload[&Element] _) {}
Payload[&Element] update(Payload[&Element] model) = model;
void(&T) wrap(void(&T) f) = void(&T x) { f(x); };
&T choose(&T() initial, void(&T) render, &T(&T) update) = update(initial());
Payload[int] result() = choose(seed, wrap(view), update);
&T identity(&T x) = x;
&T emptyResult() { fail; }
int selfApply() = identity(identity)(7);
int direct() = identity(5);
int returnedCallback() = (int(int x) { return x + 1; })(4);
