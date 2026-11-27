module IgnoredExtension

extend IgnoredBase;

data State = ignored() | exposed();

State qualified() = State::ignored();
set[str] unqualifiedValue() = ignored;
State unqualifiedCall() = ignored();
