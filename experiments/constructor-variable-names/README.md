# Constructor names and inherited variables

TypePal's Collector declares a private set named `ignored`.
CheckerCommon extends Collector and declares a constructor named `ignored`.
The diagnostic checker load rejects that declaration.

The reduced JVM cases use a private inherited set and a constructor with the
same spelling. An existing function can still read the set. Inside the extending
module, the bare name resolves to the set, and a bare call reports
`UnsupportedOperation`. A type-qualified call selects the constructor.
An importing module can call the constructor by its bare name.

```sh
python3 experiments/constructor-variable-names/reference.py
```
