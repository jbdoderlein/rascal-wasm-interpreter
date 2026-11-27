# Rational values in the pinned JVM

The checker uses a `rat` pattern in muRascal/AST.rsc at line 1865.
The cases here record behavior for the next interpreter change.

The JVM reduces fractions and writes a denominator of one as a trailing
`r`. It accepts `0r` and rejects `0r42` in the parser. It also accepts
`1r0`. Dividing a positive rational by `0r` gives `1r0`.
Comparing `1r0` with itself using `==` raises an arithmetic exception.
The finite arithmetic and collection equality cases record separate rules.

```sh
python3 experiments/rational/reference.py
```
