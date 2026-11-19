# Pure reification values

Status: helper implementation complete. Runtime integration remains with the coordinating contributor.

## Changed files

- `src/reification.rs`: pure helpers, built-in declarations, and nine unit tests.
- `docs/tasks/REIFICATION_VALUES.md`: interfaces, reference evidence, checks, and limits.

No runtime, parser, schema, value, or reference file changed in this task.
The module declaration remains with the coordinating contributor.

## Interfaces

```rust
pub(crate) fn reify(
    ty: &Type,
    datatypes: &crate::fields::Datatypes,
) -> Result<Value, &'static str>;

pub(crate) fn from_parts(
    symbol: Value,
    definitions: Value,
) -> Result<Value, &'static str>;

pub(crate) fn schemas() -> crate::fields::Datatypes;

pub(crate) fn symbol_type(symbol: &Value) -> Result<Type, &'static str>;
```

The helpers do not access a `Session`. They do not execute defaults or change a type store.

`reify` requires resolved aliases in the supplied type and datatype field types.
The caller must supply the datatype declarations that the type can reach.
Register `schemas()` in the caller's datatype table before reifying the built-in ADTs.
The helper does not silently replace declarations in the supplied table.

The result uses the existing `Value::Data` representation:

- Datatype: `type`.
- Constructor: `type`.
- Arguments: one represented `Type`.
- Fields: the `Symbol` value and a definitions map.
- Keywords: empty.
- Declaration: absent.

The dynamic type is `Type::Applied("type", vec![represented_type])`.
The helper adds no value variant or equality operation.
Existing structural equality handles map and set order independently.

`from_parts` checks the built-in field shapes of the symbol and definitions map.
It retains both input values and derives the represented type from the root symbol.
It does not reconstruct declarations or check consistency between grammar entries.
`symbol_type` decodes the root symbol without a definitions map.
A future operation that needs reconstructed declarations must implement that operation explicitly.

## Supported forms

The helpers support these current type forms:

- `int`, `num`, `bool`, `str`, `void`, `value`, and `node`.
- Lists, sets, maps, and tuples.
- Tuple field labels and bounded type parameters.
- `type[T]` through `Symbol.reified`.
- Functions without keyword parameters, through `Symbol.func`.
- Declared ADTs, including recursive, mutually recursive, and generic ADTs.
- Constructor positional fields and one constructor keyword field.

A concrete generic instance retains concrete parameters in its root symbol.
Its definitions map uses the open ADT declaration and open constructor fields.
Each definition uses `Production.choice` with a set of `Production.cons` alternatives.
Each constructor uses `label(constructorName, openAdt)` as its `def` field.
Constructor keyword types use labels. Constructor attributes use an empty set.
An ADT without constructors contributes no definitions entry.

`schemas()` contains the complete pinned declarations for `type`, `Symbol`, `Production`, and `Attr`.
It also contains their required ADT dependencies: `Associativity`, `Condition`, and `CharRange`.
The table contains 47 Symbol constructors, ten Production constructors, and three Attr constructors.
Schema availability does not imply support for decoding each Symbol form as a current Rust `Type`.
Grammar symbols can occur unchanged inside a validated definitions map.

## Reference evidence

The pinned Rascal `pom.xml` selects vallang 1.1.1.
The investigation read its exact source archive from the usethesource Maven repository.
The investigation also inspected locally available vallang source archives.
The final implementation follows the 1.1.1 sources.

- [TypeReifier.java](../../rascal/src/org/rascalmpl/types/TypeReifier.java):
  `typeToValue` groups constructor productions into choices.
  `getParameterizedAlternatives` locates open definitions by datatype name.
- [RascalValueFactory.java](../../rascal/src/org/rascalmpl/values/RascalValueFactory.java):
  built-in constructor declarations establish exact names, field types, and labels.
  `reifiedType` derives the dynamic parameter from the represented symbol.
- [ReifiedType.java](../../rascal/src/org/rascalmpl/types/ReifiedType.java):
  `Reifier` uses `reified(symbol)` and traverses the represented argument.
