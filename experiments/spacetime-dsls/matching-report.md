# Structural value matching

The pinned JVM distinguishes value matching from equality.
`IValue.match` ignores node and constructor keyword parameters. It compares nested positional values recursively.
Parse trees can therefore match when their source-location metadata differs.
Initialized variables and repeated bindings use this matching relation.
Fixed elements in a set pattern retain strict set equality. A set splice uses value matching.

`matching-cases.json` and `matching-reference-results.json` contain 38 passing JVM observations.
The Rust test loads `MatchingGrammar` as an explicit module. It checks the same commands.
The grammar case compares identifiers from two source locations and exercises Kata's class lookup.

The Kata application also requires the `Type.typeOf(value)` native overload when a source module declares `typeOf`.
The normal function candidate list now includes that signature.
ADT symbol conversion retains `void` parameters. Thus `Maybe[void]` remains a subtype of `Maybe[ObjRef]`.
The scalar prerequisite cases compare this behavior with the JVM.
