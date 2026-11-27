# Typed patterns for syntax trees

An ordinary typed pattern can bind a syntax repetition with `Item* items`,
`Item+ items`, or `{Item ","}+ items`. The binding keeps the syntax tree.
Enumeration yields the elements in order. A nonempty star tree has a plus
dynamic type. See `TreeAdapter.getType` in the pinned Rascal source.

Constructor patterns can use a production label to match a syntax tree.
Context-free applications expose their children in source order without
implicit layout or literal tokens. A qualifier on a production label in
a switch case does not restrict the syntax sort. The UPTR names
`appl`, `amb`, `char`, and `cycle` retain raw matching.

A guarded pattern such as `[Token] /^<letter:[a-z]>$/` checks the syntax type,
then matches the regex against the tree's text. See `GuardedPattern` and
`TreeAsNode` in the pinned Rascal source.

The separated form is available in typed patterns and concrete holes.
The cases cover typed function parameters, switch cases, match expressions,
empty lists, mismatched separators, and regex captures.

```sh
python3 experiments/repeated-syntax-types/reference.py
cargo test --locked --release --test repeated_syntax_types --test separated_holes --test concrete_syntax --test tree_construction --test matching --test regex --test qualified_constructors
cargo test --locked --release --test parser --test module_preparation --test bootstrap_concrete --test traversal_reference
```

Twenty-five pinned JVM observations and 51 focused native tests pass.
The [checker probe](checker-load.json) passes Characters.rsc and Symbols.rsc.
It stops at a rational pattern in muRascal/AST.rsc, before initialization.
Wasm and browser verification remain for a later checkpoint.
