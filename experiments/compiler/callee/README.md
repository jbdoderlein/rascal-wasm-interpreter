# Cheaper operations of compiled code

This experiment has no tools of its own. Make and split the callgrind files as in
[the study of the calls](../calls/README.md).

## Results

These results are of 2026-12-28, in millions of native instructions with `opt-level=s`, LTO and
one codegen unit. An event is one event. A check is a repeated check. Kernels is one complete run.

| Program | Before | After | Change |
| --- | ---: | ---: | ---: |
| Plain QL, event | 11.26 | 9.92 | -11.8 % |
| `state-studio`, event | 31.24 | 27.18 | -13.0 % |
| Counter, event | 2.75 | 2.46 | -10.4 % |
| `Rich.rsc`, check | 1,708 | 1,515 | -11.3 % |
| `Graph.rsc`, check | 2,852 | 2,606 | -8.6 % |
| Kernels | 1,943 | 1,942 | -0.1 % |

The next table gives the change of each step alone, in percent. These numbers are from quick
builds, without LTO and with 64 codegen units.

| Step | QL | Studio | Counter | Rich | Graph | Kernels |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Read a nested function from its scope | -0.4 | -0.2 | -0.4 | -8.4 | -6.2 | 0.0 |
| Read elements and test membership without copies | -1.5 | -2.7 | -1.1 | -2.8 | -2.4 | -0.2 |
| Keep the constant defaults of keyword parameters | -4.7 | -4.9 | -3.7 | -0.2 | -0.4 | 0.0 |
| Calculate `size` before the library dispatch | -3.7 | -3.5 | -3.2 | -0.8 | -0.7 | 0.0 |
| Append to a list that keeps its type | -1.9 | -1.8 | -2.8 | +0.1 | +0.1 | 0.0 |
| Copy the elements of a slice at once | -1.7 | -1.9 | -1.0 | 0.0 | 0.0 | 0.0 |

The last two steps are one commit.

The sizes in bytes, with `-Os`:

| Wasm file | Before | After | Change |
| --- | ---: | ---: | ---: |
| Checker | 15,398,143 | 15,408,870 | +0.07 % |
| `state-studio` | 3,931,279 | 3,942,019 | +0.27 % |
| Interpreter with `browser-salix` | 9,283,364 | 9,296,264 | +0.14 % |

The interpreter does 0.1 % more native instructions for a check of `Rich.rsc`, and 0.2 % more for
`Graph.rsc`.

## What makes the known values invalid

- **A nested function** has no cache. Each use searches the scopes, and it reads the binding if
  no other scope, module, import, or library function adds an alternative to it.
- **The constant defaults** (`ConstantDefaults`). The module of the access and the address of the
  constructor identify an entry. A weak reference keeps the address. A change of the
  declarations removes all entries, because a module can declare a default for the complete
  datatype. The end of a command and the limit of 256 constructors also remove them. The unit test in
  `src/session/declarations.rs` fails without the first rule. `tests/keyword_defaults.rs`
  edits the modules.
- The other steps keep no data between two operations.

## What was not kept

| Change | Best result | Reason |
| --- | ---: | --- |
| Copy an empty `VecMap` without a call, and read the type of a field without bindings | -1.7 % (Studio) | The gain is small. |
| Give the resolved pattern to a generator, with its `single` | -0.8 % (Studio) | The gain is small. |
| Compare the type of a result before the subtype test | -0.2 % | The gain is small. |
| Add two lists without the other rules of `+` | -1.2 % (Studio) | Kernels does 0.3 % more. |
