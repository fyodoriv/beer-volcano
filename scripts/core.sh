#!/bin/bash
set -euo pipefail
export MACOSX_DEPLOYMENT_TARGET=13.0
# Keep build paths out of the signed helper, including dependency panic locations.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=."$'\x1f'"--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
cargo build --quiet --locked --release --target-dir target --bin bv-core
install -m 755 target/release/bv-core "$1/bv-core"
codesign --force --sign - --options runtime "$1/bv-core"
