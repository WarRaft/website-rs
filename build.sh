#!/bin/bash
# The site's server built for Linux (target/x86_64-unknown-linux-musl);
# the build's paths (your home, the registry) left out of the binary.
set -euo pipefail
cd "$(dirname "$0")"
. ./target-dir.sh

# The pages' scripts read first: one that doesn't parse (a name declared
# twice ...) leaves every page empty, so nothing goes out with it.
find public -name '*.mjs' -o -name '*.js' | while read -r f; do
    node --check "$f" || { echo "build: $f doesn't parse" >&2; exit 1; }
done

export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=."
rustup target add x86_64-unknown-linux-musl >/dev/null
cargo build --release --target x86_64-unknown-linux-musl
ls -lh "$built/x86_64-unknown-linux-musl/release/warraft"
