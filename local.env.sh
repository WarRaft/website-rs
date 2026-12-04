# Sourced by run.sh and new-bot.sh: the settings of the site run here.
# .env's (not in git) if there is one, else this machine's MongoDB.
if [ -f .env ]; then
    set -a
    . ./.env
    set +a
fi
export MONGO_URL="${MONGO_URL:-mongodb://127.0.0.1:27017}"
export MONGO_DATABASE="${MONGO_DATABASE:-warraft}"
export FILES_DIR="${FILES_DIR:-$PWD/target/run/files}"
