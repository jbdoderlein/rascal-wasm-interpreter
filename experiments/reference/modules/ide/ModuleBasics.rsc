module ide::ModuleBasics

import List;

public int initialized = later(4);
public list[int] numbers = [1,2,3];
public IDEThing thing = item(7);
public Numbers copied = numbers;
alias Numbers = list[int];
data IDEThing = item(int number) | none();
int later(int n) = n + 1;
int first(list[int] xs) = head(xs);
int incrementGlobal() { initialized += 1; return initialized; }
bool even(int n) = n == 0 ? true : odd(n - 1);
bool odd(int n) = n == 0 ? false : even(n - 1);
private int hidden(int n) = n + 100;
public int callHidden(int n) = hidden(n);
