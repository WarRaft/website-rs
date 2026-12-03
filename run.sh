#!/bin/bash
# The site built for this machine and run here (public/ beside its bin/,
# as on the server).
set -euo pipefail
cd "$(dirname "$0")"

# .env (not in git): MONGO_URL, MONGO_DATABASE, DISCORD_CLIENT_ID,
# DISCORD_CLIENT_SECRET for the sign-in here (no DISCORD_BOT_TOKEN: the
# server's bot would answer twice).
if [ -f .env ]; then
    set -a
    . ./.env
    set +a
fi
cargo build --release
mkdir -p target/run/bin
cp target/release/warraft target/run/bin/
ln -sfn "$PWD/public" target/run/public
exec target/run/bin/warraft
