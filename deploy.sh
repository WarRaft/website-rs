#!/bin/bash
# The site built (build.sh), sent to the server and switched to. Nothing
# about the server is in this repository (it's public): where it is
# comes from your own ~/.ssh/config, by a host alias:
#
#   Host warraft
#       HostName <the server's address>
#       User <a deploy user, not root>
#       IdentityFile ~/.ssh/<its key>
#
# On the server: that user owning $WARRAFT_DIR, and allowed to restart
# the service alone (sudoers: `<user> ALL=(root) NOPASSWD:
# /usr/bin/systemctl restart warraft`). Logins by key only: no password
# is ever asked (BatchMode), and the server's key must already be known.
#
# Settings (environment): WARRAFT_HOST (ssh alias, default warraft),
# WARRAFT_DIR (default /srv/warraft), WARRAFT_SERVICE (default warraft).
set -euo pipefail
cd "$(dirname "$0")"

HOST="${WARRAFT_HOST:-warraft}"
DIR="${WARRAFT_DIR:-/srv/warraft}"
SERVICE="${WARRAFT_SERVICE:-warraft}"

# Only what's committed goes out, named by its commit.
if [ -n "$(git status --porcelain)" ]; then
    echo "uncommitted changes: commit them first" >&2
    exit 1
fi
REV=$(git rev-parse --short=12 HEAD)
./build.sh

SSH_OPTS="-o BatchMode=yes -o StrictHostKeyChecking=yes"
RELEASE="$DIR/releases/$REV"
ssh $SSH_OPTS "$HOST" "mkdir -p '$RELEASE/bin'"
rsync -a --delete -e "ssh $SSH_OPTS" target/x86_64-unknown-linux-musl/release/warraft "$HOST:$RELEASE/bin/"
rsync -a --delete -e "ssh $SSH_OPTS" public/ "$HOST:$RELEASE/public/"
# Switched to at once (a new link renamed over the old), then the
# service restarted; the last five releases kept to go back to.
ssh $SSH_OPTS "$HOST" "set -e
    ln -sfn '$RELEASE' '$DIR/current.new' && mv -T '$DIR/current.new' '$DIR/current'
    sudo -n systemctl restart '$SERVICE'
    cd '$DIR/releases' && ls -1t | tail -n +6 | xargs -r rm -rf --"
echo "deployed $REV"
