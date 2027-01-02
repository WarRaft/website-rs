# WarRaft (website-rs)

The WarRaft community's site, https://warraft.org/: maps, models, textures
and articles as posts, the games hosted for wc3-launcher's lobby, chat,
declarations, the @Raft Discord bot and an MCP server — one Rust binary
(`src/`, JSON under `/api/`, no HTML made) and an SPA (`public/`:
index.html and plain JS modules, no framework, no build step). The
repository is **public**.

## At a glance

- **Code:** `src/main.rs`, `http.rs` (routes), `posts.rs`, `meta.rs`,
  `tags.rs`, `authors.rs`, `edits.rs`, `proposals.rs`, `merge.rs`,
  `history.rs`, `translations.rs`, `series.rs`, `include.rs`, `embed.rs`,
  `maps.rs`, `declarations.rs`, `code.rs`, `files.rs`, `pixels.rs`, `units.rs`,
  `derived.rs`, `hidden.rs`, `games.rs` (with wc3-host), `chat.rs`,
  `notify.rs`, `auth.rs`, `oauth.rs` (assistants), `bots.rs`, `bot.rs`
  (@Raft by discord-rs), `mcp.rs`, `seo.rs`, `public.rs`, `roles.rs`,
  `import.rs`, `schema.rs` (the database's schema). Pages: `public/js/*.mjs` (`md.mjs` follows md-rs),
  `public/css/main.css`.
- **Run here:** `./run.sh` → http://127.0.0.1:3000 (`PORT` for another; Ctrl+C, run again
  after a change); the database is `.env`'s (not in git), else this
  machine's MongoDB (`127.0.0.1:27017`, `warraft`); files in
  `target/run/files` (`local.env.sh`). `./new-bot.sh <name>`: a site bot
  in that database and its token (no Discord sign-in here: sign in as a
  bot, `Authorization: Bearer <token>`).
