#!/bin/bash
# Run a build or a test suite in a group with a memory limit (Linux with systemd).
# Use: heavy.sh COMMAND...      The limit is in RASCAL_BUILD_MEMORY (default: 14G).
#
# One rustc needs about 8.5 GB for the compiled standard library. For this reason, only one
# rustc at a time compiles generated Rascal code. All other work runs in parallel.
# Cargo calls this script through heavy-rustc.sh, with `--rustc`.
if [ "$1" = --rustc ]; then
  shift
  case " $* " in
    *" --crate-name rascal_wasm_interpreter "*)
      if [ -n "$RASCAL_COMPILED" ]; then
        exec 9> "${XDG_RUNTIME_DIR:-/tmp}/rascal-compiled-rustc.lock"
        flock 9
      fi ;;
  esac
  exec "$@"
fi
systemctl --user set-property --runtime rascalc.slice \
  MemoryMax="${RASCAL_BUILD_MEMORY:-14G}" MemorySwapMax=0
RUSTC_WRAPPER=$(dirname "$(realpath "$0")")/heavy-rustc.sh
export RUSTC_WRAPPER
exec systemd-run --user --scope --quiet --collect --slice=rascalc.slice -- "$@"
