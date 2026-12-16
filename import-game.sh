#!/bin/bash
# The game's (1.26a) unit and doodad models and their textures put into
# the asset store of a site (examples/import_game): marked the game's,
# author Blizzard, a post an element (the model, its portrait, its icon,
# the textures only it has), the textures several share a post each. The
# token: a bot's with the rights game_files and files. What's done kept in
# the state file: run again, it goes on; posts made one a file before are
# put together, the addresses of those gone lead to theirs. --update: the
# posts done written again from the game's tables (only those that
# differ). --plan: what would be put together, nothing sent.
#
#   ./import-game.sh <game folder> <site> <token> <state.json> [limit] [--update]
#   ./import-game.sh <game folder> --plan
#   ./import-game.sh <site> <state.json> --found <user id>   the state file made again of the site's posts (only read)
set -euo pipefail
cd "$(dirname "$0")"
[ $# -ge 4 ] || [ "${2:-}" = --plan ] || [ "${3:-}" = --found ] || { echo "./import-game.sh <game folder> <site> <token> <state.json> [limit] [--update] | <game folder> --plan" >&2; exit 1; }
exec cargo run -q --release --example import_game -- "$@"
