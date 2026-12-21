#!/bin/bash
# What's committed built (build.sh), sent to the server and the site
# restarted. The server's layout (as its other sites have it):
#
#   $WARRAFT_DIR/bin/warraft-linux   the binary (the service runs it)
#   $WARRAFT_DIR/public/             the files it gives
#
# Nothing about the server is in this repository (it's public): where it
# is and who logs in comes from your own ~/.ssh/config, by a host alias
# (a key, never a password: BatchMode asks for none):
#
#   Host warraft
#       HostName <the server's address>
#       User <its user>
#       IdentityFile ~/.ssh/<its key>
#
# Settings (environment): WARRAFT_HOST (ssh alias, default warraft),
# WARRAFT_DIR (default /var/www/html/warraft), WARRAFT_SERVICE (the
# systemd service, default WarRaft).
set -euo pipefail
cd "$(dirname "$0")"
. ./target-dir.sh

HOST="${WARRAFT_HOST:-warraft}"
DIR="${WARRAFT_DIR:-/var/www/html/warraft}"
SERVICE="${WARRAFT_SERVICE:-WarRaft}"

if [ -n "$(git status --porcelain)" ]; then
    echo "uncommitted changes: commit them first" >&2
    exit 1
fi
./build.sh

SSH="ssh -o BatchMode=yes -o StrictHostKeyChecking=yes"
$SSH "$HOST" "mkdir -p '$DIR/bin' '$DIR/public'"
# The binary sent beside the old one, then put in its place at once (a
# rename: the running one isn't touched till the restart).
rsync -a --no-owner --no-group -e "$SSH" "$built/x86_64-unknown-linux-musl/release/warraft" "$HOST:$DIR/bin/warraft-linux.new"
# public/ as it goes out: index.html's version /0/ a new number (nginx
# takes it off, as the venus sites' /flutter/<n>/): every file's address
# new, so browsers and Cloudflare keep them for ever.
rm -rf target/public && cp -R public target/public
VERSION=$(date +%s)
sed -i '' "s#=\"/0/#=\"/$VERSION/#g" target/public/index.html
REV=$(git rev-parse --short HEAD)
rsync -a --no-owner --no-group --delete --exclude=".*" -e "$SSH" target/public/ "$HOST:$DIR/public/"
$SSH "$HOST" "set -e
    mv -f '$DIR/bin/warraft-linux.new' '$DIR/bin/warraft-linux'
    if [ \$(id -u) = 0 ]; then systemctl restart '$SERVICE'; else sudo -n systemctl restart '$SERVICE'; fi
    systemctl is-active '$SERVICE'"
echo "deployed $REV"
