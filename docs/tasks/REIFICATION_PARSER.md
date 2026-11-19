# Reification parser task

Date: 2026-11-08.
Status: parser changes complete. All 59 command parser tests pass.

## Write scope

- `src/command.rs`: AST variant, grammar productions, AST conversion, and four parser tests.
- `docs/tasks/REIFICATION_PARSER.md`: task report.

The changes use the existing shared parser and AST architecture.
No new parser engine or import form is added.

## Interface changes

The agreed interface adds `ExprKind::Reify(Type)`.
The parser accepts `#Type` for the supported type forms.
These include `#int(int)`, `#list[int]`, `#Box[int]`, and `#type[int]`.
The AST for `#int(int)` contains a reified function type.
The AST for `#int(1)` contains a call whose receiver is a reified integer type.

`type[T]` uses `Type::Applied("type".into(), vec![T])`.
The expression `type` uses `ExprKind::Name("type".into())`.
A constructor call uses the existing `ExprKind::Call` variant.

Qualified type references use the existing string keys.
`Module::T` uses `Type::Named("Module::T".into())`.
`Module::Box[int]` uses `Type::Applied("Module::Box".into(), vec![Type::Int])`.
Type references support multiple name components and escaped names through the existing module-name grammar.
Type declaration headers retain their existing syntax.

## Pinned reference evidence

Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
The evidence below comes from source inspection. No JVM comparison ran for this task.

- [Expression grammar](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc#L195): `reifyType` consumes `#` and a type. A following `[` is forbidden.
- [Function type grammar](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc#L653): a function type contains a result type and argument types.
- [Reification tests](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Reification.rsc): `reifyFunction`, `reifyList`, and `reifyReified1` cover the selected syntax.
- [Type tests](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Types.rsc#L109): function type tests use `#int(int)`.
- [Pattern grammar](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc#L877): no `reifyType` production exists. The `reifiedType` production uses `type(symbol, definitions)`.
- [Bootstrap](../../rascal/src/org/rascalmpl/library/lang/rascal/grammar/Bootstrap.rsc#L50): pattern merging applies to AST generation. It does not add `#Type` to the parser's pattern grammar.

The parser therefore rejects `#Type` as a literal pattern.
The tests cover rejection in match expressions and formal parameters.

## Checks

Executed:

- `rustfmt --edition 2021 src/command.rs`: completed successfully.
- `cargo test --lib command::tests`: failed during compilation with error E0004.

The compiler reports an uncovered `ExprKind::Reify(_)` variant in `src/session.rs:797`.
No parser unit test ran. No test pass is claimed.

The four added tests cover:

- Supported reified types, qualified names, comments, and expression spans.
- Function types, calls, field access, equality, and the restriction on a following `[`.
- Reified declarations, qualified declarations, constructor expressions, and typed patterns.
- Invalid types, rejected literal patterns, diagnostic source identities, and error offset bounds.

## Integration boundary

The runtime owner completed integration after the initial parser changes.
The latest executed checks appear at the end of this report.
Runtime type values, type resolution, grammar values, and browser execution remain outside this task.
The task does not add unsupported type forms or `extends` imports.
The coordinating contributor must review these two files before integration.

## Workspace header API extension

The user requested this extension for the source graph on 2026-11-08.
The caller is `prepare_modules` in `src/session/modules.rs`.
The write scope remains the same two files.

Added interface:

```rust
pub(crate) fn module_header(
    &self,
    source: &str,
    code: &str,
    interrupt: &dyn Fn() -> bool,
) -> Option<String>
```

The parser owns a dedicated header grammar with `ModuleHeader` as its start symbol.
The production uses the existing layout, keyword boundary, and module-name productions.
An arbitrary remainder consumes the body through the same shared parser engine.
An invalid body does not prevent header discovery.
The API returns `None` for an invalid header or an interrupt.
It does not use regular expressions or source filenames to obtain names.

The arbitrary remainder permits parses that stop before a qualified-name suffix.
The API selects the parsed name with the greatest end offset.
It uses `Reader.module_name` to obtain the normalized name.
A colon after that name identifies an incomplete qualified name and causes rejection.
The API does not reject ambiguity caused only by trailing layout and the arbitrary remainder.
Full module parsing retains its ambiguity checks.

`Command` and `Module` now derive `Clone`.
`ModuleVisibility` already derives `Clone` and `Copy`.
No visibility interface change was necessary.

Two added tests cover:

- Headers with invalid bodies, comments, escaped names, multiple name components, and Unicode body text.
- Invalid headers, incomplete qualified names, interruption, and cloning of parsed module declarations.

The reification rejection test now accepts both invalid and incomplete syntax diagnostics.
This change follows the existing command parser distinction at the end of input.

Executed after the header implementation:

- `rustfmt --edition 2021 src/command.rs`: completed successfully.
- `rustfmt --edition 2021 --check src/command.rs`: passed.
- `cargo test --lib command::tests`: compilation failed with E0004 in `src/session.rs:797`.

The uncovered variant remains `ExprKind::Reify(_)`.
No parser unit test ran during that check. The later check below replaces this blocked status.

## Reified constructor pattern correction

The user supplied a JVM observation for this expression:

```rascal
type(s,d) := #Box[int] && s == #Box[int].symbol && d == #Box[int].definitions;
```

The pinned `Pattern.reifiedType` production permits the unescaped `type` keyword.
The parser now accepts that keyword through `PatternName` with the existing keyword boundary condition.
AST conversion returns `PatternKind::Constructor("type".into(), positional, keywords)`.
No AST variant or runtime file changes are required.

The added parser test checks the complete supplied expression.
It checks the constructor name, argument bindings, reified type, pattern span, and conjunction structure.
It also checks that `typeName` retains its complete name.
The test establishes parsing only. It does not establish the specialized runtime matching result.

Latest executed checks:

- `rustfmt --edition 2021 src/command.rs`: completed successfully.
- `rustfmt --edition 2021 --check src/command.rs`: passed.
- `cargo test --lib command::tests`: passed. All 59 tests passed, with no failures or ignored tests.

This run includes the reification tests and both workspace header tests.
The earlier compilation block is resolved by the runtime owner's integration.
No parser issue remains from this task.
The changed files remain `src/command.rs` and `docs/tasks/REIFICATION_PARSER.md`.
