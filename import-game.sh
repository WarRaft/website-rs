#!/bin/bash
# The game's (1.26a) unit and doodad models and their textures put into
# the asset store of a site (examples/import_game.rs): marked the game's,
# author Blizzard, a post each. The token: a bot's with the rights
# game_files and files. What's done kept in the state file: run again,
# it goes on. --update: the posts done written again from the game's
# tables (only those that differ).
#
#   ./import-game.sh <game folder> <site> <token> <state.json> [limit] [--update]
set -euo pipefail
cd "$(dirname "$0")"
[ $# -ge 4 ] || { echo "./import-game.sh <game folder> <site> <token> <state.json> [limit] [--update]" >&2; exit 1; }
exec cargo run -q --release --example import_game -- "$@"
