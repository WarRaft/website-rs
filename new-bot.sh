#!/bin/bash
# A bot of the site made in the database run.sh's site uses (.env's, else
# this machine's), its token said: ./new-bot.sh <name>. Then, to the site
# here (./run.sh): `Authorization: Bearer <token>`.
# (On the server: /admin, "Боты".)
set -euo pipefail
cd "$(dirname "$0")"
[ $# -ge 1 ] || { echo "./new-bot.sh <name>" >&2; exit 1; }
. ./local.env.sh
cargo build --release
exec target/release/warraft new-bot "$@"
