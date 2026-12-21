# Sourced from the repo's folder: $built is where cargo builds the site
# (Work/.cargo/config.toml shares one folder among the projects there;
# elsewhere it's ./target). The local site's data, target/run and
# target/public stay in ./target.
built=$(cargo metadata --no-deps --format-version 1 < /dev/null | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')
