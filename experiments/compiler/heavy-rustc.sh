#!/bin/bash
# RUSTC_WRAPPER takes one program without arguments. See heavy.sh.
exec "$(dirname "$(realpath "$0")")/heavy.sh" --rustc "$@"
