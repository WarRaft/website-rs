#!/bin/bash
# The site's server built for Linux (target/x86_64-unknown-linux-musl);
# the build's paths (your home, the registry) left out of the binary.
set -euo pipefail
cd "$(dirname "$0")"

export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=."
rustup target add x86_64-unknown-linux-musl >/dev/null
cargo build --release --target x86_64-unknown-linux-musl
ls -lh target/x86_64-unknown-linux-musl/release/warraft
