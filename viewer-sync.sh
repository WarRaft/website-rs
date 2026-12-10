#!/bin/bash
# The model viewer's renderer (public/js/viewer/): the WC3 extension's
# own files (wc3-rs extension/webview/editor), copied as they are, never
# edited here: run after they change there.
set -euo pipefail
cd "$(dirname "$0")"
from=../wc3-rs/extension/webview/editor
mkdir -p public/js/viewer
for f in light particles objects camera protocol; do
    cp "$from/$f.js" "public/js/viewer/$f.js"
done
echo "viewer-sync: copied from $from"