- **Build / deploy:** `./build.sh` (the Linux binary); `./deploy.sh`
  (what's committed built, sent, the service restarted). warraft.org isn't
  production yet, but **deploy only with the user's OK**.
- **Related:** md-rs (Markdown rules, the server's truth), wc3-host (the
  host bot, built in), discord-rs, wc3-launcher (the lobby's client).
- **Next:** the asset store's interfaces (`war3skins.txt`:
  "Elements", "To do").

## Rules

- **No secrets in the repository** (public): no address, user, password
  or key; the server's settings are in the private nazarpunk/server.
- **Caching by address:** index.html names files under a version
  (`/0/css/main.css`); `deploy.sh` puts a new number each deploy and nginx
  strips it (`/<n>/x` is `/x`, as the venus sites' `/flutter/<n>/`), so
  files are kept forever (browsers, Cloudflare), a deploy is new
  addresses, index.html is never kept.
- **A page left asks for nothing and draws nothing:** a page reads by
  `api()` (dom.mjs): another shown (main.mjs `show`, `pageLeft`), its
  requests are aborted and never answered, and each page has an element
  of its own. A page's own `fetch` takes `pageSignal()`; what outlives a
  page (the chat, the account, a book's tree) says `page: false`; what's
  written always goes through, and moves the address only if its page is
  still there (`isConnected`).
- **The same here as on the server.** Destructive tests on the local site.
- **The database's schema is `src/schema.rs`:** every collection, every
  field, what it is. A new collection or field goes there first. At
  start each collection is made if missing and given its schema as
  Mongo's validator (`warn` for now: a write that doesn't fit is logged
  by Mongo, not refused; `error` once the site's data all fits), then
  checked whole: what doesn't fit, and collections it doesn't name, said
  as `[schema]` lines.
- **The bot runs only with `DISCORD_BOT_TOKEN`** (the server's service);
  run here without it or it answers twice.

The WarRaft community's home for Warcraft III: maps, models, textures
and the rest, and the games hosted for wc3-launcher's lobby.

- **Sign-in by Discord only**: no passwords, no accounts of our own
  (Discord's OAuth; the user is their Discord id).
- **Minimal design**: the look is the user's (the theme: light, dark or
  the system's, each made of one background colour the user picks, and
  an accent, the links', its lightness the theme's; `public/css/main.css`,
  OKLCH), so the pages are plain structure. Signed in, it's kept with the
  account (`PUT /api/me/theme`, `/api/me`'s `theme`; `theme-sync.mjs`:
  the account's taken as a page opens, the user's changes sent), the
  same in every browser; the launcher's "The launcher's colours on the
  site" puts its own look in it (wc3-launcher `colors.rs`: the system's
  or the desktop's palette): a scheme's palette (`palette-light` /
  `palette-dark`: background, block, text, link, border; auth.rs
  `theme`) is shown as it is (main.css `:root.palette`, nothing held in
  a band), till that scheme's background or accent is picked on
  /settings, where it's shown and can be dropped. Three columns, as the
  launcher's window: on the left the menu: at its top the user (their
  page, the unread count on their picture; no site logo: the tab's icon
  says the site), the sections, VS Code, the launcher, Support (the
  monobank jar, as the READMEs' button), New post, at its foot the
  switches; a book's page its tree after it ([Series](#series)). What
  is one's own (notifications, files, management, rights, sign out) is
  buttons on one's page (`/u/<name>`), the rights a section shown by its
  button, then one's posts narrowed by a chain of tags (`?tags=a,b`;
  `GET /api/tags?author=<id>&with=…`); the
  page in the middle; the chat on the right (`chat.mjs`); the side ones
  stay in sight, the page scrolls. Narrower than 1200 px the chat is a
  drawer from the right (the menu's Chat), on a phone (860 px) the menu
  one from the left too, both opened from a bar on top (the page shaded
  under; a link followed, Esc or the shade close it). The theme's switch
  three buttons together (light, the system's, dark: `theme-switch.mjs`);
  icons SVG (`icons.mjs`, the text's colour), their names as tooltips.
- **Everything is a post**: a map, a model, a texture, an article and a
  comment alike, one kind of thing (MongoDB, the database `warraft`).
- **Posts form a graph**: any post may answer any number of others (a
  comment to two models at once, a map answering a thread and a
  texture); answers are links between posts, not a tree under one.
  A post's page shows its thread as a tree all the same: answers of
  answers to any depth (each under the first post it answers that's
  there), answered in place; past 8 levels a branch goes on on its own
  page (`/post/<id>` of the deepest shown), as deep as anyone answers.
- **Navigation by tags**: no sections or folders; a post has tags, and
  the site is found by them (a tag a query: models, a race, a map's
  author ...).


## Posts

`src/posts.rs` (the collection `post`): a post is its author (a Discord
id) and one text, markdown (below) whose own elements, HTML-like as
GitHub's markdown takes HTML, say the rest, so any post can be a file
(a map's README.md is its post):

```
<title>Last Guards</title>
<tags>map jass</tags>
<reply>6b11…</reply>
<preview>6b11…</preview>
<minimap>6b11…</minimap>
<lang>ru</lang>
<declaration>native CreateUnit takes player id, integer unitid, real x, real y, real face returns unit</declaration>
<map></map>
```

A post's files aren't in its text: they're its `files` (ids, in order),
given beside it (`{text, files, rev}`; an edit without them keeps them),
kept with each version of its history. A `<files>6b11… 6b11…</files>` in a
text sent (the extension, an assistant, an older version) is taken out of it
and read as them.

Each at a line's start, outside code blocks and a `>>> ` quote, across
lines if it likes; the lists split at whitespace (a tag is one word;
its `#` is the mark, not the name: `<tags>#map</tags>` is `map`),
given more than once together; one title, preview, minimap. The server
reads them (`src/meta.rs`) from md-rs's tree (the site's Markdown,
as the page reads it; `META`): a title (none for a comment), up to 10
tags, up to 10 posts it answers, the poster's files, a map's pictures
(images of the poster's: the preview, a map may have none, and the
minimap, WebP from VS Code; shown side by side above the text and as
the post's thumbnail in lists). The text is kept whole; what they say
beside it, for finding. A `#tag` in the text is a link, not a tag. When it
was made is its id's time.

- `GET /api/posts?tags=a,b&before=<id>`: the newest with all those tags,
  50 a page.
- `GET /api/posts/<id>`: the post, the posts it answers, and its
  thread: every post under it, any depth (oldest first, up to 1000;
  `more` when there are others).
- `GET /api/users/<Discord name or id>`: a user's public page (`/u/…`:
  name, avatar, since when, their Discord profile's link; their posts
  by `GET /api/posts?author=<id>`). A mention (`@name`, `<@id>`) in a
  post is a link to it, and so is a post's author.
- Notifications (`src/notify.rs`, the collection `notification`): a
  user answered (their post in a post's `<reply>`) or mentioned in a
  post gets one, one a post (not its author; a mention in code none).
  `GET /api/notifications` the newest 30 and the unread count; `POST
  /api/notifications/<id>/read` one read (followed from `/notifications`,
  a page of its own, no popup),
  `POST /api/notifications/read` all ("Прочитать все"). `GET /api/ws`, a WebSocket (signed
  in, from this site's pages: Origin is Host; else no one's, the chat
  read only), says the unread count and
  each new one as it's made, to every open tab: the menu's user and
  `/notifications` show them without a reload (pinged every 30 s; nginx passes the
  Upgrade for that one path).
- The menu's pages (New, Games, Maps, Models, Textures, Tags, Authors,
  Users, Declarations) have one head (`list-head.mjs`): the title (its
  about a tip), a search box (and the page's own controls: Games' filters),
  chips (tags in, left out, offered with how many they'd leave). What's
  chosen is in the address (`?q=&tags=&not=`) and kept in the browser per
  page (localStorage), not on the profile: a page opened bare shows what
  was left there. (The maps' `hide=` sets stay the launcher's: hidden.rs.)
- Text search (`search.rs`, tantivy, in memory: made from the posts at
  start, kept in step soon after a write and every minute): `GET
  /api/posts?q=` finds words in titles, texts, `<author>`s, files' names
  and game paths, ranked (the best first, paged by `skip`), a word's forms
  (Russian, English stems), one mistyped by a letter, the last as a
  prefix, a name's parts (`CreateUnit`: "create unit"); `GET /api/tags?q=`
  counts tags among what it finds. Till the index is made, `q` searches
  as before (a pattern).
- `GET /api/tags`: the tags and how many posts have each. `?with=a,b`
  (canonical ids): the tags the posts with all of those have beside
  them, and how many such posts each: a tag's page (`/t/a+b`) offers them
  under its title (`#tag n`, a line above saying they narrow it), each narrowing it by one more tag, only
  what finds something.
- `POST /api/posts` (JSON `{text}`, signed in), `DELETE /api/posts/<id>`
  (the author's own). `?into=<another>`: what it had is in that post now
  (src/moved.rs, the table `moved`): its address, its answers and the
  `<replaces>` of it lead there; restored, it's its own again.
- `PUT /api/posts/<id>` (JSON `{text, rev}`, the author's own): the
  post written anew, read as a new one (its `edited` time kept, shown
  as "edited"); only if it's still the version `rev` it was edited from
  (each write makes one more; an accepted proposal too), else 409 with
  its `text` and `rev` now: nothing written meanwhile is lost (the page
  shows the post as it is now: take it, or save over it). What stays as it was: what it answers (`<reply>`, its place
  in threads) and a map version's files (a new version is a new post);
  files and pictures it had pass even if deleted since. Nobody is told
  again.

The pages: `/maps`, `/models`, `/textures` are the tags `map`, `model`,
`texture`; `/t/a+b` posts with both tags; `/tags`; `/post/<id>`;
`/new?tags=…&answers=…`. A tag of a model's, a texture's or a map's post
(its `kind`) leads to that page with the tag chosen (`/models?tags=a`),
as one on the page's own cards; others' tags to `/t/a`.

Tags (`src/tags.rs`, the collection `tag`): a tag is its canonical id
(what posts keep, `/t/model+asset`), its names one a language, and every
spelling that means it (`keys`: "Модели", "models", "mdx" are `model`),
so a post's tags are found however they're written and shown in the
page's language (`X-Lang`). Tags are the site's alone: no list of them in
the code, nothing compared or put back at start (a list there undid what
was merged on the site). A tag nobody has yet is made by its first post,
named in the poster's language; admins edit names and spellings and merge
one tag into another (its posts moved) at `/admin` or by MCP. Kinds
are tags too: `model` + `asset` and `model` + `article` are different
searches.

Rights (`src/roles.rs`): each an action: `delete_posts` (anyone's),
`tags` (the site's tags: names, spellings, merging, deleting one no
post has: `DELETE /api/tags/<id>`, MCP `delete_tag`), `post_tags`
(posts' tags: tag proposals to anyone's post decided), `authors`
(the authors' table; author proposals decided), `files` (anyone's
deleted, marked exempt), `limits` (the upload limits), `translations`,
`edits`, `game_files`, `reports`. Anyone signed in posts, edits and
deletes their own posts and proposes changes to others'.

Rights are given by tokens (collection `grant`): one right each, to
whom, by whom, when, until when or for good. A token is never changed:
it's taken back (`revoked`, kept) or runs out; given again, it's a new
one. So the tokens are the log of rights, nothing besides. A user's
rights are those of their tokens in force. Anyone gives tokens of the
rights they have themselves (none by an assistant's token) and takes
back those they gave; anyone takes a right off themselves (all their
tokens of it). The one role is superadmin (`superadmin: true`, set only
in the database by hand): gives any right, to themselves too, and takes
back any token. A token stays when its giver's are taken back. Bots are
made by a superadmin. Rights and tokens are public. The rights users had
before tokens were made a token each right at start (`by` null).

On the user's page (`/u/<name>`, `#rights` opens them;
`public/js/rights.mjs`): each right with what it lets do; one the asker
gives or takes is a toggle; a toggle switched is a change kept aside,
all of them applied (or cancelled) by a bar under them: those on given
together (`POST /api/users/<id>/grants {rights, expires}`, a token each,
until the one date chosen or for good), those off taken (`DELETE
/api/users/<id>/grants/<right>`, the asker's tokens of it, all of them
by a superadmin or off oneself); one's own right, not a superadmin's, a
button taking it off oneself, asked beside it first; locked ones a
cross on the knob. Under them every token (`GET
/api/users/<id>/grants`), each taken back by `DELETE /api/grants/<id>`.
`GET /api/users/<key>` gives the rights and `giveable` (what the asker
gives). The user's header (picture, name, buttons, each only its icon)
is atop their own pages too (notifications, files, management), the
page's button pressed. `/users` (the menu) is everyone, the newest
first (`GET /api/users?q=&has=a,b&skip=`, anyone): found by name as
it's typed and narrowed by tags one after another, as `/t/` narrows
posts: `bot`, `superadmin`, each right; the chain kept in the address,
each tag taken away by its ×, those the found have besides offered with
how many each leaves.

Proposals (`src/proposals.rs`): an answer proposes, to the post it
answers directly (not further up the thread), tags added `<tags add>`,
taken away `<tags rm>`, an author added `<author add>`, taken away
`<author rm>` (its own `<tags>`, `<author>` stay its own). Published, they're
taken out of its text and kept apart, shown above it; one its poster
decides is applied at once, one changing nothing isn't kept. Written in
an edit, a line says in their place that changes are proposed in an
answer of their own (reasons and proofs are edited in freely). Anyone
signed in votes for or against (`PUT /api/proposals/<id>`, `{accept}`);
the vote of who decides (the post's author, the right `post_tags` or
`authors`) applies it (the post's text changed as if its author wrote
it) or rejects it, who and when shown on it and in the changes log
(`GET /api/proposals/log`, at `/admin`).

`/proposals` ("Правки", from the user's header, how many wait for them on
its button): every kind in one place, in three lists: made to the user's
posts (`to_me`), to others' posts where a right of theirs decides
(`by_right`), made by them (`sent`); open or decided, each with its post,
its answer's words, a translation's units beside what they translate, and
decided there. `GET /api/proposals?box=&state=&skip=&limit=`;
`GET /api/proposals/count` the open ones of each list. One is counted
once (their own in `sent` alone); those whose post or answer is deleted
aren't there. The newest 5000 of the site are looked through.

### Translations

`src/translations.rs`, `src/units.rs`. The author writes in their own
language and does nothing more for translations: the post says which
(`<lang>ru</lang>`, a language's code: `ru`, `en`, `pt-BR`); without it
the post isn't translated. A translation is an answer to it whose text
starts with `<translation>ru → en</translation>` (`->` too): the post's
text (Translate under the post puts it in a reply's form:
`GET /api/posts/<id>/source?from=<lang>`, the post in that language,
its elements but the title taken out) with what the translator knows
translated and the rest left as it is.

- Units: the text is cut by md-rs's tree, as the page reads it (`units.rs`):
  the title, each heading, small text, list item, table cell, callout's
  title, quoted line, paragraph (plain lines between empty ones). Code
  blocks, formulas' blocks, includes, the other elements and the marks
  aren't translated. A translation's units are the source's, in order
  (else refused, the first that differs said); one as the source has it
  isn't translated; inline code, links' addresses, formulas and
  `@words` stay the same (else refused).
- A chain: the source is the post in the language translated from (its
  translations into it, else the original), so English made of Russian
  and Chinese made of English work; each unit remembers the language and
  the hash of the text it translates.
- A proposal (`what: translation`): the post's author or the right
  `translations` accepts it; theirs are accepted at once. Its answer's
  text is folded in the thread (the post again).
- Kept by the hash of the text translated: the author changes a unit,
  its translations stop matching and drop out (those made of them too);
  the text coming back, they match again. Of a unit translated twice
  the last accepted is shown.
- Shown: the reader's languages (Settings, `localStorage` `langs`; else
  the browser's; `?langs=` to the API, else Accept-Language), each unit
  in the first of them it's in, else the original: the whole post always.
  `GET /api/posts/<id>` gives the post's `lang`, `translations` (each
  language's share: per cent of the original's letters) and `shown`
  (`title`, `text`, each unit's language: null when all is the
  original). Under the post: its languages and shares, a note when some
  of it is in another language, Translate.

### Edits proposed

`src/edits.rs`. A post is edited by its writers only: who posted it and
the site's users its `<author>`s name (the authors' table, `user`); so
an author added to a post edits it too (its authors: see Authors). Anyone else proposes: Propose
an edit under the post opens its text with `<edit><id> <rev></edit>`
first; sent, it's an answer (`<reply>` to the post alone) and a
proposal (`what: edit`) holding the whole new text and the text it was
made of. Edits are kept for good and shown to all as a diff under
their answer. Decided as the other proposals are: accepted, what of it
wasn't taken yet is put into the post as it is now (if the post changed
where some of it goes: 409, nothing put); rejected, it's only read.
And as a new version isn't all good, the post's writers (or the right
`edits`) may take it in pieces instead; all taken, it's accepted. A click picks a change; Take the picked (or Take all) puts
them into the post's edit form (`POST /api/proposals/<id>/merge`,
`{onto, take}` → `{text, states}`, `src/merge.rs`: a change goes where
the lines it changes are, if they're there unchanged), so the text is
put together from several proposals and edited further; saved, it's
their edit, which says what it took (`took`): the proposal marks those
changes taken (`taken`), the history's version names whose proposals
it took from. Nothing of it is in the post's text. Each change shows
whether it's taken, in the post already, or can't go (the post
changed there).
An edit keeps what the post answers and its authors (proposed
apart, `<author add>`, `<author rm>`) and adds no files.
Translations (above) are the other proposal kept for good; tags' and
authors' go with their answer.

### Maps

`src/maps.rs`. A post is a map's when it says so: `<map></map>`, a pair
as every element is, nothing in it (what the map is its file says; the
text stays the author's, a new version never rewrites it). VS Code's
publishing writes it (posts are made from the editor: a map post with
more than one map file, .w3x or .w3m, is refused as forged; with none
only if it was a map's already, its first file's bytes gone, replaced
by its versions). A map uploaded from the site, without it: a post
answering none (no `<reply>`), of no other kind, with one map file is a
map's, `<map></map>` put in its text as it's posted or edited (the text
says what it is). The post gets the tag `map` and its kind. One way for
both, the editor's and the site's: the site makes the rest of a map's
post of its file, put in its text: no `<title>`, the map's name (its
header's, else its file's); neither `<preview>` nor `<minimap>`, the
map's own (`war3mapPreview`, `war3mapMap`: made files of the map's
owner, as pixels, `charged` 0). A version (an answer to a map post with
a map file) without a title: the map's and its version. The editor
sends only the file and the README.

Kinds of posts: `kind` (indexed): `map`, `declaration` (Declarations, below: its
table `declarations`), `model`, `texture` (Asset store). Each kind a table of its own beside the posts, of what
its files (or its declaration) say, for finding: `maps`, a row a map
post (its id), made anew from its newest version (an answer of its
author's with a newer file; a post of no version, not from the editor:
its own file) when the post, a version or its files change (made,
edited, deleted, restored; a version uploaded, settled, deleted): its
w3i's name, author, description, players, layout, forces (read once a
file's bytes, wc3-host's `map::info`), the file, the post's title,
pictures (the editor's preview and minimap), who posted it. At start
every row is made again; a map post without it (of before, or from the
site: of no kind, answering none, one map file, or the tag `map` and
its versions) gets `<map></map>` in its text, a version of the site's own
(`site` in its history, WarRaft's), and declarations' posts their kind.
`GET /api/maps` (Games) finds and filters there.

### Declarations

`src/declarations.rs`. A post describing a declaration of the game's
scripts (a native, function, type, global) says so with it whole, one
line of JASS: `<declaration>native CreateUnit takes … returns unit</declaration>`. The server
reads it: its name, its arguments; a `@param` naming no argument is
refused. The site shows it as the post's code header. The post's kind is
`declaration`; what the declaration says is the table `declarations` (a row a
name, the name its `_id`: the post, the declaration, what it is, its
arguments), made from the post's text whenever it's written (a name it
no longer says let go; the text stays as written). One post a name: the
first is its post (a new post claims its name before it's kept: two at
once, one wins), and a later post with the same name becomes an edit
proposed to that one (above), so a name can't be taken and left behind.
At start, once, what was `<native>` (the table `natives`, the kind
`native`) is made `<declaration>` in every text (posts, versions, the
gone, proposals) and moved.

- `GET /api/declarations/<name>`: `{name, declaration, post, title}`, 404 if none.
- `/declarations`: the menu's head as everywhere, found by name and by
  the posts' tags (`jvm`: what jvm gives, wc3-run's `jvm.j`).
- `GET /api/declarations?q=<part>&tags=&not=&from=<n>`: names containing it (any case), those
  starting with it first, 50 from the `from`th (lists load more as they are scrolled: dom.mjs `moreButton`).
- Its doc comment's tags are callouts (`@` is a user here): `> [!PARAM]
  x` (checked against its arguments), `[!BUG]`, `[!PATCH] Blizzard 1.00`
  (whose version first, then it, a note after: `UjAPI 1.0.12.57`,
  `jvm 0.1`; one a version it came with there; checked),
  `[!EVENT]`, `[!ASYNC]`, `[!PURE]`, `[!EFFECT] read` (checked; what a call does
  besides its value: `read`, `create`, `write`, `wait`; none and no
  `[!PURE]`: `write`), `[!COMMONAI]`, with GitHub's
  `[!NOTE]` …: translated as any text, read back by the editor.
- `GET /api/declarations/all`: every one with its post's text
  (`[{name, declaration, post, text}]`).
- The editor (wc3-rs's VS Code extension) asks only for those it wants,
  and keeps them: `POST /api/declarations/lookup` `{names, text: true}`
  (500 names at most a request: `[{name, declaration, post, rev,
  text}]`, a name not there has no post); then `GET
  /api/declarations/version` (`{version}`: on by one whenever a
  declaration's post is written or goes, `meta` `declarations`), and
  only when it's changed the `rev`s of those it keeps (`lookup`
  without `text`), the changed asked again.
- `/declarations` finds them by any part of the name. jassdoc's (common.j, common.ai, Blizzard.j with its code, the types)
  were posted so, in English (`<author>jassdoc</author>`).
- Linked: in any post, a name of a ```jass (vjass, zinc), ```lua or
  ```angelscript (as) block, or an `inline` code that's one name, is a link to the post
  describing it, its declaration the tip (`public/js/code.mjs`: those
  blocks coloured too; the page's names asked at once, `POST
  /api/declarations/lookup` `{names}`). AngelScript's types are told by
  their place (`unit u`, `A@ a`, `array<K@>`, `class A : B`), words like
  `in`, `delete`, `final` are keywords only in theirs; what's after a `.`
  is neither coloured nor linked.
- Every code block has its tools over its top right corner (shown when
  pointed at; always on a touch screen): its language, Copy (a tick a
  moment after), Full screen (a modal dialog, coloured and linked as the
  block; Esc, ✕, a click around it or a link followed closes it):
  `codeBlock` in code.mjs.
- Where it's used: a post keeps the names of its code (`idents`: those
  blocks' words, not in strings and comments, and one-name inline
  code; made for older posts at start); a native's post lists the
  posts whose code has its name (`used_in`, 50 newest).

### Series

Posts read in an order (a book, a documentation). The order is the
book's post's (`src/series.rs`), one of two; nothing else is written:

- **`<sidebar>`** (a post element, md-rs `META`): a list inside (`- `,
  two spaces a level), each item a link to a post (`[[Title]]` or a link
  to `/post/<id>`: its first) or a group (words only, its children under
  it). Shown beside the book's post and every post in it as a tree
  (`public/js/book.mjs`): a link with children opens its post, the arrow
  beside it folds; a group's words and arrow both fold; the way to the
  post shown open, the post marked; folding by hand kept for the book
  while the site is open. ← → go through its links top to bottom.
- **Books in books:** a link to a post that has a `<sidebar>` of its own,
  given no children here, has that book's tree under it (4 deep at most,
  a book once: no loops). A book in another's sidebar is shown in the
  outer one: the outermost's tree, its order. A big tree is loaded
  within 600 items, the books on the way to the post always; the rest
  are asked when opened (`GET /api/books/<id>`).
- **Else a numbered list** of links in the post's text (`1. [[Title]]`,
  an item's first): the ← → bar only.

A post is in a book whose sidebar links it, any post (each book's links
kept on it, `book_links`, each link's post or null, indexed: on every
write and at start; the tree is read from them, titles not looked up on
every page); else in
a numbered contents of a post it answers. `GET /api/posts/<id>`'s
`series`: `{of, n, count, prev, next, sidebar}` (`n` none on the book's
own page: no bar there; `of` the outermost book). On the book's page its
posts (`contents`) are folded to their titles in the thread, shown there
on asking. A long post (and answer) has its reply button at its end too.

**Layout with a book** (`main.css`): the menu, the tree, the page, the
chat. The tree's right edge dragged sets its width (`--book`, 200–560px,
kept in the browser's `localStorage`; a double click: back to 264px). Under 1500px the menu its icons only (names in tooltips); under
1200px the chat a drawer; under 1024px the tree a drawer too (**Contents**
in the menu, the bar's book on phones).

### Code checked

A post's ```jass and ```vjass blocks (in quotes too) are read by the
plugin's parser (jass-rs; `src/code.rs`): the syntax only, the game's
natives not known here (so a name isn't checked); a block that isn't a
whole file is read as a function's body (an example's piece). Never
refused: the editor shows the problems before it's sent (`POST
/api/code/check`), each a link to its line, and sends it as it is when
asked; a post made or edited answers with them (`code`), MCP's
create_post, edit_post and replace_in_post give them (`code_problems`).

`import_docs` makes a folder of Markdown posts in one call: plain
Markdown or Writerside's topics (its `.tree` the order and the start
page, `labels.list` the labels). The contents file the main post with a
numbered list of the others (a series), the others answers to it; links
between the files their posts' addresses (`/post/<id>#…`, a site's own
link: followed in the page). Writerside's made ours (`src/import.rs`):
`{style="note"}` quotes callouts, `$x$` and ```` ```tex ```` formulas,
`<code-block>`, `[[[text|x.md]]]`, `<include from element-id>` (the
snippet's text copied), `%var%`, labels `#ShortName`, `<format>`, `<a>`,
`<tooltip>`, `<compare>`, `<table style>` (its header row `<th>`),
`<procedure>`'s `<step>`s numbered, a picture by its name (Writerside's
images folder); a paragraph's wrapped lines joined (the site
breaks a line where it's broken); `languages` renames code blocks'
(`sql` → `jass`). Each post keeps its file (`import: {book, path}`):
imported again with `book`, the same posts change (only those whose
text did), new files' are made, those of files not sent are kept and
listed.

### History

Every version of a post's text is kept whole (`src/history.rs`,
`post_rev`): its number (`rev`), who wrote it, when, how (`post`,
`edit`, an accepted `proposal`, a `revert` to an older version, `start`:
a post edited before the history was kept, its history begins there),
lines added and removed. Diffs are made when shown (Myers, `similar`:
lines, then a changed line's words against the line it replaces).
`/post/<id>/history` (the post's "edited" leads there) lists them and
shows the one picked against the one before; its author puts an older
text back, a new version (nothing in the history is rewritten). Anyone
sees a post's history, as they see the post.

`GET /api/posts/<id>/history`, `GET /api/posts/<id>/rev/<n>` (its text
and `diff`), `PUT /api/posts/<id>` with `revert: <n>` beside `text`,
`rev`.

A deleted post is kept 30 days (`post_gone`, the post as it was; its
versions marked `gone`), seen and restored by its author or whoever
deletes posts (`/files`, "Deleted posts"; `GET /api/deleted-posts`,
`POST /api/posts/<id>/restore`). Its notifications don't come back; the
proposals made by it (an answer) wait, not decided or taken (410) till
it's back. Then the hourly sweep (`history::sweep`, not Mongo's TTL,
which would leave the tails) takes it for good with every tail: its
versions, the proposals to it, the open ones from it (the decided stay,
the record of the post they changed), the books' links to it
(`series::linking`, as on deleting and restoring). A post at a time,
claimed first (`sweeping`; a restore claims it as `restoring`, so the
two never meet), its record last: cut short, the next hour does the
rest.

Signing in: `src/auth.rs` (Discord's OAuth2, `identify` only; the
session a random key in an HttpOnly cookie, only its SHA-256 in
`session`, 30 days).

## Markdown

A post's text is markdown as Discord writes it, read by our own parser:
its rules' source is [md-rs](../md-rs) (the server's: every reading of a
text here is its tree; what the server says about a text is what the page
shows), `public/js/md.mjs` (no DOM: the extension may use it too) follows
it, and md-rs's check-js.sh compares the two: `#`, `##`,
`###` headings, `-#` small text, `>` and `>>>` quotes, `-`, `*`, `1.`
lists, what's of one platform alone (`> [!JVM]`, `> [!UJAPI]`,
`> [!REFORGED]`, a title after it or none: `platforms.mjs`; the game's own
text around it. Shown as that text is, beside a thin line and the
platform's name, never a filled box: there's much of it. Folded by its
name; a post with some has each platform's switch above its text, kept
for every post in the browser: off, its parts are folded to their names,
not hidden), callouts (a quote whose first line is `> [!NOTE]`, `[!TIP]`,
`[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]`, GitHub's and Obsidian's,
then its own title if it has one: a box of its kind's colour and icon),
code blocks with a language (closed by as many backticks as they
opened with: ````` ```` ````` lets ```` ``` ```` be its text; ```` ```mermaid ````: a diagram, drawn by
Mermaid as GitHub and Writerside draw it: `public/js/vendor/mermaid.min.js`,
MIT, loaded only by a page that has one; the theme's colours, drawn again
when it changes; labels text only, `public/js/diagram.mjs`), formulas (`<math>x^2</math>` in a line, `<math>` and `</math>` each a
line of its own a block, as HTML's element but LaTeX's math in it:
`public/js/tex.mjs` reads a part of it into MathML, the browser draws it:
no library, no fonts), another post's part
(`<include>https://warraft.org/post/<id>#heading</include>` on a line of
its own, the address as the address bar has it: a post's page puts the
heading read in it as it's scrolled; an id never changes, a title may;
that heading's section, to the next heading as high, or with no heading
the whole text; read when shown, so it's never a stale copy:
`GET /api/include?id=&h=`, `src/include.rs`; shown under a link to its
source, its own includes only links), HTML's tables (`<table>` and `</table>`
each a line of its own, `<tr>` rows of `<th>` and `<td>` cells,
`colspan`, `rowspan`; a cell's content markdown, never HTML); `**bold**`, `*italic*`, `_italic_`,
`__underline__`, `~~strike~~`, `||spoiler||`, `` `code` ``,
`[text](https://…)`, bare links, `\` escaping; links between posts:
`[[Title]]` a post by its title (any case; of several, the linking post's
author's, else the oldest: `GET /api/titles?t=<titles, a line each>&by=`;
none: shown dashed), `[[Title#Heading]]` its heading, `[[#Heading]]` and
`[text](#heading)` the post's own, `|text` its text; `[](/post/<id>#heading)`
with no text (Writerside's `[](x.md)`, the importer's) named by what it
links to, as it's named now: the post's title › the heading's words
(`GET /api/links?k=<id or id#anchor, a line each>`, `posts::link_names`;
the post's page has it in its HTML too), `[](#heading)` that heading's
words, any other address itself; a heading's id its
words lower-cased, joined by `-` (`slug`; a `#` link beside it), an
address's `#…` scrolled to once the post is drawn; `#tag` (a link to its
posts) and `@name`, `<@id>` (a user); a post's elements (above). Its tree knows where
every part is in the text (each character in exactly one part), so one
parse gives both the post shown (`md-dom.mjs` `render`: elements and
text nodes, never HTML; links only http(s)) and the editor
(`md-dom.mjs` `editor`): Discord's, the text as typed with its marks
dimmed and what they mark styled while it's typed; Ctrl+B, I, U; its own
undo; images pasted uploaded, files and whole folders dropped anywhere on
the form (a new post's: on the page) too (uploader.mjs: a row each with
its folder, three at once, a failed one tried again, up to 300 a post);
every element a text may have is listed beside it, put in by a press
(elements.mjs: a new element is added there too). As Discord's, `#` and `@` offer
a list as they're typed (↑ ↓, Enter or Tab, Esc): tags by any spelling,
the most used first (`GET /api/tags/search?q=`), users by name
(`GET /api/users/search?q=`, signed in); inside `<tags>`, tags as
words are typed. A shown `#tag` is a link to its
posts (`/t/<as written>`: any spelling finds the tag).

## Authors

Who made a thing, not who posted it: `<author>`s in a post, a name
each (up to 10), any text, kept as written (`<author>Мой кот
Василий</author>`; the post's `credits`, their keys `credit_keys`:
trimmed, spaces one, lowercase; a name twice is once).

The site's users the names are (the table below) write the post with
its poster (Edits proposed), but its authors are the poster's to
change: theirs taken as they are, and the right `authors`'. An author
takes away only themselves: in their edit, the others they took away
are put back and the names they added taken out (the page says so;
`PUT` answers `authors_restored`, `authors_dropped`). Proposed in an
answer (`<author add>`, `<author rm>`), they're decided by the poster
or the right, an author's own name taken away by them too. Each author
come or gone is a row of the post's history of its own, beside its
version (`authors_added`, `authors_removed`).

Who that is lives apart, in the authors' table (`author`): a person,
the names posts give them (an alias is one person's) and their
profiles. Kept is what names them, never a link: a Hive Workshop
member's number (any of its link forms), XGM's name, an e-mail (to
write to them, no sign-up), their own site's address (a studio's), this site's user (their Discord id). Links
are made from it when shown, so a site changing its links changes
nothing. Edited on the author's page (`PUT /api/authors/<name>`) by the
right `authors`, and by the site's user a record names (theirs,
all but who they are). A name nobody linked is an author all the same.
The user a record names writes the posts crediting them (Edits
proposed). `/authors` finds them by any name, `/authors/<name>` shows one with
their profiles and works (`GET /api/posts?credit=<name>`: all their
names'); the editor suggests known names in `<author>`.

## MCP

`https://warraft.org/mcp` is the site's MCP server (Model Context
Protocol, Streamable HTTP; `src/mcp.rs`): an AI assistant given it
finds and reads what the site shows anyone. Read-only, nobody signed
in: the pages' API asked as a visitor. JSON-RPC answered as one JSON
body, no streams, no sessions.

| Tool | What |
| --- | --- |
| `search_posts` | posts by words (title, text, author), tags, author; 50 a page |
| `get_post` | a post: text, tags, author, files (versions, downloads), its thread; its language and translations, `langs` to read it in them |
| `find_native` | the post describing a JASS native (function, type, global): by its exact name, or names containing a part |
| `translation_source` | the text a post's translation from a language is made of |
| `post_history` | a post's versions: who, when, how, lines added and removed |
| `get_revision` | a version's source and its unified diff against the one before |
| `list_tags` | the tags and their counts |
| `search_authors` | authors by any of their names |
| `get_author` | an author's names, profiles, newest works |

What users wrote is handed on as data, said so in the server's
instructions and beside every answer. Connecting: Claude Code
`claude mcp add --transport http warraft https://warraft.org/mcp`;
claude.ai and others: a custom connector with that URL.

## Cloudflare

A file deleted is dropped from Cloudflare's cache too (images are kept
there a year): with `CLOUDFLARE_ZONE_ID` and `CLOUDFLARE_TOKEN` (an API
token with only Zone · Cache Purge · Purge for the site's zone) in the
service's environment; without them nothing is asked.

## Map versions

A map's versions are semver: a major (2.0.0 after 1.x) is a remade map,
kept beside the old; a minor or a patch is an update. A map's versions are
the files of its posts and those uploaded for it (`X-Map`: the map's
post); when one is uploaded or deleted they're settled all at once,
under one lock (`files::settle`): of each major the highest is the
newest and the rest are replaced by it (`replaced_by`), however many
were uploaded together and in whatever order they finished. Replaced: they're counted in the owner's limit no more at once
(the room checked with them gone: `GET /api/files?map=&version=` says
how much is `freed`), their links redirect to the newest, and their
bytes go 7 days later (`KEEP_DAYS`, an hourly sweep; the record stays,
`gone`, so old links still lead on). "Мои файлы" shows a replaced file
and when it goes; a post shows the newest in its place. A map's post (tagged #map) also gets `latest`, its thread's newest version, shown as its download and its badge even when its own file is deleted.

Nothing is lost to a reboot mid-way: every step is one write that can
be made again (a blob lists its files' ids, `$addToSet`/`$pull`; an
upload is written `uploading`, its map to `settle`, and
finished after its bytes are in place; the room is checked again as
its record is written, under the same lock, so two uploads can't both
take the last of it), and `files::repair` (at start,
then hourly) finishes or undoes what was cut: unfinished uploads an
hour old, maps left to settle, blob ids of files not there, blobs of
none, bytes of no blob, `tmp` a day old.

## Languages

The site speaks Russian, Ukrainian, English and Chinese
(`public/js/i18n.mjs`): a text is written in Russian where it's shown,
`t('Карты')`, and is its own key; `STRINGS` gives it in English, Chinese
and Ukrainian (`{name}` a value put in; a language more: `LANGS`,
`COLUMNS`, a text more in each of `STRINGS`, and embed.rs's `tr`). The
menu's switch (a list opened above it, `lang-switch.mjs`) changes it at once,
nothing reloaded: the menu, the account, the chat and the page drawn again. It's
kept (`localStorage`), else the browser's, else English. What's being
written isn't lost: a post's form keeps its draft in the tab
(`sessionStorage`) as it's typed, till it's sent or the form closed, and
a form drawn again (another language, a reload, the page come back to)
starts from it; a thread's reply forms with a draft open again. The API is told
it (`X-Lang`) for tags' names (`ru`, `en`, `uk`, `zh`: given on the
site, `/admin`). What
users write stays as written.

Beside it at the menu's foot: the page as wide as the room between the
menu and the chat (`.page-wide`, kept in `localStorage`; not there where
the page has all of it already).

## Games

`src/games.rs`: games hosted for wc3-launcher's lobby by the host bot
([wc3-host](https://github.com/WarRaft/wc3-host)), built into this
binary and run on a Tokio runtime of its own (two threads: a busy page
never holds a turn back). A game is a map of the site (a file: a post's
`latest`) hosted for the signed-in user who asks; it lives in memory
(none in Mongo: a restart ends the games). The map's checksums need the
game's `common.j` and `blizzard.j` (1.26a's, Blizzard's: never in this
repository): `GAME_SCRIPTS`, else the folder `game` beside `FILES_DIR`
(on the server `/var/www/html/warraft/game`, put there by hand; not in
`FILES_DIR`, whose repair takes away what's no file's).

The lobby is here and in the launchers, not in the game: its players
(a signed-in user and a window of theirs, the launcher's `?seat=`, made
at random as it starts: one user may play in several windows, or on two
machines; each with a name for the game: the site's, 15 bytes, none
twice, a second window's `Name2`; any window of the owner's starts it), its chat, and its countdown (5 s, the owner's start). A
player whose launcher hasn't asked for 15 s is out of it. When the
countdown ends the launchers start their games, which join with no menu
(wc3-run's `WC3RUN_JOIN`); the bot starts the game as soon as all are in
(or a minute went by, with those who are), with no countdown of its own. A lobby with nobody in it
for 10 minutes ends (the site's: the bot's own idle end is off, its
players come only after the countdown), and so does a game nobody came
to in two minutes after it.

Its slots are the site's too, as the game's own lobby has them
(wc3-host's `Lobby`): a player entering takes the first open slot; they
change their team, colour, race and handicap as the map's layout allows
(melee: all, a colour no other slot has; custom forces: the team by
moving to an open slot of that force, the race if the map lets it be
chosen; fixed player settings: the slot and the handicap only), or take
another open slot; the owner makes a slot without a player open, closed
or a computer (easy, normal, insane) and chooses for a computer. When
the countdown ends the bot is given the slots (`Game::arrange`), and
each player joining is put in the slot of their name.

- `GET /api/games`: the games, newest first (name, map, owner, state:
  lobby, countdown, loading, playing; the bot's players, slots; the
  lobby's `members`, `lobby`: open, countdown, go; `left`: seconds;
  `layout`: melee, forces, fixed; `teams`: the forces' names, none for
  melee; `lobby_slots`: each `{kind: player|open|closed|computer, name,
  owner, ai, team, color, race, race_chosen, handicap}`). Before the game
  starts, `taken`/`slots` count the site's lobby.
- `GET /api/games/<id>`: one, with the lobby's `chat` and its LAN
  announcement (`gameinfo`, the game's GAMEINFO in base64, its port 0:
  the launcher puts in its own). Asked by a player of its lobby, it keeps
  them in it and says their name in the game (`you`).
- `POST /api/games` (`{file, name}`, signed in): hosted, its owner in its
  lobby; one game a user at a time, 32 at most. `quick: true` (the
  launcher's Play on a map): the fullest quick lobby of that file with
  room in it is answered (200; joined next by `/join`), else a quick one
  is made; a quick lobby's countdown starts by itself once its slots are
  all taken (`"quick": true` in its JSON).
- `POST /api/games/<id>/join`, `/leave`, `/say` (`{text}`), `/start` (the
  owner's: the countdown).
- `POST /api/games/<id>/slot` (`{slot}`): the player into a free slot;
  `/set` (`{slot, team | color | race | handicap}`: race by name, human
  orc undead nightelf random): one's own slot's, or the owner's for a
  computer's; `/kind` (`{slot, kind: open|closed|computer, ai}`, the
  owner's). Each answers the slots, or 409 with why not.
- `GET /api/maps`: the one list where people look for what to play: the
  site's Games page (`/games`: the maps as tiles over the page's width,
  a search, filters, a "hosted only" switch, each tile's games live from
  the connection's `games`) and the launcher's list. The map posts, each
  its newest map file, what its w3i says (`map`: name, author,
  description, players, layout, forces) and its games now (`games`, a
  game's `post` being its map's). From the table `maps` (Maps, above): `q` (words in the title, the map's name, its author, who
  posted it), `players=<from>-<to>`, `layout=melee|custom`, `hosted=1`,
  `hide=ujapi,changelog;survival` (sets of tags, `;` between them: a map
  whose post has all of a set's tags left out; the launcher keeps its
  sets itself, the row has its post's `tags`);
  the hosted first, then the newest version first; `offset`, `limit` (60,
  at most 200). `{maps, total}`.
- `GET /api/play?game=<id>`: a player's connection, a WebSocket whose
  binary messages are the game's TCP bytes both ways (the launcher
  carries the game's). Signed in by a token (`Authorization: Bearer`),
  the lobby's players only; cookies aren't read (a page of another site
  can't act as the user). nginx passes it as `/api/ws` (its own
  `location`, the upgrade's headers).

## Chat

`src/chat.rs`: chat rooms, the right column of the launcher and of the
pages (`public/js/chat.mjs`: everyone's always, a map's while its post is
shown; its new lines counted on its tab, and on the chat's buttons while
the drawer's closed):
`global` (the site's), `map:<post id>` (a map's: whoever plays it or
wants to), `game:<id>` (a hosted game's players: its lobby's chat, which
goes on through the game). The first two are kept in Mongo (`chat`), the
last lives with its game. Live on the site's connection (`/api/ws`,
notify.rs): `{type: "join", room}` (the room's last 100 lines, then each
new one as it's said), `{type: "leave", room}`, `{type: "say", room,
text}`; the server's `{type: "chat", room, lines}` or `{type:
"chat_error", room, error}`. The connection from elsewhere than the
site's pages signs in by a token only (a page of another site would
come with the user's cookie), else it's no one's: the chat read, nothing
said. Without it: `GET /api/chat?room=&after=<id>`, `POST /api/chat?room=`
(`{text}`). A line: 500 characters at most, one a second a user; a game's
room: its lobby's players only (the connection's `?seat=`).

The games are on the same connection: `{type: "watch", games: bool,
game: id|null}` (what's watched replaced) and the server sends `{type:
"games", games}` (`/api/games`'s) and `{type: "game", id, game}`
(`/api/games/<id>`'s, `game` null when it's gone) each time they change:
at once after someone's act (`games::changed()` wakes the connections),
within 300 ms for what time changes (the countdown, a player gone). A
game watched by a player of its lobby keeps them in it as asking for it
does. The HTTP endpoints stay (the pages, `curl`).

## Files

`src/files.rs`: uploaded by users (maps, models ... from VS Code, the
WarRaft extension's "Publish to WarRaft", with a version; any file in a
post from the site: picked, pasted or dropped into the text). The bytes
on disk by their SHA-256 (`FILES_DIR/<first 2 hex>/<sha256>`, the
server's `/var/www/html/warraft/files`): the same bytes once, `blob`
listing the files that have them (`_id` the hash, `files`, `size`, `short`),
gone from the disk with the last. A file in `file`: its id short,
case-sensitive, YouTube's way (11 of `a-zA-Z0-9`, random), its name,
owner, hash, size, version. Served at `/files/<id>/<name>`: an image as
itself, the rest a download (never a page of the site). The page and the
extension check the room before sending (the sizes against `GET
/api/files`'s limits and what's used); the server checks again.

A map's versions are semantic (semver.org: `1.2.0`, `1.3.0-beta.1`) and
only go up: a post of the user's answering their own (a map's) with
files of a version gets 409 unless each is higher than every version of
that post's files and of its answers' by them.

Limits, Discord's way (`settings` `limits`, the right `limits` at `/admin`):
a user's files together (100 MB), the server's (20 GB), a file (100 MB:
what Cloudflare passes), an image (10 MB). A user's limit takes only
what they did themselves: the same file may be uploaded by many, and
only an upload of bytes the site hasn't got is counted (at its size);
of bytes it has, at nothing. Decided once, as it's uploaded (the file's
`charged`), never again: A uploads, B uploads the same (B counted at
nothing), A deletes theirs: B still at nothing. The server's limit is
the bytes on its disk (the blobs'). The hash is the server's own (a
client's never trusted): what an upload takes is known when it's in, so
the page and the extension check a file's own limit first, and the
user's room only for what can't be the site's already (a map's file).

Every file is one `file` record and its bytes one blob's (`blob`,
`FILES_DIR/<2>/<sha>`), kept by one code (files.rs `insert`, then
`finish`): an upload (`POST /api/files`: a post's picture, a map, a
model, a texture, a model's preview) and a file the site makes of
another (`keep_made`: a map's preview and minimap). What isn't content,
made by the site or a tool, is marked `technical` (what it is: `map
picture`, `model preview`) and is the site's, not its uploader's: owned
by the bot "File bot" (`files::FILE_BOT`, made at start, no token), its
page listing them; a post may name them (a map post its pictures).
`/admin` shows the files by it (content and each technical kind: how
many, their bytes; GET /api/limits `kinds`).

How it's kept, the uploader says (`X-As`): `file` (the default: its
bytes as they are, known by their SHA-256: a map, a model, a BLP) or
`pixels` (an image whose worth is what it shows: a post's picture, a
map's preview and minimap). As pixels (`src/pixels.rs`) it's decoded
(at most 8192 px a side, turned as its EXIF says), known by the SHA-256
of `pixels1`, its width, height and RGBA, and kept as the smaller of two
files showing exactly that: the one sent with nothing but the picture
(a JPEG without EXIF, XMP, IPTC, comments; a PNG without its text; a
WebP without EXIF, XMP; the colour profile kept) or lossless WebP. A
JPEG photo stays a JPEG (lossless WebP of its pixels is several times
bigger: the JPEG's noise kept exactly), a screenshot mostly becomes
WebP; never encoded with loss. The same picture in any format is one blob, so a map's preview, the same in each
version, takes its owner's room once. Every upload is a record of its
own all the same (`file`), with the name as it came (`original`; the
name shown may differ: `.webp` for pixels). An admin marks a file `exempt`:
not counted in its owner's limit (still in the server's). A user sees
their files and what they use at `/files`.

- `POST /api/files`: the body the file; `X-Name`, `X-Version` (a
  semantic version; percent-encoded), `X-As` (`file`, `pixels`), `Content-Length`. Taken by extension (Warcraft
  III's, images, sounds, archives, text); an image checked by its bytes.
- `GET /api/files`, `DELETE /api/files/<id>`, `PUT /api/files/<id>`
  (`{exempt}`), `GET`/`PUT /api/limits`.

Generated content (`src/derived.rs`) is never an upload and never at
an upload's address: what the server makes of a file's bytes (a link's
picture: a JPEG at most 1200 px wide, for Telegram, which shows no WebP)
is at `/d/<recipe><version>/<blob>.<ext>` (the blob's short id, given as
its bytes first come: 11 of `a-zA-Z0-9`, as a file's; on the disk the
hash), made when first asked, a
cache (`FILES_DIR/derived/`, made again the same). Its address is what
it's made of and how: other bytes or a changed recipe (its version up),
another address, so each is kept for ever (`immutable`) and never stale.
The hourly repair drops old recipes' folders and what's of bytes gone.
A texture has two: `texture` its tile (256 px a side at most), `skin` it
whole (1024), what the viewer draws (`drawn` in `/view`): an upload's
whose access isn't closed; the game's are drawn by their tiles.

VS Code signs in by a token: it opens `/link?state=…&scheme=vscode`, the
user agrees, the site makes a token (`session` of the kind `token`,
only its hash; kept till it's revoked: VS Code signs in once) and sends
it to `vscode://warraft.wc3/auth`. The extension sends it as
`Authorization: Bearer`; it does what the user does but make tokens. The
user's tokens are at `/files`, when each was last used (revoked there).

## Asset store

What's decided, what's built ("Steps") and what's still open. The store
is the site's; the model picker is wc3-rs's (object editor, World
Editor), the assets layer the launcher's and wc3-run's. 1.26a only.

### Elements (decided 2026-12-29, in place of `<bundle>`)

A post is a pack of files. What they're for is worked out of them; the
post's text says none of it, and nobody marks anything up. Every file of
the game is known by what's in it, so what replaces what is known too.
Where "Decided" or "Steps" below say otherwise, what's here is meant.

| | Known by | What it is |
|---|---|---|
| Texture | its first mip's pixels | a file |
| Model | all of it but the paths it names | a file; its upload knows what it's dressed in |
| Post | its id | text, author, any files |
| Element | (worked out) | a model with its portrait, icon and textures, or a set |
| What's said in `<model>` | the post's text | only what names don't tell |
| `war3skins.txt` | a file of the post, by this name | an interface: which picture is which (next) |
| `assets.bni` | the map's | the assets it uses, by hashes |

**Files**

- **A file's record is its own.** It belongs to no pack, post or model:
  a texture sent with one model and used by another is one texture, and
  its page lists every post of a model with it.
- **A model's key leaves out the paths it names** (its textures' and its
  emitters' models'), and only them: how many slots there are, their
  wrap flags and replaceable ids (team colour, glow, trees) stay in it.
  So a model is one whatever it's dressed in. What an upload is dressed
  in is that file's `slots`: each place (`0` the model's first texture,
  `e0` its first emitter's model), the name there, the asset's key (none:
  missing). Two dresses of one model are two uploaded files. Given out,
  the paths are written in (`given`): the textures' names there, the
  game's files by the game's paths, so it works in the game at once.
- **A name is an upload's label.** Ten people send one texture under ten
  names and none is the right one: a texture's card shows its post's
  title. Kept apart from it: the **path in the game** and the **format**.
  A name is used only as a post's files are taken apart, for what's
  missing (nobody would know what to look for else), and for a download
  by hand (two the same: a piece of the hash added).
- **The same pixels are joined by themselves, the same name never is:** a
  texture a model names and nobody sent is said to be missing, and what
  may be it offered with pictures (the user's own uploads).
- **A file lives while something is made of it** (`assets::used`: a
  post's element, a deleted post's that may be restored, a model's
  upload, a map): its last upload deleted, it's the site's (`kept`), gone
  by the sweep once nothing is. A complaint closes it, never takes it
  away.
- **The game's model in one's own textures** is one's own upload, marked
  the game's: never given out, takes no room.

**A post's elements** (packs.rs `apart`, the one place; elements.rs)

- Worked out on every write of the post, in the order its text lists the
  files, and kept in its fields `elements` and `element_keys`, to be found.
- **By names:** a model is an element; `X_Portrait.mdx` is `X.mdx`'s
  portrait; `BTN…` its icon (the only one of an only element, else the one
  named after it); a model another's emitter throws is that one's. A
  model asks for `skin.blp`: the file it was uploaded with, else the one
  called so.
- **Several models in a post are variants of one thing**, unrelated ones
  are posts of their own.
- **The text's `<model>`** (or `<texture>`) says the rest, if there's any:
  a section a thing, its name the thing's (else it's empty:
  `<model></model>`). Packs, the extension and assistants may have it in a
  `settings.bni` among the files: the site puts it in the text, the file
  isn't the post's then:

  ```
  [Runic Witch]
  model=RunicWitch.mdx
  portrait=Witch_Face.mdx
  icon=BTNWitch.blp
  witch.blp=blue.blp

  [Console]
  UI\Console\Human\HumanUITile01.blp=tile.blp
  ```

  Any other key is a texture, its value the one instead of it, in the
  model and its portrait (texture → texture, never slot → texture, so it
  fits both). No `model`: a set, its keys paths in the game. `portrait=`
  with nothing: none. What's named is a file of the post by its name, else
  a path in the game, else an asset's key. The same model in two sections
  is two things. A post's only element is called as its title. What's
  wrong in it is said with its line, and the post isn't written.
- **A replaceable texture** (a tree's, a cliff's: the model names a number,
  `DestructableData.slk` the file) is given in a section by that number:
  `31=ReplaceableTextures\LordaeronTree\LordaeronFallTree.blp`, kept as
  the place `r31`. None given: the usual one of its kind (view.rs
  `REPLACEABLE`), else the thing would be drawn without it. The game's
  posts have a look for each `texFile` the table gives a model, and a model
  the same but for its name and textures (the two villagers, the rocks of
  each tileset) is a look of the first one's post (examples/import_game).
- **A set**: what the object editor has as one thing of several variations
  (`numVar`: a wall's ten trees, six rocks) is one post, each variation an
  element that says its set: `set=Doodads\Terrain\LordaeronTree\LordaeronTree,10`,
  the path the variations begin with (the game puts the number, from 0)
  and how many they are. The card gives the object editor's fields for all
  of them as one object (model file, variations, the replaceable texture
  of the season shown), each copied by a button; another variation picked
  stays in the same season. The importer finds them in both tables, a
  tree's dead and lightweight ones with it; the same rocks in several tilesets are
  one post, a look each with its own path.
- **From where it's first seen**: `turn=180` in a section, whole degrees
  round the model from its front (`180`: its back, for one made facing
  backwards; `90`: its left side). The viewer begins there (the model
  alone: on a carrier it's as worn, a portrait by its own camera), its
  preview is drawn so. Said once, it's all the model's recolours' in the
  post. A preview goes by the post it leads to, and is made again when
  that post says otherwise (`preview_turn`: what it was drawn by).
- **Its animations one after another**: `play=all` in a section, or some of
  them by their numbers from 0, in that order (`play=1-9`, `play=2,0,5-7`).
  The viewer begins so, round and round, as a film (the next one asked for
  while one plays; its last frame held till it's here); `One after another` heads
  the list; an animation picked there, or `?seq=`, is played alone. A
  portrait, and a thing on a carrier, aren't played so.
- **`<elements>`**: other posts' models shown with the post's own, their
  addresses (or ids), one with a look picked in it (`…?look=2`) that model
  alone; up to 100. For a set made by several: a post is its author's
  (`<author>` gives the right to edit it, and is what's searched by), so
  what others made stays in posts of their own, and is only named here.
  Kept as `others` (`{post, n}`), read when shown: the source changed or
  closed, it's so here too; its own `<elements>` aren't followed. A post
  gone is no error for an edit of the one naming it. The page gives
  `others` (each with its `author`) and, at the source, `shown_in`.
- **`<carrier>`**: an attachment's (a weapon, a shield): the model it's
  shown on, a link to one of the site (or a path in the game), with the
  point it's at and the animation shown first:
  `<carrier>https://warraft.org/post/<id>?at=hand left&seq=3</carrier>`
  (`seq` from 0). No model named (`?at=hand left`): the site's villager
  (carrier.rs `VILLAGER`), his right hand if no point is either; so is a
  post tagged `attachment` with no `<carrier>`. Who looks gives another by
  its link and picks the point and the animation: they go into the page's
  address (`?on=&at=&seq=`), and that address is a `<carrier>` too. The
  view (`/api/assets/<key>/view?at=`) gives the point's place at each
  frame, the page moves the other model by it. Previews: it alone.
  It's drawn as the game does (Game.dll +0x523490, +0x50cd40; checked in
  it): the point's matrix is the thing's whole, uneven sizes and all, and
  nothing of it is drawn while the point is hidden (`KATV`: at a unit's
  death, mostly).
- **A wardrobe**: an armour pack's things each say where they're worn and
  what they are, in their section of `<model>`: `at=hand left` (the point;
  the game's `hand,left` too) and `slot=Shield`. A post of two kinds or more
  shows one unit wearing them all, each at its own point, and a row of
  each kind under it: one thing of a kind at a time, pressed again it's
  off. By the kind, not the point: a breastplate and pauldrons are both at
  the chest, a gauntlet and a shield both in a hand. What's worn is in the
  address (`?wear=5,11,19`, the elements' numbers, `none`), so a whole set
  is a link, and `<carrier>?wear=…</carrier>` is what's worn at first (none:
  the first of each kind). Elements go in the files' order: that of
  `files`, not of the sections. The view asks for all the points at once
  (`/view?at=head;chest;hand left` → `places`).
- **`<replaces>`** stays: "all the same, this texture instead of that
  one". A skin of several textures is a post whose `<model>` names
  the model and them.
- **`POST /api/elements {files, paths, fill, icons, settings}`**: files
  uploaded as assets taken apart before they're a post's. `paths`: where
  each lay, so of two `skin.blp` the one nearest the model's folder; what
  a model of the asker's is found to wear is written in its file's
  `slots`, so the post needs none of it. Gives `elements`, `missing` (by
  the name asked for, `maybe` the asker's own of that name), `unused`,
  `settings` (the text for `<model>`; null: nothing to say).
  The person's choices go back in: `fill` (a missing name → a texture),
  `icons` (a model → a texture: said in `settings`).
- **The form** (pack.mjs) shows it under the text; an icon picked there is
  written in the text's `<model>`.
- **The card** (model-card.mjs): the viewer first, model or portrait with
  the look kept; under it the recolours of the one shown (the looks one
  post has of one model), a small picture each; the looks whole,
  a model's recolours one tile with how many (the post's own, those of its
  `<elements>`, other posts' of the model, `looks`, the textures that
  `<replaces>` one of its); then the textures by places,
  those worn by more than 10 models folded with how many said. All in the
  address: `?look=<n>` an own element, `<post>.<n>` another post's,
  `?skin=` textures replaced, `?part=portrait`. Trying a look makes
  nothing.
- **A texture's page** (`/texture/<key>`, texture.mjs; `GET
  /api/textures/<key>`, src/texture.rs): one that came with a model has no
  post, so it's shown by its key as if it had: its picture, paths and
  file, the models wearing it, what can stand for it, textures alike,
  the posts it's in. Nothing is kept for it; one with a post of its own
  leads there. The card's textures link to it; not for search engines.
- **"Post this look"**: `/new?look=<model>…` asks `GET
  /api/assets/<model>/look?skin=…` for what a post of it says in its `<model>`.
- **The viewer** takes what the model wears: `view?file=<id>`,
  `view?post=<id>&n=<n>[&portrait=1]`, else as usual (`usual`: the first
  post's that dresses it, else its first upload).
- **The store:** `GET /api/posts?store=1`, the posts with elements.
- **The map has the hashes, never a link to a post:** a post edited
  changes nobody's map.
- **Old posts** (`<bundle>` in the text) are written anew at start
  (unbundle.rs), each compared with what it was; one that would come out
  other is left and said. To be deleted once warraft.org has been through
  it. A post's history keeps its old texts as they were.

**Maps' files** (map_files.rs, map_read.rs)

- **A worker reads each map's newest file once** and knows its models and
  textures by the same keys, so whatever several maps have, or a post
  too, is one file on the disk. No post is made of them.
- **What only maps have** is the site's (`kept`, in nobody's limit; the
  worker leaves people the last tenth of the server's space), its asset
  marked `from_map` till it's in a post (the post deleted: again). It's there while a map has
  it: the last map deleted (or its newer version without it), it goes by
  the sweep.
- **Its author isn't known, so it's shown and not given:** `/model/<key>`,
  `/texture/<key>`, the viewer; its bytes are answered 403. Who has the
  right `map_files` (any superadmin) has `/found`, all of them, those in
  the most maps first, and "make a post" of one: files of theirs with
  its portrait and all it wears there (`POST /api/found/<key>/take`), in
  nobody's limit.
- **Published, it's tied to its maps by itself:** nothing is written
  anywhere, a post's `in_maps` and a map's `GET /api/maps/<post>/files`
  ask by the keys. A model is one whatever it's dressed in, so another
  dress of it finds the same maps. One changed by a tool (an optimizer)
  is another model: only "alike" finds it.
- **The archive is read in a process of its own** (`warraft read-map`,
  its time, memory and environment limited): maps are broken on purpose
  by protectors, and one that hangs or crashes must not take the site
  along. One that can't be read is kept as `failed`, with why, till the
  reader's number (`V`) changes. Names a protected map doesn't list are
  recovered (storm-rs `names`).
- **Icons are apart from textures**, a map has hundreds. A greyed twin is
  always `ReplaceableTextures\CommandButtonsDisabled\DIS<name>`, whatever
  folder the icon is in, so what it's the twin of is an icon by the name
  alone; one without a twin is known by its folder or its name (`BTN`,
  `PAS`, `ATC`, `UPG`). The twin is shown on its icon's tile, not in a
  list of its own, and goes into the icon's post with it.
- **What a model wears** is found as the game finds it: at its path in
  the map, then in the game. Not there, it's the only file of that name
  in another folder, the map's or the game's (two different ones:
  neither). A map read again, its models that found what they lacked get
  their previews made again.
- **The game's own file in a map** (put there as it is, under any name) is
  kept the game's, as an upload of one is: with its picture and its page,
  drawn from the maker's own game, never given out and not in `/found`.
- **Previews** of such models are handed out after all the posts'
  (previews.rs), their bytes lent to the maker for the while.
- Measured on 16 maps (2026-12-31): 8,700 files, 321 MB; the biggest
  (103 MB) takes 14 s and 300 MB of memory to read.

**An interface: `war3skins.txt`** (next)

The game's interface pictures aren't at fixed paths: a frame asks for a
key (`ConsoleTexture01`), and `UI\war3skins.txt` says which file it is for
each race. How 1.26a looks a key up (checked in the game, wc3-run): the
map's `[CustomSkin]` (`war3mapSkin.txt`), the player's race's section,
`[Default]`. A `[CustomSkin]` line is every race's, and may name an
`assets.bni` reference; a race's own section in `war3mapSkin.txt` and a
map's own `UI\war3skins.txt` do nothing; a file of the map at the path the
game's table has for a race is that race's.

- **A post has its pictures and a `war3skins.txt`** of the game's form
  (`[Default]`, `[Human]`, `[Orc]`, `[NightElf]`, `[Undead]`), its files
  named by their names. That's all the set is: no list of paths.
- **On download one picks who it's for:**
  - *all races:* lines of `[CustomSkin]`;
  - *one race* (orcs): each picture in place of the file the game's table
    has for that race (`[texture]` with `ingame=` in `assets.bni`);
  - *as its author made it:* each race its own section, `[Default]` for
    all.
  A key the race has none of its own (of 360 `[Orc]` has 60) can only be
  changed for all: shown apart, never skipped in silence.
- **The page** shows the set by its keys, with what each replaces beside.

**The game's posts** are put together by the importer, not by hand: a
model with its portrait, its own textures and its icon. On 1.26a
(`import-game.sh <game> --plan`): 2315 models are 1175 elements, 142 of
them sets (a thing's variations), 2214 looks in all; 376 have an icon; of 1315 textures and icons 806
are one element's (in its post), the rest have posts of their own,
outside the store. Portraits by the name, the destructables' by their
table (`portraitmodel`; one several have: in the first's post), one by
hand; what names don't tell in the post's `<model>` (158 posts). An
element of more files than a post takes (300) would leave its textures
their posts: none has (the most the Arthas and Illidan cinematic, 135). The old posts'
addresses lead to the new ones. The importer's state file lost: made
again of the site's posts, only read (`import-game.sh <site>
<state.json> --found <the bot's user id>`); of posts put together it's
not whole, but a run with it changes nothing. A post somebody else edited
is left as it is, and said.

**Previews and reports**

- **A preview is a look's** (the looks are the textures'). The right is
  `previews`. A model's own is as it's usually worn; a post's recolour of
  it has one of its own (looks.rs); a game's model in the game's textures
  too: its maker dresses the model of their own game (`dress`).
- **The sanity test's report is a model's**, a table of its own by the
  model's key: the test's version (a newer test: to be made again),
  counts (errors, severe, warnings, unused), the list, who made it and
  when. A post shows its models' reports: "not checked yet" where
  there's none. Made at first with the preview (the extension's viewer has
  the test); then the test ported to Rust and made by the server on
  upload, into the same table.

**To do, in order**

1. The interface: `war3skins.txt` read and checked on a post's write, the
   page by keys, "To my map" with the choice of race (the site, then the
   extension and MCP by the same answer).
2. Things in tiles by what they are: `models=a,b,c` in `<model>`
   (looks of one thing), tags of a section.
3. `bundle:<hash>` in maps called `asset:<hash>` (the site, wc3-build,
   wc3-run, wc3-rs and the launcher at once; maps made before read too).
4. Reports and their notes on posts.
5. A texture's other mips checked on upload: its key sees the first only,
   so the first to send it could leave everyone a file with broken ones.

Open: whether the game's models show their reports (they can't be
mended: kept, not shown, proposed).

### Decided

- **Models and textures first.** 1.26a's own models in it too, author
  Blizzard: what a retexture is made for.
- **The law: the same hash is the same content.** Every hash SHA-256,
  made by the server only (a client's never trusted; a client may give
  a model's animated preview, nothing it's known by). The first file
  with a hash is the one served.
- **A texture is known by its pixels:** its first mipmap's (`pixels1`,
  as `src/pixels.rs`), so the same picture in another BLP (other
  compression, other mipmaps) is the same texture. blp-rs's pixels
  checked against the game's (1.26a decodes JPEG BLP by ijl15, not
  libjpeg: compared in wc3-run), or blp-rs made to read as the game's
  code does.
- **In the game a model names a file by its hash, from the root, with
  its extension:** `<hash>.blp`, `<hash>.mdx` (no folder, no prefix: the
  game has no such names); replaceable textures (team colour, glow,
  trees: no path) left as they are. In the store it names none: its hash
  is of its bytes without the paths ("Elements").
- **Everything a model names is uploaded, the game's textures too**
  (user, 2026-12-16): nobody knows what files a user's game has. The
  server works every hash out itself from what's sent (a texture's from
  its pixels) and keeps the same once; no hash is ever taken from a
  client. So a model and its files are one graph by hashes (`slots`).
- **The game's own files are known by their content**
  (`src/game_files.rs`: wc3-build's `game-files.tsv`, every texture and model of
  1.26a by its hash, with its path; made by examples/game_files),
  whoever uploads them by whatever name: kept as the site's, marked the
  game's, no one's room, never given out. As a model is downloaded,
  it names them by the game's paths (`assets::given`), so it works in
  anyone's game.
- **Lookup follows the extension strictly:** in the assets, `x.blp` is
  `x.blp`, never `x.dds` or `x.tga` (trying every extension in every
  layer is pointless).
- **The assets on disk: one folder, two levels** — `aa/bb/aabbcc….ext`.
- **A model's parts hashed apart, canonical, by the server:** each
  geoset, material, sequence, the bone tree, every texture, made one
  form first (vertices rounded, every order that means nothing sorted),
  so models alike share most parts and how many is how alike. A model
  that's 1.26a's but for one geoset (remade to fit a new texture) is
  found as like it at once. A coarser hash too (a geoset's vertex count
  and size, sequences' names and lengths) for edits.
- **A texture's perceptual hash** for textures alike: BLP sides are
  powers of two (DDS multiples of 4), so a level (or the picture made
  32×32) gives it straight (a DCT's, 64 bits), and its alpha apart.
  Alone it isn't enough (9 of 10 pairs so near of 1.26a's are nothing
  alike), so the pictures 16×16 are compared too (assets.rs
  `textures_alike`; an icon's without its frame).
- **A retexture says what it replaces: `<replaces>`** (user,
  2026-12-10): the textures' posts it can stand for (ids or addresses,
  as `<reply>`), the game's (Jaina.blp's post) or a custom model's
  alike; kept as those posts' files' keys (`replaces`, indexed; their
  ids `replaces_posts`), so it stands for that texture in every model
  using it. In a model's post it's said of the one texture it has
  (icons aside): a **variation** of that one (the game's two villagers:
  one model, two skins). What stands for one variation stands for each,
  and they for one another (assets.rs `Kin`), so a retexture names any
  one of them. A game's texture with a post of its own says it
  there the same. What's replaced is named by a post, a key or its path in
  the game; many are tied at once by MCP's `set_variations`.
  `<gamepath>` is for the game's own files only, never a
  retexture's. A texture's page shows both ways ("Может заменить",
  "Чем можно заменить"); a model's textures each their variants
  (`textures[].variants`), the model viewer's choice.
  A texture's "Где используется" has the models of what it stands for
  too (`used_by[].instead`, linked with the viewer's `?skin=` of it in
  that place).
- **The model viewer on the site** (user, 2026-12-10): the server makes
  what the viewer draws (the animation baked, as `wc3 model` makes it
  for the extension) and the page draws it with the extension's
  renderer; the textures are the pictures the site has (their first
  mip), each slot's variants picked on the page. The game's models
  shown so too: what's drawn leaves the server, never their files.
  Done: `GET /api/assets/<key>/view?seq=` (src/view.rs: `u32` the
  JSON's length, `{sequences, sequence, textures: [{path, key, picture,
  post, variants}]}`, then mdx-rs `view::encode_objects`' body, the
  textures named without pixels; the newest 32 kept in memory);
  public/js/viewer.mjs on a model's post (in its preview's place, the post's whole width, its animations listed on the right, over them the portrait: its `_Portrait`, else its own Portrait animation by its camera, whose field is the view's diagonal's as in the game; the camera from the front, framing what's seen of its opaque geosets (pieces kept aside
  of it, hidden, left out); drag turns it about its own axis (X and Y 0, always),
  the right button, Shift or two fingers move it over the view (it still turns
  about itself), wheel or pinch nears, double click frames it; the choice in
  `?skin=<key>~<variant's key>,…`; the player's colour, where the model
  has some: the game's twelve or any, `?team=<rrggbb>`, team.mjs). A cinematic (several
  cameras: of the game's models only the Arthas and Illidan fight) is seen
  through the scene's own one, the one with the most keys in the animation
  (`scene` in `/view`, a row a frame); a drag or the wheel looks freely from
  there, its button the whole of it, a double click the camera again. The renderer is public/js/viewer/:
  the extension's webview/editor files copied by `viewer-sync.sh`,
  never edited here. The pictures are taken with their colour as it is
  where the alpha is low (`createImageBitmap`, `premultiplyAlpha: 'none'`;
  a 2D canvas loses it, and an opaque layer shows it: Illidan's hooves were
  black with specks). A texture the site hasn't is not drawn (a team
  colour's drawn white: its colour), its slot says so.
- **An assistant uploads assets through the wc3 MCP** (user,
  2026-12-10: the tools given, no direct access): wc3-mcp's
  `warraft_upload` reads the file from disk (a model with its own
  files, as the extension's "Publish asset"), signs in by this site's
  OAuth as an assistant does, uploads; the post is made with `/mcp/me`'s
  `create_post`.
- **Picking a model anywhere one is named** (object editor, triggers,
  World Editor) opens one window: the game's files or the store.
- **`assets.bni` in a map** (below, as built) says which models it uses with which files
  replaced, so one model is read with different textures (the
  Blademaster with texture A for one unit, B for another) and the user
  does nothing by hand. The launcher, finding it, adds the assets folder
  as a layer of the game's files, reading those models made as it says.
- **A portrait is a model said to be another's portrait** (by
  its name, or `<model>`: "Elements").
- **`<gamepath>`: which of the game's paths a texture or model
  replaces**, in its post as a declaration is
  (`<gamepath>Units\Orc\HeroBladeMaster\HeroBladeMaster.blp</gamepath>`;
  more than one if it may stand for several). Kept as a key without
  case or extension, its kind before it: `a.blp` is `t:a` (`t:`
  textures: .blp .tga .dds; `m:` models: .mdx .mdl; later `s:` sounds),
  `\` and `/` one. So everything for a path is found by the path alone:
  the extension's views, looking at the game's files, ask for a path's
  variants. (The key is for finding; the assets layer still reads
  extensions strictly.)
- **A hidden mark: the game's own** (this file is 1.26a's, at its
  `<gamepath>`). Set and taken off only with a right (`game_files`).
  The game's files get no download button: a preview only.
- **Complaints:** a button on every post and file; the right
  `reports` sees them all and decides.
- **A complaint closes a file, never hides it** (decided 2026-12-21):
  the post and its files' names, sizes, previews and authors stay seen,
  each closed file marked "access closed" with why (who complained,
  when), its bytes given to no one (`/files/...` 403, the viewer, the
  extension, `asset_add` all told so) but kept. Opened again by the
  right `reports` when the author allows it (a note of who and when on
  the post): an author can give a pack that a store sells (Unity's
  Asset Store isn't its owner), so nothing is deleted.
- **Where it came from and its license, as tags first:**
  `unity-asset-store`, `license-unknown` ... (any source's: Hive, XGM,
  another game), found by the tag search; a post's fields with a badge
  later. Posted with them, a store's pack is easy to find, the owner's
  complaint closing all of it at once.
- **The game's files' bytes are the store's, never given out:** a
  preview only (taken off if a complaint asks), no download. The
  launcher, a compatible build and wc3-rs fill a game file's hash from
  the user's own 1.26a (an index of its files' hashes made locally).
- **A path's variants newest first** (ratings later).
- **`<gamepath>` is the user's word, trusted:** only the game's own mark
  needs a right. The store is tolerant (Reforged's textures, custom
  mods, anything), and says strictly what is 1.26a's and what fits
  1.26a: the server checks it (MDX 800, BLP/TGA, what 1.26a reads) and
  marks it.
- **Everything is in a post** (an asset, 1.26a's models too: made by a
  script, author Blizzard, the game's mark), but in extreme cases.
- **A compatible build has no size limit** (1.26a's 8 MB is only for
  its own online play; every platform lifted it long ago).
- **Safety:** a model parsed and sanity tested on upload (the viewer's
  checks), again by the launcher before the layer; texture sides powers
  of two, at most 2048 (to be weighed).
- **Deleting as posts are deleted now** (kept 30 days, restorable,
  then swept with every tail: "History"); a hash's bytes stay while a
  map names them.
- **A hash is for ever:** its bytes kept while an element or a published
  map's `assets.bni` names them.
- **No asset swapped:** every player's files downloaded by the lobby
  with the map before the game; they're outside the map, so its
  checksum doesn't change and pictures can't desync. But a swapped
  model (a bright one for an invisible unit) is a cheat: the launcher
  checks each file against its name (a model's bytes, a texture's
  first mipmap's pixels) before the layer, and wc3-run reads the
  layer's files only as checked.
- **Credits made for the author:** of a map's `assets.bni`, every
  asset's authors, most used first (how many models and paths the map
  takes from each), on the map's page and in the launcher.
- **Search:** names (a 1.26a model's from the units using it), tags,
  "like this" (parts shared; textures by their pictures),
  "replaces this" (the `t:`/`m:` key).
- **A compatible build copies the model for every skin:** a game model
  with files replaced goes in the map as a copy with its paths
  rewritten (the replacements at `<hash>.ext`), never a file put at the
  game's own path (that would change every model using it).
- **Compatible builds:** without the launcher (the plain 1.26a) a map
  needs its files in it: a build that puts there what `assets.bni`
  says (each model as made, its files at `<hash>.ext`). So the store
  takes only what such a build can make: what 1.26a reads (MDX 800, BLP,
  TGA), names that fit, no feature only wc3-run has.

### Steps

1. Done: a texture's key and perceptual hashes (blp-rs `key`); a
   model's parts, the files it names, renaming them (mdx-rs `parts`).
2. Done: `<gamepath>` in posts, kept as keys (`gamepaths`: `t:`/`m:`, the
   path without case or extension; assets.rs `path_key`); a path's
   variants newest first: `GET /api/posts?gamepath=<path or key>`.
3. Done (the API): `POST /api/files` with `X-As: asset` (.blp .tga .dds
   .mdx .mdl): a texture kept by its key (the first upload's bytes), a
   model (an MDL as its MDX) without its paths, the files
   `X-Asset-Files` gives (`{"path": "file id"}`, files uploaded as
   assets) in its file's `slots`; its record in
   `asset` (parts, `places`, a texture's perceptual hashes and its light
   16×16, `small`), gone
   with its blob. `GET /api/posts/<id>/alike`: models by shared parts,
   textures by their pictures (`textures_alike`; a model's parts weigh by their kind,
   `weight`: geosets the most, its animations by what moves, never by
   their names; at least 7% of the weight shared), 24 posts at most, as
   tiles; a post's page lists the posts with assets alike ("Alike"):
   one request for all its assets (one of each, 51 in a post, went over
   nginx's limit, 10 a second and 40 at once, and the viewer got a 429;
   what a page reads is asked again on one, dom.mjs `patient`).
   The extension publishes them (wc3-rs `wc3.publishAsset`: models with
   their portraits and every file they name).
4. Done: a file marked the game's (`game`: `X-Game: 1` on upload or
   `PUT /api/files/<id> {game}`, the right `game_files`): shown, never
   given (`/files/...` 403). Complaints of any post (reports.rs: `POST
   /api/posts/<id>/report {why}`, one open a user's a post), and letters
   from who isn't signed in (`/contact`, in the menu; the post's flag
   leads there: `POST /api/contact {text, contact?, post?}`, at most 5 an
   hour from an address, 100 from all, no address kept; a complaint only, never a post); the
   right
   `reports` (a superadmin's without a token) sees and closes them
   (`/complaints`, in the menu with how many are open, live) or reads them by
   MCP (`complaints`), gone with the post.
   Access closed (closed.rs, the right `reports`: `POST
   /api/posts/<id>/close {why}`, `/open {why}`; a complaint's button
   "Close access to the files", the post's key button, MCP `file_access`):
   the post's files' blobs in `closed` (by SHA-256, so the same bytes in
   any post), refused with 403 by `/files/...`, `/api/assets/<key>`, the
   viewer (`/api/assets/<key>/view`) and a hosted game; the file JSON's
   `closed`, the post's `access` (closed or opened, who, when, why) shown
   above it; previews and texture tiles stay; Cloudflare's copies purged.
5. 1.26a's unit and doodad models and the textures they name put in
   (`import-game.sh`, examples/import_game: a bot with `game_files`
   and `files`; each the game's, exempt, a post an element ("Elements"),
   author Blizzard, `<gamepath>`; resumable by its state file). Done on
   the site: 2523 posts.
   Their texts from the game's tables (examples/import_game/game_data.rs):
   a unit's name and tooltip (UnitStrings; a campaign hero "Thrall (Far
   Seer)"; a model shared, the melee's name, the rest "Also:"), its
   tags its race, unit/hero/building, portrait, campaign (only if only
   the campaign has it); a doodad's or a destructable's name, its
   category's tag (WorldEditData; named on the site);
   variations, dead trees, portraits named after theirs, cliffs by
   their corners. A texture: its models' tags. `--update` writes the
   posts done again as they'd be now (only those that differ).
   Models and Textures are tiles (`kindTiles`: a square picture, a
   texture's its first mip, derived.rs `texture`). Every list narrowed
   by tags does it the one way (posts.mjs `tagFilter`: Models,
   Textures, Maps, /t/, a user's posts, an author's works): tags in
   (`?tags=a,b`, `/api/posts?tags=`) and left out (`?not=c`,
   `/api/posts?not=`), the next offered with how many they'd leave
   (`/api/tags?with=&not=` and the list's `kind`, `author`, `credit`). A model's
   post shows its textures (`textures`: its file's `slots`); a
   texture's the models using it (`used_by`: the uploads' `slots`, the
   posts' `element_keys`). "Open in VS Code" (`vscode://WarRaft.wc3/open?site=&post=`):
   the extension opens the game's from a picked project's game, an
   uploaded one downloaded with its textures.
   Models' previews (previews.rs): made by those with the right
   `previews` on their own machines (the extension's "WarRaft: Make model
   previews", the command palette's: the model viewer draws each from
   their game, a 256 px square still and `Stand` round as an animated
   WebP, libwebp's: a frame only what changed; none for a model that
   doesn't move); the site hands models out a few at a time (`GET
   /api/previews/claim?n=`: `{models, left}`), each marked taken
   (`claimed`, free again after 10 minutes), and keeps what's sent (`PUT
   /api/previews/<key> {still, animation}` or `{failed}`; the files
   `technical`, no one's room) on the asset: every post of the
   model shows them (a card's thumbnail goes round while hovered), each
   of its looks its own (`elements[].preview`; its icon first). A look
   dressed otherwise than its model usually is (`<model>`: a recolour)
   is a record of `asset` too, `kind: look` (looks.rs): its key made of the
   model and all it wears, `model`, `slots`, `posts`; made as a post is
   written, gone with the last of them, and in the queue, handed out and
   kept as a model is (`look` what it's called). Users'
   too: `model` (`/api/assets/<key>/given`, its textures' paths written
   in) and `textures` handed out instead of `gamepath`; a post's own
   (`?post=`: its writers claim them without the right and keep what they
   claimed; wc3-mcp `warraft_previews` after a model is published);
   closed ones never. **Made again** is a mark on the model, not a
   command: `preview_stale`, handed out like those without, the old one
   shown till its new one comes, then its files gone. Who marks: a
   person with the right (`POST /api/previews/redo {keys}`: the button
   under a model, tiles picked together; these go first; `off` unmarks;
   `?portraits=1`, `?before=<ms>` many at once), the site (a map's model
   found its textures), and the drawer itself: a maker begins by `POST
   /api/previews/start {model, portrait, blank}`, the versions it draws by
   (wc3-rs `extension/previews.js` `DRAWER`), and what lower ones made
   (`preview_v`) or couldn't (`failed_v`) is marked; by `blank` only the
   empty ones (their stills under 600 bytes: nothing to see), by `dress`
   only the game's models usually worn otherwise than their files say (a
   tree in its tileset's texture). Such a model is handed out with its
   `dress` (`[{slot, path}]`: the game's textures put in it first), the
   game's models' looks only to a maker asking with `?dress=1`. So one that can't be
   drawn isn't tried every time, only by a better drawer or when asked.
   `/previews` (`GET /api/previews/queue`) shows what waits and what
   wasn't made, with why.

A post is a model's or a texture's by `<model></model>`,
`<texture></texture>` (as a map's by `<map></map>`: `kind`, its tag
with it, a file of that kind needed): Models, Textures (and Maps) list
by `kind` (`/api/posts?kind=`), so an article tagged #model isn't among
them.
6. The extension: the viewer's variants of each texture, the model
   picker (the game's or the store's).
7. `assets.bni`, the launcher's layer (checked), the compatible build.

### `assets.bni`

A map's models and textures of the store, a file of the map's. Its form,
how it's read and made into files: wc3-build `assets.rs` (one reader for
the editor, the build and wc3-run). Here: what the site gives.

```
[model]                          // the game's: not downloaded, read
name=Jaina in blue               // with these textures
ingame=Units\Human\Jaina\Jaina.mdx
textures=e41b…,,                 // by its places; empty: as it has it

[model]                          // the store's: downloaded
name=Knight Paul
hash=3f9a…
textures=e41b…,,77aa…
portrait=51c0…
portrait_textures=e41b…

[texture]
name=Knight Paul
hash=5d20…
```

- **The map's data names an asset `bundle:<hash>`** (decided 2026-12-17,
  over paths asked of the user and over random ids): the hash of all its
  section says but `name`. So nobody types a place, the same thing is
  there once, two people's files never clash at a path, the file is the
  same on every computer, and `name` is a label, free to change. A
  model's is written with `.mdx` (the game's effects open none without).
- **The files are kept once for every project** (`<settings>/wc3/assets`,
  as npm's cache, by a file's hash).
- **`ingame`**: the player's own file, made anew in memory with other
  textures; only those are downloaded. Its own portrait follows it. A key
  of the game's file anywhere means the game's file.
- **Every texture of a store's model is said**: how it's usually dressed
  may change on the site, the map doesn't.
- **wc3-run makes the files** as it opens the map (wc3-run
  `src/game/assets.rs`), so a map has `assets.bni` alone; a build with
  `compatible=1` has them in it, for any 1.26a.
- **Picked from a list**, never typed: a model's and an icon's field in
  the object editor; `asset_add` gives the reference to assistants.
- **`GET /api/posts/<id>/assets?look=&skin=`** (for_map.rs): what a post
  shows, by the same `look` and `skin` as its address has, as such
  sections (`{text, name}`): the model with its portrait, its icon as a
  texture, an emitter's model as a section of its own, a set in place of
  the game's textures (`[texture]` with `ingame=`), a texture alone. Its
  `at` is the point an attachment says it's worn at (`at=` in `<model>`):
  such a thing is called by its own name, without the post's title, and
  the extension's "Copy for Code" gives the line that puts it on a unit.
  Its `model` is the same for "Open in VS Code" (`vscode://WarRaft.wc3/open`,
  with the same `look` and `skin`): every texture worn, by its place, the
  extension writes them in the model it opens.
- **`GET /api/assets/<key>`** (assets.rs `serve`): the asset as it's
  kept, a model without paths; the game's 403. Kept by browsers for ever.
- **"To my map"** on a model's and a texture's post:
  `vscode://WarRaft.wc3/add?site=&post=&look=&skin=`, the look picked on
  the page. A wardrobe has both buttons at each row instead: the one
  thing worn of it.

- **Downloaded where they're played**: the launcher's lobby after the
  map (the player ready once they're here), the launcher's game for a map
  from the menus or Test Map (wc3-launcher README "A map's assets");
  `wc3 assets` for a project.

An asset changed (its section in `assets.bni`): the map's data moved to
its new reference (wc3-rs `server/src/assets.rs` `moved`). A texture of
64×64 has its disabled button where the game asks for it
(`CommandButtonsDisabled\DISbundle:<hash>`), made as the game's are
(wc3-build `assets` `disabled_button`).

- **A map keeps what its `assets.bni` names:** read as the map's
  uploaded (files.rs `map_assets`: wc3-build `Catalog::keys`, the store's
  files, on its record as `asset_keys`; maps uploaded before: read by
  `repair`). The asset's own file deleted, its bytes stay, the site's
  (`kept`, `FILE_BOT`) while a map naming it has its bytes (assets.rs
  `used`: a map deleted, or a version replaced and `gone`, no more); the
  last of them gone, so are they (`repair`). Its own file, a post's
  element and a model's slots count the same.

### Open

1. **Reviews** for a path's variants instead of likes (a like is an
   impulse; nobody writes even a sentence on one): later, newest first
   till then.
2. **Sounds, interface models and the rest:** later; now units' and
   doodads' models and their textures.

## Links

`src/embed.rs`: what a link to a page shows in Discord, Telegram and
elsewhere (they don't run the page's JavaScript): the server writes the
page's `<title>`, Open Graph and Twitter's tags into index.html's head
(between `<!-- meta -->` and `<!-- /meta -->`). A post: its title, who
made it, its tags, a map's version and size, its text's start, its
picture (the preview, else the minimap, else the first image, as `/d/link1/`;
none: the site's icon, small). Sections, tags, users (their avatar) too.
Discord's line beside it the sail's gold (`theme-color` for Discordbot
only: for everyone else it's a phone browser's bar).

## Search engines

`src/seo.rs`. No tracker on the site: ownership in Google's Search
Console is proved by a DNS TXT record. `/robots.txt` allows everything
and names `/sitemap.xml` (Cloudflare's managed robots.txt puts its lines
before ours). The site has one address: pages asked at `www.` go for good
(301) to the same without it (the API, the assistants', files stay), and
each page names its own (`canonical`: no query, no `/` at the end; a post's
history names the post); a user's own pages (`/settings`, `/new` ...) are
`noindex`. The sitemap: the sections, every post with a title (its
`lastmod` its last edit, else when it was made; the newest 45,000) and
every tag's page. A post's page has its text as HTML in `<main
id="page">` (its title, who made it, its tags as links, a native's
declaration, its text as the page draws it), read without JavaScript;
the SPA replaces it as it starts. That HTML is [md-rs](../md-rs)'s: the
site's Markdown, the rules' source (public/js/md.mjs follows it; md-rs's
check-js.sh compares the two on a set of texts).

## Assistants (OAuth)

`src/oauth.rs`: a user lets an assistant (Claude, Cursor …) act as them,
the MCP spec's way. The assistant is given `https://warraft.org/mcp/me`;
without a token that answers 401 naming its metadata
(`/.well-known/oauth-protected-resource/mcp/me`, then
`/.well-known/oauth-authorization-server`); it registers itself
(`POST /api/oauth/register`, public: no secret), sends the user to
`/oauth/authorize` (the page shows the name it gave itself and where it
goes back; allowing is the site's sign-in only, never a token), gets a
code (10 minutes, once, PKCE S256 only) and changes it at
`POST /api/oauth/token` for a token: a session of the kind `token` as
VS Code's, with `client`, among the user's connections at `/files` (kept
till it's revoked there). It does what the user does, and of their
rights only those they ticked on `/oauth/authorize` (none at first;
changed later at `/files`, `PUT /api/tokens/<id>` `{rights}`, the
site's sign-in only): those over posts' content, `tags`, `post_tags`, `authors`,
`edits`, `translations`, `delete_posts`, `reports` (`roles::GRANTABLE`); never
`files`, `limits`, `rights` nor a superadmin's (a bot's own rights
aside): a post's text can't talk it into them. What it posts is the
user's, said nowhere.

`/mcp/me`'s tools: `/mcp`'s (reading; `get_post` with the post's
`source` and `rev`) and `whoami`, `create_post`, `edit_post`,
`replace_in_post` (old → new, the rest not sent), `delete_post`, `upload_image` (base64, kept as pixels), `edit_author` (an author's record: names, Hive, XGM, e-mail; what's not given kept; the right `authors`), `my_files`,
`delete_file`, `deleted_posts`, `restore_post`; `get_post` gives a post's
`images` too. Proposals: `proposals` (a post's, an edit's changes
numbered with their - and + lines and whether taken; without a post the
user's, as `/proposals` lists them), `propose` (tags
and an author added or taken away, by an answer), `propose_edit` (a new
text, whole or old → new), `decide_proposal` (a vote, or deciding it
for who may), `take_edit` (an edit's changes merged onto the post as it
is now and saved with `took`; a conflict saves nothing). Tags (the right
`tags`): `tag_posts` (`POST /api/posts/tags`: tags put on, taken off up
to 200 posts at once, by ids or declarations' names; each post's writers'
or the right `post_tags`; no answers made), `edit_tag` (names by language, spellings, or merged into
another, as at `/admin`). `set_variations` (groups of textures that are
one model's skins: `<replaces>` of the group's first written in the
others' posts; `dry_run`). `whoami` gives
the rights the token has and how many proposals are open in each list; any
other tool's answer says how many wait for the user, if some do
(`proposals_waiting`).

## Bots

`src/bots.rs` (not Discord's bot, below): users without Discord, signing
in by a token only (an assistant, a script). Made at `/admin` ("Боты") by
a superadmin, or `./new-bot.sh` here. Its id `b…` (never a
Discord id), its page's name the name's letters and `-bot` (no Discord
name has a `-`), `bot: true`: "bot" beside its name wherever it's shown.
Otherwise a user as any: posts, uploads (its own limit), rights given as
to anyone (none at first). Its token shown once; a new one revokes the
old; revoked, it can't sign in (its posts stay).

- `GET /api/bots`, `POST /api/bots` (`{name}`: its token given),
  `POST`/`DELETE /api/bots/<id>/token` (a new one; revoked),
  `PUT /api/bots/<id>/picture` (`{file}`: a picture uploaded to the site,
  its avatar: a bot has no Discord one; `/admin` "Аватар") and `DELETE`
  (Discord's default again); the bot itself: `PUT`/`DELETE
  /api/me/picture` (a picture it uploaded; MCP `set_avatar`).

## The Discord bot

The same binary runs @Raft, the community's bot (by
[discord-rs](https://github.com/WarRaft/discord-rs), `src/bot.rs`): its
old commands (BLP, PNG, icons ...) answered with where they went, the
WarRaft extension for VS Code. Only with `DISCORD_BOT_TOKEN` set (the
server's service): run here without it, or the bot would answer twice.
Its session is kept in Mongo (`discord_state`), so a restart resumes it.

It also asks Discord for the users' avatars, at start and every 6 hours
(`avatars`): an avatar's address names the picture, and once its user has
another, the old one is 404. Between those times (and with no token) the
page shows Discord's default for one that doesn't load. `avatars.mjs`:
that, and the animated ones (hash `a_…`, an animated WebP of Discord's):
moving on their user's page, elsewhere under the pointer, never with
`prefers-reduced-motion`.

## Reference: the server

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
