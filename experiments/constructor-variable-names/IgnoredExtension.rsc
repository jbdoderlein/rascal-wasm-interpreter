module IgnoredExtension

extend IgnoredBase;

data State = ignored();

State qualified() = State::ignored();
set[str] unqualifiedValue() = ignored;
State unqualifiedCall() = ignored();
