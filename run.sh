#!/bin/bash
# The site built for this machine and run here (public/ beside its bin/,
# as on the server).
set -euo pipefail
cd "$(dirname "$0")"

cargo build --release
mkdir -p target/run/bin
cp target/release/warraft target/run/bin/
ln -sfn "$PWD/public" target/run/public
exec target/run/bin/warraft
