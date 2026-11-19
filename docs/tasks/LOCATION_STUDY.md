# Location-value reference study

Status: study complete. D15 is confirmed. The [implementation report](../LOCATIONS.md) supersedes the pending work below.

## Result

The selected location behavior is recorded against the pinned JVM.
The concrete Rust representation is ready for review in `docs/LOCATIONS.md`.
The user confirmed D15. The dependent runtime implementation is complete.

## Changed files

- `experiments/locations/cases.json`: 94 selected observations.
- `experiments/locations/run-reference.py`: explicit recording and verification modes.
- `experiments/locations/reference-results.json`: verified results.
- `experiments/locations/reference-diagnostics.json`: 21 detailed errors, including exception values and available source positions.
- `experiments/locations/reference-environment.json`: pinned revision, command, and case hash.
- `docs/LOCATIONS.md`: semantic evidence, representation, implementation scope, and limits.
- `docs/DECISIONS.md`: pending D15.
- `docs/PLAN.md`: current next action.
- This task report.

## Executed checks

`python3 experiments/locations/run-reference.py` passes all 94 observations.
The same command checks the 21 recorded diagnostics for exact equality.
The evaluator loads from the pinned reference classes.
The study also inspects the URI and region value factories in vallang 1.1.1 through `javap`.
Unordered collection checks use Rascal equality or lookup.
No native, Wasm, or browser location support is claimed.

## Interfaces and unresolved issues

No runtime or public interface changes.
D15 confirmation and implementation are recorded in the implementation report.
Host-dependent location fields, resource resolution, filesystem operations, and JSON location flags remain outside this initial scope.
After implementation, repeat the unchanged Diff and App probes before selecting another source blocker.
