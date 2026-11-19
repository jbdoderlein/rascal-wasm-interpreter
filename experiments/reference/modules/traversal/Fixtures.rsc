module traversal::Fixtures

int defaultCalls = 0;
int nextDefault() { defaultCalls += 1; return 7; }
data TravTree = leaf(int n) | branch(TravTree left, TravTree right);
data Kw = kw(int positional, int extra = nextDefault());
data Html = text(str contents) | element(str tagName, list[Html] kids = [], map[str,str] attrs = (), map[str,str] events = (), map[str,str] props = ());

Html bareHtml(Html n) {
  return visit(n) {
    case h:element(str tagName) => element(tagName, kids=h.kids, attrs=h.attrs)
  };
}

list[tuple[str,str,str]] diffMap(map[str,str] old, map[str,str] fresh) {
  edits = for (str k <- old) {
    if (k in fresh) {
      if (fresh[k] != old[k]) append <"set", k, fresh[k]>;
    }
    else append <"remove", k, "">;
  };
  edits += [<"set", k, fresh[k]> | str k <- fresh, k notin old];
  return edits;
}

int earlyReturn() {
  collected = for (int i <- [1,2,3]) {
    append i;
    if (i == 2) return 42;
  };
  return 0;
}

void emit(int n) { append n; }
void emitOuter(int n) { append outer: n; }

int readDefaultCalls() = defaultCalls;
void resetDefaultCalls() { defaultCalls = 0; }
