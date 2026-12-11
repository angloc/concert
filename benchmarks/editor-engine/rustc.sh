#!/bin/sh
# Keep build-directory names out of panic locations and Cargo's crate hash.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
exec "$@" "--remap-path-prefix=$root=/concert" "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
