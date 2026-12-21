#!/bin/bash
# The site built for this machine and run here (public/ beside its bin/,
# as on the server), at http://127.0.0.1:3000.
#
# Its database: .env's (not in git: MONGO_URL, MONGO_DATABASE, and for
# the Discord sign-in here DISCORD_CLIENT_ID, DISCORD_CLIENT_SECRET; no
# DISCORD_BOT_TOKEN: the server's bot would answer twice), else this
# machine's MongoDB (127.0.0.1:27017, the database `warraft`). Files in
# target/run/files. Without the Discord sign-in, sign in by a bot's
# token (./new-bot.sh).
set -euo pipefail
cd "$(dirname "$0")"
. ./target-dir.sh
. ./local.env.sh
cargo build --release
mkdir -p target/run/bin
cp "$built/release/warraft" target/run/bin/
ln -sfn "$PWD/public" target/run/public
exec target/run/bin/warraft
