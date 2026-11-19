module deps::State
list[str] events = [];
int mark(str name) { events += [name]; return 1; }
list[str] history() = events;
