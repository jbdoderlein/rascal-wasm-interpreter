# Rust and Wasm extensions

Status: proposal for later work. No extension ABI is approved or implemented.
Date: 2026-11-17.

## Existing native calls

Selected library operations are Rust implementations inside the interpreter.
The import and dispatch code is in src/session/modules.rs and src/session/library.rs.
Collection operators are in src/collections.rs.
These bindings are compiled with the interpreter. They are not a public extension registry.

The pinned Rascal library uses declarations such as @javaClass plus a java function signature.
See List.rsc, delete, and its Prelude implementation.
This runtime does not call Java methods.
Bundled library source does not turn a Java declaration into a Rust binding.

## Recommended extension direction

Keep two distinct uses:

- Interpreter primitives remain statically linked Rust code. They can use internal values without a transport conversion.
- External native libraries can be separate Wasm modules. Rust is one way to produce those modules.

For the second use, provide typed Rascal declarations plus an explicit native binding description.
The loader fetches and instantiates only configured extension modules.
A small JavaScript worker adapter connects interpreter calls to extension exports.
This does not require JavaScript code for each library operation.

Use a versioned call and value format between instances.
Do not pass pointers to the interpreter's Rust enums, vectors, strings, or reference-counted objects.
Independent Wasm instances normally have separate memories.
Even shared memory would not make Rust's internal layout a stable ABI.

A first Rust SDK could handle export registration, input decoding, output encoding, and errors.
Start with selected pure scalar and collection operations.
Check arguments and return values against their Rascal declarations.
Preserve arbitrary-precision integers and the distinct semantics of maps, sets, tuples, and constructors.
Reject unsupported values explicitly. Do not silently serialize closures or browser handles as strings.

## Decisions still required

- Declaration syntax and library binding metadata.
- Value encoding, ownership, allocation, and disposal across instances.
- Generic types, constructors, exceptions, and error locations.
- Extension state and reload behavior.
- Which host capabilities an extension receives.
- Cooperative interruption inside an extension call.

Calling one Wasm instance from another does not require recompiling the interpreter when a stable dispatcher exists.
The browser host must instantiate the extension and connect the call interface.
Static Wasm imports alone do not provide arbitrary late-bound Rascal function calls.

An extension that loops without interruption checks cannot preserve the current REPL interruption guarantee.
The SDK and contract must address this before untrusted or long-running extensions are supported.
Async browser IO is a separate interface and is not part of the proposed first pure-function ABI.

## First useful experiment

Compile a small Rust extension to a separate Wasm file.
Call it through a typed Rascal wrapper in a newly loaded module.
Check large integers, Unicode strings, structured values, an error, interruption, and unloading.
Use that evidence to select an ABI before implementing a general FFI.
