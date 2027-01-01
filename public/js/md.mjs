/**
 * Markdown as Discord writes it, ours: a text parsed into a tree whose
 * every part knows where it is in the text, so one parse serves both the
 * post shown (the marks gone) and the editor (the text as typed, its
 * marks dimmed, what they mark styled). No DOM here: the site's pages
 * and the VS Code extension may both use it. The rules' source is md-rs
 * (the server's parser, ../md-rs): a rule changed there is changed here,
 * and its check-js.sh says whether both give the same trees.
 *
 * Blocks (at a line's start): `# `, `## `, `### ` headings, `-# `
 * small text, `> ` a quoted line, `>>> ` the rest quoted, `- `, `* `,
 * `1. ` list items, a callout (`> [!NOTE]` on a quote's first line, its
 * own title after it: see CALLOUTS), ``` code ``` blocks (```lang), HTML's `<table>`
 * (`<tr>`, `<th>`, `<td>`; see `tableAt`). Inline: `**bold**`,
 * `*italic*` and `_italic_`, `__underline__`, `~~strike~~`,
 * `||spoiler||`, `` `code` ``, `[text](https://…)` (or `(#heading)`: one
 * of the post's, see `slug`), `[[Title]]` a post by its title (a wiki
 * link: `[[Title#Heading]]`, `[[#Heading]]` the post's own, `|text` after
 * them its text), `<math>x^2</math>` a formula (LaTeX's math, tex.mjs;
 * `<math>` and `</math>` each a line of its own: a block),
 * `<include>https://warraft.org/post/<id>#heading</include>` on a line of
 * its own (another post's heading's section shown here, the address as
 * the address bar has it; website-rs src/include.rs), bare `https://…`
 * (`<https://…>` too), `\` escaping a mark, `#tag` (a link to the tag's
 * posts; a post's tags are its `<tags>`), `@name` and `<@id>` (Discord's) a user.
 *
 * A node: `{type, from, to, parts}`, `parts` in the text's order, each a
 * node, `{mark: [from, to]}` (a mark: `**`, `# `, `](url)` …) or
 * `{text: [from, to]}`; covering the node's text exactly. Some have more:
 * a heading's `level`, a callout's `kind`, a table cell's `head`, `span` and `rows`, a link's and a url's `href`, a wiki link's `title`, `heading` (as written), an include's `id` (its post's) and `anchor`, `anchor` (its slug) and `label` (its text given), a code block's
 * `lang`, a list's `ordered`, an item's `depth`, a hashtag's `tag`, a
 * mention's `name` or `id`, a
 * post's element's (`meta`, see META) `name`.
 */

const PUNCT = '\\*_~`|[]()<>#-.>!@'

/** A part of plain text (merged with the one before it if that's text too). */
function pushText(parts, from, to) {
    if (from >= to) return
    const last = parts[parts.length - 1]
    if (last?.text && last.text[1] === from) last.text[1] = to
    else parts.push({text: [from, to]})
}

const isSpace = c => c === ' ' || c === '\t' || c === '\n' || c === '\r'
const isWord = c => !!c && /[\p{L}\p{N}]/u.test(c)
// The web's, a heading's (`#…`), the site's own pages (`/post/<id>#…`).
const safeUrl = u => /^https?:\/\/[^\s]+$/i.test(u) || /^#[^\s#]+$/.test(u) || /^\/[^\s/]\S*$/.test(u)

/**
 * A heading's anchor (its id, a link's `#…`): its words, lower case,
 * joined by `-`. The same for a wiki link's `#Heading`, so either spelling
 * of the heading's words finds it.
 */
export function slug(s) {
    return s.toLowerCase().match(/[\p{L}\p{N}_]+/gu)?.join('-') ?? ''
}

