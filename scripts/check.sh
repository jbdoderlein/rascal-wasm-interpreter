#!/bin/sh
# Format and lint checks. Tests are selected by change: see docs/TESTING.md.
# Both checks run. The script fails if one of them fails.
cd "$(dirname "$0")/.." || exit 1
status=0
cargo fmt --check || status=1
cargo clippy --locked --all-targets -- -D warnings || status=1
exit "$status"