- vallang 1.1.1 `AbstractDataType.Info.toSymbol`:
  a generic instance collects productions from the original open declaration.
- vallang 1.1.1 `ConstructorType.Info.asProductions`:
  constructor productions contain labeled definitions, positional symbols, keyword symbols, and empty attributes.
- vallang 1.1.1 `FunctionType.Reifier.toSymbol`:
  function symbols contain a result, positional parameters, and keyword types.
- vallang 1.1.1 `TypeFactory.TypeValues.fromSymbols`:
  a partially labeled tuple loses all field labels.
- vallang 1.1.1 `TypeFactory.tupleType`:
  a tuple with a `void` field becomes `void`.
- [ResultFactory.java](../../rascal/src/org/rascalmpl/interpreter/result/ResultFactory.java):
  `visitExternal` selects `ConstructorResult` for reified values.
  This source provides no requirement for a new equality path in these helpers.

## Explicit limits and integration issues

Unsupported forms return an error. The helper does not substitute approximate types.

- Alias symbols are unsupported. The main implementation resolves aliases before reification.
  Alias canonicalization probes remain with the reference contributor.
  Resolve aliases in reachable constructor metadata as well as the root type.
- `Type::Overloaded` does not retain the reference distinction between regular and default alternatives.
  Its reification is unsupported.
- Function keyword types have no representation in the current `Type::Function`.
  Their symbol decoding is unsupported.
- Constructor type symbols have no corresponding current `Type` variant.
  Their decoding is unsupported.
- Rational, real, location, datetime, bag, and syntax types have no corresponding current `Type` variant.
  Their symbol decoding is unsupported.
- Legacy `rel` and `lrel` symbols are unsupported. Current relation types use set or list symbols with tuple elements.
- Multiple constructor keyword fields are unsupported.
  vallang `TypeStore.getKeywordParameters` uses map iteration.
  `ConstructorType.Info.asProductions` inserts each keyword at the front of a list.
  A declaration vector does not establish the resulting order.
  An exact reference probe is required before support can be added.
- A standalone `label` symbol does not denote a type.
  Labels are supported within tuple and function parameter lists.
- Function parameters cannot contain `void`.
- A `void` ADT parameter list becomes an unparameterized ADT during reference symbol decoding.
  `symbol_type` follows `AbstractDataType.Info.fromSymbol` and `TypeFactory.fromSymbols` for this case.
- The existing datatype table stores one declaration per constructor name.
  The helpers do not add a representation for overloaded constructor declarations.
- Definition consistency, declaration reconstruction, source diagnostics, and interruption belong to the caller or a later operation.
  Static error strings contain no source locations.

## Executed checks

`rustfmt --edition 2021 --check src/reification.rs` passed.

Nine unit tests passed in a temporary source copy with the module registered.
The tests use the actual copied `Type`, `Datatypes`, and `Value` implementations.
The tests cover primitive values, container symbols, labels, function symbols, reified symbols, generic definitions, recursion, keywords, malformed input, schemas, and equality.
Expected forms follow the reference sources listed above.
No JVM comparison probe ran in this helper task.

The temporary test command was:

```text
CARGO_TARGET_DIR=/tmp/reification-target cargo test \
  --manifest-path /tmp/reification-check.oAA2jF/Cargo.toml \
  --lib reification::tests
```

Workspace integration was incomplete during the check.
The copied evaluator did not handle the concurrently added `ExprKind::Reify` variant.
The temporary copy used an unreachable evaluator arm to permit compilation.
The helper tests did not execute that arm.
Reference fixtures remained available through temporary symbolic links.
No workspace file changed for this test arrangement.

The coordinating contributor must register the module and execute the integrated runtime checks.
This task does not claim that the workspace test suite passes.

## Coordinating integration

The coordinating contributor registered the helpers in the runtime.
`reify` now also receives the cooperative interrupt callback.
Map type reification and reconstruction preserve paired field labels.
The follow-up JVM fixture `reification-map-labels-*` records four successful commands.
Runtime integration checks, transport checks, and remaining limits are in [the implementation report](../MODULES_REIFICATION.md).