/** Where `d` closes a span opened before `from` (lazily, before `to`); -1 if it doesn't. */
function closing(src, d, from, to) {
    for (let j = from + 1; j + d.length <= to; j++) {
        if (src[j] === '\\') {
            j++
            continue
        }
        // Code inside isn't searched (its marks are its own).
        if (src[j] === '`') {
            const n = run(src, j, '`')
            const end = src.indexOf('`'.repeat(n), j + n)
            if (end >= 0 && end + n <= to) {
                j = end + n - 1
                continue
            }
        }
        if (!src.startsWith(d, j)) continue
        switch (d) {
            case '**':
                if (j + 3 <= to && src[j + 2] === '*' && src[j + 3] !== '*') {
                    // `***`: the bold's end is the last two.
                    return j + 1
                }
                return j
            case '*':
                // (What's past `to` isn't this span's: an outer one's mark.)
                if (isSpace(src[j - 1]) || src[j - 1] === '*' || (j + 1 < to && src[j + 1] === '*')) continue
                return j
            case '_':
                if (isWord(src[j + 1])) continue
                return j
            case '__':
                if (src[j + 2] === '_') continue
                return j
            default:
                return j
        }
    }
    return -1
}

/** How many `c` there are at `i`. */
function run(src, i, c) {
    let n = 0
    while (src[i + n] === c) n++
    return n
}

