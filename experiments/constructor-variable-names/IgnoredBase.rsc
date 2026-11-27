module IgnoredBase

set[str] ignored = {"old"};

set[str] inherited() = ignored;

public set[str] exposed = {"public"};
