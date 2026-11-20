module GenericContract

data Model = model();
data Code = code();
data Trace[&RTS, &IO, &Code] = trace(&RTS state, &IO event, &Code code);
data Contract[&RTS, &Code] = contract(
  &RTS state, &Code code,
  int(Trace[&RTS, str, &Code]) align = defaultAlign
);
int defaultAlign(Trace[&RTS, str, &Code] _) = 0;
alias AlignMethod = int(Trace[&RTS, &IO, &Code]);
AlignMethod makeAlign(bool(&RTS, &RTS) equal)
  = int(Trace[&RTS, &IO, &Code] _) { return 7; };
AlignMethod align = makeAlign(bool(Model a, Model b) { return a == b; });
Contract[Model, Code] application = contract(model(), code(), align = align);
int boot() = application.align(trace(model(), "event", code()));

data Box[&T] = box(&T item, &T extra = 0);
Box[int] concreteKeyword() = box(1, extra = "text");
data KeywordOnly[&T] = keywordOnly(&T extra = 0);
KeywordOnly[int] keywordDoesNotBind() = keywordOnly(extra = "text");
Box[int] overlappingKeyword() = box(1, extra = makeAlign(bool(Model a, Model b) { return true; }));
data Callback = callback(int(int) action = int(int x) { return x; });
Callback staticKeywordError() { value f = int(int x) { return x; }; return callback(action = f); }
Callback incompatibleKeyword() = callback(action = str(str x) { return x; });
data Lists = lists(int(list[int]) action = int(list[int] _) { return 0; });
int overlappingFunctionKeyword() = lists(action = int(list[bool] _) { return 9; }).action([]);

Box[&T] keepBox(Box[&T] first, Box[&T] second) = first;
data BoxFrame[&T] = boxFrame(Box[&T] current);
BoxFrame[&T] commitBox(BoxFrame[&T] frame, value other) {
  if (Box[&T] selected := other) frame.current = keepBox(frame.current, selected);
  return frame;
}
int genericCommit() = commitBox(boxFrame(box(1)), box(2)).current.item;