/** Inline parts of `src` from `from` to `to`. */
export function inline(src, from = 0, to = src.length) {
    const parts = []
    let i = from
    while (i < to) {
        const c = src[i]
        // An escaped mark: shown as itself.
        if (c === '\\' && i + 1 < to && PUNCT.includes(src[i + 1])) {
            parts.push({type: 'escape', from: i, to: i + 2, parts: [{mark: [i, i + 1]}, {text: [i + 1, i + 2]}]})
            i += 2
            continue
        }
        // <math>formula</math> (LaTeX's math) in a line.
        if (c === '<' && src.startsWith('<math>', i)) {
            const end = src.indexOf('</math>', i + 6)
            if (end > i + 6 && end + 7 <= to) {
                parts.push({type: 'math', from: i, to: end + 7, parts: [{mark: [i, i + 6]}, {text: [i + 6, end]}, {mark: [end, end + 7]}]})
                i = end + 7
                continue
            }
        }
        if (c === '`') {
            const n = run(src, i, '`')
            const end = src.indexOf('`'.repeat(n), i + n)
            if (end > i + n && end + n <= to && src[end + n] !== '`') {
                parts.push({type: 'code', from: i, to: end + n, parts: [{mark: [i, i + n]}, {text: [i + n, end]}, {mark: [end, end + n]}]})
                i = end + n
                continue
            }
        }
        // [[Title]], [[Title#Heading]], [[#Heading]], each with |text.
        if (c === '[' && src[i + 1] === '[') {
            const end = src.indexOf(']]', i + 2)
            const body = end > i + 2 && end + 2 <= to ? src.slice(i + 2, end) : ''
            if (body && !/[\n\[\]]/.test(body)) {
                const bar = body.indexOf('|')
                const target = bar >= 0 ? body.slice(0, bar) : body
                const hash = target.indexOf('#')
                const title = (hash >= 0 ? target.slice(0, hash) : target).trim()
                const heading = hash >= 0 ? target.slice(hash + 1).trim() : ''
                const anchor = slug(heading)
                if (title || anchor) {
                    const label = bar >= 0 && bar + 1 < body.length
                    const parts2 = label
                        ? [{mark: [i, i + 3 + bar]}, ...inline(src, i + 3 + bar, end), {mark: [end, end + 2]}]
                        : [{mark: [i, i + 2]}, {text: [i + 2, end]}, {mark: [end, end + 2]}]
                    parts.push({type: 'wiki', from: i, to: end + 2, title, heading, anchor, label, parts: parts2})
                    i = end + 2
                    continue
                }
            }
        }
        if (c === '[') {
            const close = src.indexOf('](', i + 1)
            const end = close >= 0 ? src.indexOf(')', close + 2) : -1
            if (close > i && end > close && end < to && !src.slice(i + 1, close).includes('[')) {
                const href = src.slice(close + 2, end)
                if (safeUrl(href)) {
                    parts.push({type: 'link', from: i, to: end + 1, href, parts: [{mark: [i, i + 1]}, ...inline(src, i + 1, close), {mark: [close, end + 1]}]})
                    i = end + 1
                    continue
                }
            }
        }
        if (c === 'h' || c === '<') {
            const m = /^<?(https?:\/\/[^\s<>]*[^\s<>.,:;"')\]!?])(>?)/i.exec(src.slice(i, to))
            if (m && (c !== '<' || m[2] === '>') && (c === '<' || !isWord(src[i - 1]))) {
                const angle = c === '<'
                const len = m[0].length - (!angle && m[2] ? 1 : 0)
                const parts2 = angle
                    ? [{mark: [i, i + 1]}, {text: [i + 1, i + len - 1]}, {mark: [i + len - 1, i + len]}]
                    : [{text: [i, i + len]}]
                parts.push({type: 'url', from: i, to: i + len, href: m[1], parts: parts2})
                i += len
                continue
            }
        }
        // #tag (a post's tags written in its text) and @name, <@id> (a user).
        if (c === '#' && !isWord(src[i - 1])) {
            const m = /^#([\p{L}\p{N}][\p{L}\p{N}_-]{0,31})/u.exec(src.slice(i, to))
            if (m) {
                const end = i + m[0].length
                parts.push({type: 'hashtag', from: i, to: end, tag: m[1], parts: [{mark: [i, i + 1]}, {text: [i + 1, end]}]})
                i = end
                continue
            }
        }
        if (c === '@' && !isWord(src[i - 1])) {
            const m = /^@([\p{L}\p{N}_.]{2,32})/u.exec(src.slice(i, to))
            if (m) {
                const end = i + m[0].length
                parts.push({type: 'mention', from: i, to: end, name: m[1], parts: [{mark: [i, i + 1]}, {text: [i + 1, end]}]})
                i = end
                continue
            }
        }
        if (c === '<' && src[i + 1] === '@') {
            const m = /^<@(\d{5,20})>/.exec(src.slice(i, to))
            if (m) {
                const end = i + m[0].length
                parts.push({type: 'mention', from: i, to: end, id: m[1], parts: [{mark: [i, i + 2]}, {text: [i + 2, end - 1]}, {mark: [end - 1, end]}]})
                i = end
                continue
            }
        }
        let done = false
        for (const [d, type] of [['**', 'bold'], ['__', 'underline'], ['~~', 'strike'], ['||', 'spoiler'], ['*', 'italic'], ['_', 'italic']]) {
            if (!src.startsWith(d, i)) continue
            const open = i + d.length
            if (d === '*' && isSpace(src[open])) continue
            if (d === '_' && isWord(src[i - 1])) continue
            const j = closing(src, d, open, to)
            if (j <= open) continue
            parts.push({type, from: i, to: j + d.length, parts: [{mark: [i, open]}, ...inline(src, open, j), {mark: [j, j + d.length]}]})
            i = j + d.length
            done = true
            break
        }
        if (done) continue
        pushText(parts, i, i + 1)
        i++
    }
    return parts
}

/** The lines of `src` from `from` to `to`: each `[start, end]` (end before its `\n`). */
function lines(src, from, to) {
    const out = []
    let at = from
    while (at <= to) {
        let end = src.indexOf('\n', at)
        if (end < 0 || end > to) end = to
        out.push([at, end])
        if (end >= to) break
        at = end + 1
    }
    return out
}

/** A line's block, if it starts one (its mark's length, its type …). */
function lineBlock(src, a, b) {
    const line = src.slice(a, b)
    let m
    if ((m = /^(#{1,3}) +(?=\S)/.exec(line))) return {type: 'heading', level: m[1].length, mark: m[0].length}
    if ((m = /^-# +(?=\S)/.exec(line))) return {type: 'subtext', mark: m[0].length}
    if ((m = /^( *)([-*]|\d{1,9}\.) +(?=\S)/.exec(line))) return {type: 'item', depth: Math.floor(m[1].length / 2), ordered: m[2].endsWith('.'), mark: m[0].length}
    return null
}

/**
 * A table, HTML's: `<table>` and `</table>` each a line of its own, in it
 * `<tr>` rows of `<th>` and `<td>` cells (`colspan="2"` spanning two
 * columns, `rowspan="2"` two rows),
 * as HTML writes them, a cell's content inline text (markdown, never
 * HTML). A cell's closing tag may be left out (the next tag ends it).
 */
function tableAt(src, a, to) {
    if (!src.startsWith('<table>', a)) return null
    const first = src.indexOf('\n', a)
    if (first < 0 || first >= to || src.slice(a + 7, first).trim()) return null
    const close = src.indexOf('\n</table>', first - 1)
    if (close < 0 || close + 9 > to) return null
    const end = close + 9
    const parts = [{mark: [a, first + 1]}]
    const tag = /<(\/?)(tr|th|td)((?:\s+(?:colspan|rowspan)="?\d{1,2}"?)*)\s*>/g
    const attr = (s, n) => Number(new RegExp(`${n}="?(\\d+)`).exec(s)?.[1] ?? 1)
    let row = null
    let cell = null
    let at = first + 1
    // What's between tags: a cell's content, else a mark (spaces, line breaks).
    const upTo = b => {
        if (b <= at) return
        if (cell) {
            cell.parts.push(...inline(src, at, b))
            cell.to = b
        } else (row ?? {parts}).parts.push({mark: [at, b]})
        at = b
    }
    const endCell = () => {
        if (cell) row.parts.push(cell)
        cell = null
    }
    const endRow = () => {
        endCell()
        if (row) parts.push(row)
        row = null
    }
    tag.lastIndex = at
    let m
    while ((m = tag.exec(src)) && m.index < close + 1) {
        // In code (`...`) a tag is a cell's text.
        if (cell && (src.slice(at, m.index).split('`').length - 1) % 2) continue
        upTo(m.index)
        const [whole, closing, name, attrs] = m
        if (name === 'tr') {
            if (closing) endRow()
            else {
                endRow()
                row = {type: 'row', from: m.index, to: m.index, parts: []}
            }
        } else if (!closing && row) {
            endCell()
            cell = {type: 'cell', head: name === 'th', span: attr(attrs, 'colspan'), rows: attr(attrs, 'rowspan'), from: m.index + whole.length, to: m.index + whole.length, parts: []}
        } else if (closing && cell) {
            row.parts.push(cell)
            cell = null
            row.parts.push({mark: [m.index, m.index + whole.length]})
            at = m.index + whole.length
            if (row) row.to = at
            continue
        }
        ;(row ?? {parts}).parts.push({mark: [m.index, m.index + whole.length]})
        at = m.index + whole.length
        if (row) row.to = at
    }
    upTo(close + 1)
    endRow()
    parts.push({mark: [close + 1, end]})
    return {type: 'table', from: a, to: end, parts}
}

/**
 * A callout's kinds, GitHub's and Obsidian's (`> [!NOTE]`, any case): a
 * quote shown as a box of its kind's colour and icon, its title the
 * rest of the first line, else the kind's name. And a doc comment's
 * tags (jassdoc's `@param x`, `@bug` …: `@` is a user here): `> [!PARAM]
 * x` (its title the argument), `[!BUG]`, `[!PATCH] 1.00`, `[!EVENT]`,
 * `[!ASYNC]`, `[!PURE]`, `[!EFFECT] read`, `[!COMMONAI]`: what the editor's tips are made of.
 * And what's of one platform alone (`[!JVM]`, `[!UJAPI]`, `[!REFORGED]`): shown as the text
 * around it is, its platform's name beside (platforms.mjs).
 */
export const CALLOUTS = ['note', 'tip', 'important', 'warning', 'caution', 'param', 'bug', 'patch', 'event', 'async', 'pure', 'effect', 'commonai', 'jvm', 'ujapi', 'reforged']

/** The blocks of `src` from `from` to `to` (`quotes`: whether `>` quotes here). */
/**
 * A post's own elements (its title, tags, the posts it answers, its
 * files, a map's pictures): HTML-like, as GitHub's markdown takes HTML,
 * so a post is one text, a file's too (a map's README.md). Each at a
 * line's start, outside code blocks and `>>>` quotes (the document's
 * own level); `<name>` to `</name>`, lines between it may take; what's
 * after it on its line is text. An answer's proposals to the post it
 * answers: `<tags add>`, `<tags rm>`, `<author add>`, `<author rm>`
 * (closed by `</tags>`, `</author>`). The server reads them by the same
 * rules (website-rs src/meta.rs).
 */
export const META = ['title', 'tags', 'reply', 'files', 'preview', 'minimap', 'author', 'tags add', 'tags rm', 'author add', 'author rm', 'lang', 'translation', 'declaration', 'map', 'edit', 'sidebar', 'gamepath', 'replaces', 'elements', 'carrier', 'model', 'texture']

/** The element starting at `a` (a line's start): its name and end, or null. */
function metaAt(src, a, to) {
    const m = /^<([a-z]+(?: [a-z]+)?)>/.exec(src.slice(a, Math.min(a + 14, to)))
    if (!m || !META.includes(m[1])) return null
    const closer = m[1].split(' ')[0]
    const close = src.indexOf(`</${closer}>`, a + m[0].length)
    if (close < 0 || close + closer.length + 3 > to) return null
    return {name: m[1], open: a + m[0].length, close, end: close + closer.length + 3}
}

export function blocks(src, from = 0, to = src.length, quotes = true, top = false) {
    const parts = []
    const ls = lines(src, from, to)
    let k = 0
    // The newline after a line: text between the blocks.
    const newline = end => {
        if (end < to) pushText(parts, end, end + 1)
    }
    while (k < ls.length) {
        const [a, b] = ls[k]
        // A code block: ```lang, its lines, ``` (as many backticks as it
        // opened with, or more: ```` lets ``` be its text).
        if (src.startsWith('```', a)) {
            const n = run(src, a, '`')
            const close = src.indexOf('`'.repeat(n), a + n)
            if (close >= 0 && close + n <= to) {
                const first = src.slice(a + n, Math.min(b, close))
                const lang = close > b && /^[\w+#.-]+$/.test(first) ? first : ''
                const body = a + n + (lang ? lang.length + 1 : 0)
                parts.push({type: 'codeblock', from: a, to: close + n, lang, parts: [{mark: [a, body]}, ...(close > body ? [{text: [body, close]}] : []), {mark: [close, close + n]}]})
                // On from the line the block ends on.
                while (k < ls.length && ls[k][1] < close + n) k++
                if (k < ls.length) {
                    const [, e] = ls[k]
                    pushText(parts, close + n, e)
                    newline(e)
                    k++
                }
                continue
            }
        }
        // <include>https://warraft.org/post/<id>#heading</include> (or
        // /post/<id>…): another post's part, by its address (an id never
        // changes; a title may). The heading as the address bar has it,
        // its letters %-escaped or not.
        const inc = /^<include>(\s*(?:https?:\/\/[^/\s<>]+)?\/post\/([0-9a-f]{24})\/?(?:#([^\s<>]*))?\s*)<\/include>\s*$/.exec(src.slice(a, b))
        if (inc) {
            let anchor = inc[3] ?? ''
            try {
                anchor = decodeURIComponent(anchor)
            } catch {
                // Not an escape: as written.
            }
            const end = a + 9 + inc[1].length
            parts.push({type: 'include', id: inc[2], anchor, from: a, to: b, parts: [{mark: [a, a + 9]}, {text: [a + 9, end]}, {mark: [end, b]}]})
            newline(b)
            k++
            continue
        }
        // A formula's block: `<math>` and `</math>` each a line of its own.
        if (src.slice(a, b).trim() === '<math>') {
            let close = -1
            for (let e = k + 1; e < ls.length; e++) {
                if (src.slice(ls[e][0], ls[e][1]).trim() === '</math>') {
                    close = ls[e][0] + src.slice(ls[e][0], ls[e][1]).indexOf('</math>')
                    break
                }
            }
            if (close > 0) {
                const open = a + src.slice(a, b).indexOf('<math>') + 6
                parts.push({type: 'mathblock', from: a, to: close + 7, parts: [{mark: [a, open]}, {text: [open, close]}, {mark: [close, close + 7]}]})
                while (k < ls.length && ls[k][1] < close + 7) k++
                if (k < ls.length) {
                    const [, e] = ls[k]
                    pushText(parts, close + 7, e)
                    newline(e)
                    k++
                }
                continue
            }
        }
        const table = tableAt(src, a, to)
        if (table) {
            parts.push(table)
            while (k < ls.length && ls[k][1] < table.to) k++
            if (k < ls.length) {
                const [, e] = ls[k]
                pushText(parts, table.to, e)
                newline(e)
                k++
            }
            continue
        }
        const me = top ? metaAt(src, a, to) : null
        if (me) {
            parts.push({type: 'meta', name: me.name, from: a, to: me.end, parts: [{mark: [a, me.open]}, ...(me.close > me.open ? [{text: [me.open, me.close]}] : []), {mark: [me.close, me.end]}]})
            // On from the line it ends on: the rest of that line text.
            while (k < ls.length && ls[k][1] < me.end) k++
            if (k < ls.length) {
                const [, e] = ls[k]
                pushText(parts, me.end, e)
                newline(e)
                k++
            }
            continue
        }
        if (quotes && src.startsWith('>>> ', a)) {
            parts.push({type: 'quote', from: a, to, parts: [{mark: [a, a + 4]}, ...blocks(src, a + 4, to, false)]})
            break
        }
        if (quotes && (src.startsWith('> ', a) || (src[a] === '>' && a + 1 === b))) {
            // Quoted lines together: each its mark and its line's blocks.
            const q = {type: 'quote', from: a, to: b, parts: []}
            // `> [!KIND] title`: a callout, its first line its kind and title.
            const c = /^> \[!([a-z]+)\][ \t]*/i.exec(src.slice(a, b))
            const kind = c && c[1].toLowerCase()
            let first = !!kind && CALLOUTS.includes(kind)
            if (first) {
                q.type = 'callout'
                q.kind = kind
            }
            while (k < ls.length && (src.startsWith('> ', ls[k][0]) || (src[ls[k][0]] === '>' && ls[k][0] + 1 === ls[k][1]))) {
                const [qa] = ls[k]
                let [, qb] = ls[k]
                const m = Math.min(qa + 2, qb)
                if (first) {
                    const t = a + c[0].length
                    q.parts.push({mark: [qa, t]}, {type: 'callout-title', kind, from: t, to: qb, parts: inline(src, t, qb)})
                    first = false
                } else if (src.startsWith('```', m)) {
                    // A code block in it: its lines each after its `> `,
                    // closed by as many backticks as it opened with.
                    const fence = '`'.repeat(run(src, m, '`'))
                    const quoted = i => i < ls.length && (src.startsWith('> ', ls[i][0]) || (src[ls[i][0]] === '>' && ls[i][0] + 1 === ls[i][1]))
                    let e = k + 1
                    while (quoted(e) && !src.startsWith(fence, Math.min(ls[e][0] + 2, ls[e][1]))) e++
                    const lang = /^[\w+#.-]*$/.exec(src.slice(m + fence.length, qb))?.[0]
                    if (!quoted(e) || lang === undefined || e === k + 1) {
                        q.parts.push({mark: [qa, m]}, ...blocks(src, m, qb, false))
                    } else {
                        const [ea, eb] = ls[e]
                        const code = {type: 'codeblock', lang, from: m, to: eb, parts: [{mark: [m, qb + 1]}]}
                        for (let i = k + 1; i < e; i++) {
                            const [la, lb] = ls[i]
                            const c = Math.min(la + 2, lb)
                            code.parts.push({mark: [la, c]}, {text: [c, lb + 1]})
                        }
                        code.parts.push({mark: [ea, eb]})
                        q.parts.push({mark: [qa, m]}, code)
                        k = e
                        qb = eb
                    }
                } else {
                    const line = blocks(src, m, qb, false)
                    const list = q.parts.at(-2)
                    if (line.length === 1 && line[0].type === 'list' && list?.type === 'list' && list.ordered === line[0].ordered && q.parts.at(-1).text) {
                        // An item after an item: the same list's.
                        list.parts.push(q.parts.pop(), {mark: [qa, m]}, ...line[0].parts)
                        list.to = qb
                    } else q.parts.push({mark: [qa, m]}, ...line)
                }
                q.to = qb
                k++
                if (k < ls.length && (src.startsWith('> ', ls[k][0]) || (src[ls[k][0]] === '>' && ls[k][0] + 1 === ls[k][1]))) pushText(q.parts, qb, qb + 1)
            }
            parts.push(q)
            newline(q.to)
            continue
        }
        const bl = lineBlock(src, a, b)
        if (bl?.type === 'item') {
            // Items together: a list (ordered as its first).
            const list = {type: 'list', ordered: bl.ordered, from: a, to: b, parts: []}
            while (k < ls.length) {
                const [ia, ib] = ls[k]
                const it = lineBlock(src, ia, ib)
                if (it?.type !== 'item' || it.ordered !== list.ordered) break
                list.parts.push({type: 'item', depth: it.depth, from: ia, to: ib, parts: [{mark: [ia, ia + it.mark]}, ...inline(src, ia + it.mark, ib)]})
                list.to = ib
                k++
                const next = k < ls.length && lineBlock(src, ls[k][0], ls[k][1])
                if (next?.type === 'item' && next.ordered === list.ordered) pushText(list.parts, ib, ib + 1)
            }
            parts.push(list)
            newline(list.to)
            continue
        }
        if (bl) {
            parts.push({type: bl.type, level: bl.level, from: a, to: b, parts: [{mark: [a, a + bl.mark]}, ...inline(src, a + bl.mark, b)]})
            newline(b)
            k++
            continue
        }
        // Plain lines together: one run of inline text (a span may cross lines).
        let end = k
        while (end + 1 < ls.length) {
            const [na, nb] = ls[end + 1]
            if (src.startsWith('```', na) || src.slice(na, nb).trim() === '<math>' || src.startsWith('<include>', na) || (quotes && src.startsWith('>', na)) || lineBlock(src, na, nb) || (top && metaAt(src, na, to)) || tableAt(src, na, to)) break
            end++
        }
        const pb = ls[end][1]
        parts.push(...inline(src, a, pb))
        newline(pb)
        k = end + 1
    }
    return parts
}

/** A text parsed: the document's node. */
export function parse(src) {
    return {type: 'doc', from: 0, to: src.length, parts: blocks(src, 0, src.length, true, true)}
}

/** The block types (shown as blocks; the newline after one is theirs). */
export const BLOCKS = new Set(['meta', 'heading', 'subtext', 'quote', 'callout', 'callout-title', 'list', 'item', 'codeblock', 'mathblock', 'include', 'table'])

/**
 * A post's elements read: `{title, tags, reply, files, preview,
 * minimap, authors, 'tags add', 'tags rm', 'author add', 'author rm',
 * lang, translation, declaration, edit}`
 * (lists split at whitespace, those given more than once together;
 * `authors` a name each `<author>`; a title, a preview, a minimap the
 * last given).
 */
export function meta(src) {
    const out = {title: null, tags: [], reply: [], files: [], preview: null, minimap: null, authors: [], 'tags add': [], 'tags rm': [], 'author add': null, 'author rm': null, lang: null, translation: null, declaration: null, edit: null}
    for (const p of parse(src).parts) {
        if (p.type !== 'meta') continue
        const value = p.parts.find(x => x.text) ? src.slice(...p.parts.find(x => x.text).text).trim() : ''
        if (p.name === 'author') value && out.authors.push(value.split(/\s+/).join(' '))
        else if (Array.isArray(out[p.name])) out[p.name].push(...value.split(/\s+/).filter(Boolean))
        else out[p.name] = value
    }
    return out
}

/** The text without its marks (what's read: a list's preview). */
export function plain(src) {
    let out = ''
    const walk = n => {
        for (const p of n.parts) {
            if (p.text) out += src.slice(...p.text)
            else if (p.type === 'wiki' && !p.label) out += [p.title, p.heading].filter(Boolean).join(' › ')
            else if (!p.mark && p.type !== 'meta') walk(p)
        }
    }
    walk(parse(src))
    return out.trim()
}
