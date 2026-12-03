# WarRaft

The site of the WarRaft community: https://warraft.org/. An SPA: the
pages are made in the browser (`public/`: index.html, plain JS modules,
no framework, no build step); the Rust server (`src/`) makes no HTML: it
gives the files of `public/`, index.html for every other path, and JSON
under `/api/`. The same on this machine as on the server.

Caching: index.html names its files under a version, `/0/css/main.css`;
`deploy.sh` puts a new number there each deploy and nginx takes it off
(`/<n>/x` is `/x`, as the venus sites' `/flutter/<n>/`). So the files are
kept for ever (browsers, Cloudflare), a deploy is new addresses, and
index.html itself is never kept.

## What it is

The WarRaft community's home for Warcraft III: maps, models, textures
and the rest, and the games hosted for wc3-launcher's lobby.

- **Sign-in by Discord only**: no passwords, no accounts of our own
  (Discord's OAuth; the user is their Discord id).
- **Minimal design**: the look is the user's (the theme: light, dark or
  the system's, each made of one background colour the user picks;
  `public/css/main.css`, OKLCH), so the pages are plain structure.
- **Everything is a post**: a map, a model, a texture, an article and a
  comment alike, one kind of thing (MongoDB, the database `warraft`).
- **Posts form a graph**: any post may answer any number of others (a
  comment to two models at once, a map answering a thread and a
  texture); answers are links between posts, not a tree under one.
- **Navigation by tags**: no sections or folders; a post has tags, and
  the site is found by them (a tag a query: models, a race, a map's
  author ...).

## Posts

`src/posts.rs` (the collection `post`): a post is its author (a Discord
id), a title (none for a comment), its text (shown as text, never HTML),
up to 10 tags and up to 10 posts it answers (`answers`: ids). When it
was made is its id's time.

- `GET /api/posts?tags=a,b&before=<id>`: the newest with all those tags,
  50 a page.
- `GET /api/posts/<id>`: the post, the posts it answers, its answers.
- `GET /api/tags`: the tags and how many posts have each.
- `POST /api/posts` (JSON, signed in), `DELETE /api/posts/<id>` (the
  author's own).

The pages: `/maps`, `/models`, `/textures` are the tags `map`, `model`,
`texture`; `/t/a+b` posts with both tags; `/tags`; `/post/<id>`;
`/new?tags=…&answers=…`.

Tags (`src/tags.rs`, the collection `tag`): a tag is its canonical id
(what posts keep, `/t/model+asset`), its names one a language, and every
spelling that means it (`keys`: "Модели", "models", "mdx" are `model`),
so a post's tags are found however they're written and shown in the
page's language (`X-Lang`). `tags.json` is what the site starts with
(put in at start if not there); then admins edit names and spellings and
merge one tag into another (its posts moved) at `/admin`. A tag nobody
has yet is made by its first post, named in the poster's language. Kinds
are tags too: `model` + `asset` and `model` + `article` are different
searches.

Rights (`src/roles.rs`): a user's roles (`roles` in `user`); anyone
signed in posts and deletes their own; `admin` deletes any post and
edits tags; `superadmin` (given only in the database, by hand) also
gives and takes `admin` at `/admin`.

Signing in: `src/auth.rs` (Discord's OAuth2, `identify` only; the
session a random key in an HttpOnly cookie, only its SHA-256 in
`session`, 30 days).

## The Discord bot

The same binary runs @Raft, the community's bot (by
[discord-rs](https://github.com/WarRaft/discord-rs), `src/bot.rs`): its
old commands (BLP, PNG, icons ...) answered with where they went, the
WarRaft extension for VS Code. Only with `DISCORD_BOT_TOKEN` set (the
server's service): run here without it, or the bot would answer twice.
Its session is kept in Mongo (`discord_state`), so a restart resumes it.

## Working on it

- `./run.sh`: built and run here, at http://127.0.0.1:3000 (stop with
  Ctrl+C, run again after a change).
- `./build.sh`: the Linux binary (what the server runs).
- `./deploy.sh`: what's committed built, sent to the server and the
  service restarted (warraft.org isn't production yet: deployed after
  every change).

## The server

Its layout is its other sites': `/var/www/html/warraft/bin/warraft-linux`
(run by the systemd service `WarRaft`), `public/` beside `bin/`, nginx in
front (TLS) giving `public/` itself and the rest to 127.0.0.1:3000 (the
server's settings: the private nazarpunk/server).

Nothing about it is in this repository (it's public): no address, user,
password or key. `deploy.sh` reaches it by an alias of your own
`~/.ssh/config`, by key only (it never asks for a password):

```
Host warraft
    HostName <the server's address>
    User <its user>
    IdentityFile ~/.ssh/<its key>
```

The key's public half goes once in the user's `~/.ssh/authorized_keys`
on the server (`ssh-copy-id warraft`), and `ssh warraft` once to know
the server's key. A user other than root restarts the service by
`sudo -n` (sudoers: `<user> ALL=(root) NOPASSWD: /usr/bin/systemctl
restart WarRaft`).
