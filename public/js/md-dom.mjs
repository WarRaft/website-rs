// Markdown (md.mjs) in the page: a post's text shown (`render`), and the
// editor where what's typed shows as it will be, Discord's way: the text
// as typed, its marks dimmed, what they mark styled (`editor`).
import {parse, BLOCKS, slug} from './md.mjs'
import {t as tr} from './i18n.mjs'
import {icon} from './icons.mjs'
import {tex} from './tex.mjs'
import {diagram} from './diagram.mjs'
import {decorate, codeBlock} from './code.mjs'
import {PLATFORMS, platformPart} from './platforms.mjs'

/** A formula's MathML (tex.mjs's tree) as elements; its TeX kept as its text for a screen reader and a copy. */
function mathml(n, source) {
    if (n.text !== undefined) return document.createTextNode(n.text)
    const el = document.createElementNS('http://www.w3.org/1998/Math/MathML', n.tag)
    for (const [k, v] of Object.entries(n.attrs ?? {})) el.setAttribute(k, v)
    for (const c of n.children) el.append(mathml(c))
    if (source !== undefined) el.setAttribute('alttext', source)
    return el
}

/** A callout's kind: its icon and its title when it has none of its own. */
const CALLOUT = {
    note: ['info', 'Заметка'],
    tip: ['bulb', 'Совет'],
    important: ['important', 'Важно'],
    warning: ['warning', 'Внимание'],
    caution: ['stop', 'Осторожно'],
    param: ['code', 'Параметр'],
    bug: ['bug', 'Баг'],
    patch: ['history', 'Патч'],
    event: ['bell', 'Событие'],
    async: ['warning', 'Асинхронно'],
    pure: ['check', 'Чистая функция'],
    effect: ['code', 'Эффект'],
    commonai: ['games', 'Только common.ai'],
}

const TAGS = {
    bold: 'strong', italic: 'em', underline: 'u', strike: 's', code: 'code',
    subtext: 'small', quote: 'blockquote', item: 'li',
}

/** Wiki links' posts asked of the site together (a page's at once): `by\ntitle` → its id or null. */
const titles = new Map()
const asking = new Map()

function postTitled(by, title) {
    const key = `${by}\n${title.toLowerCase()}`
    if (titles.has(key)) return titles.get(key)
    let ask = asking.get(by)
    if (!ask) {
        ask = new Map()
        asking.set(by, ask)
        setTimeout(async () => {
            asking.delete(by)
            const got = await fetch(`/api/titles?t=${encodeURIComponent([...ask.keys()].join('\n'))}&by=${encodeURIComponent(by)}`)
                .then(r => r.ok ? r.json() : {}).catch(() => ({}))
            for (const [t, done] of ask) done(got[t] ?? null)
        })
    }
    const p = new Promise(done => ask.set(title, done))
    titles.set(key, p)
    return p
}

/** What links with no text to other posts show, asked of the site together
 * (`id` or `id#anchor` → the post's title › the heading's words, or null). */
const names = new Map()
let naming = null

function postNamed(key) {
    if (names.has(key)) return names.get(key)
    if (!naming) {
        naming = new Map()
        setTimeout(async () => {
            const ask = naming
            naming = null
            const got = await fetch(`/api/links?k=${encodeURIComponent([...ask.keys()].join('\n'))}`)
                .then(r => r.ok ? r.json() : {}).catch(() => ({}))
            for (const [k, done] of ask) done(got[k] ?? null)
        })
    }
    const p = new Promise(done => naming.set(key, done))
    names.set(key, p)
    return p
}

/** A post's address (`/post/<id>#heading`, the site's own full one): [id, anchor]. */
function postOf(href) {
    const m = /^(?:https:\/\/warraft\.org)?\/post\/([0-9a-f]{24})(?:#(.*))?$/.exec(href)
    if (!m) return null
    let anchor = m[2] ?? ''
    try { anchor = decodeURIComponent(anchor) } catch {}
    return [m[1], anchor]
}

/** Includes' parts asked of the site once a page (`id#anchor` → its part or null). */
const included = new Map()

function includedPart(id, anchor) {
    const key = `${id}#${anchor}`
    if (!included.has(key)) {
        included.set(key, fetch(`/api/include?id=${id}&h=${encodeURIComponent(anchor)}`)
            .then(r => r.ok ? r.json() : null).catch(() => null))
    }
    return included.get(key)
}

/** A heading's text (its words, the marks gone). */
function words(src, node) {
    return node.parts.map(p => p.text ? src.slice(...p.text) : p.mark ? '' : words(src, p)).join('')
}

/**
 * A text shown: elements of its parts, the marks gone, nothing of it as
 * HTML (text nodes only); links only to http(s) and the site's posts.
 * Headings get ids (`slug`): a link's `#…`.
 * @param {string} src
 * @param {{post?: string, by?: string, included?: boolean}} [o] the post it
 *   is (its headings' links), its author (a wiki link's post: theirs
 *   first), whether it's an include's part (its own includes only links)
 * @returns {HTMLElement}
 */
export function render(src, o = {}) {
    const box = document.createElement('div')
    box.className = 'md'
    const ids = new Set()
    const own = anchor => `${o.post ? `/post/${o.post}` : ''}#${anchor}`
    const add = (parent, node) => {
        let afterBlock = false
        for (const p of node.parts) {
            if (p.mark) continue
            if (p.text) {
                let [a, b] = p.text
                // The newline after a block is the block's end.
                if (afterBlock && src[a] === '\n') a++
                // The text's start: not blank lines (those after its elements).
                if (node.type === 'doc' && !parent.childNodes.length) while (a < b && src[a] === '\n') a++
                // A code block's last newline (before its closing ```).
                if (node.type === 'codeblock' && src[b - 1] === '\n' && p === node.parts.findLast(x => x.text)) b--
                if (a < b) parent.append(src.slice(a, b))
                afterBlock = false
                continue
            }
            // A post's elements (its title, tags …): shown by the page,
            // not in its text.
            if (p.type === 'meta') {
                afterBlock = true
                continue
            }
            parent.append(element(p))
            afterBlock = BLOCKS.has(p.type)
        }
        return parent
    }
    const element = n => {
        let el
        switch (n.type) {
            case 'heading': {
                el = add(document.createElement(`h${n.level + 2}`), n)
                const base = slug(words(src, n))
                if (!base) return el
                let id = base
                for (let k = 2; ids.has(id); k++) id = `${base}-${k}`
                ids.add(id)
                el.id = id
                const a = document.createElement('a')
                a.className = 'anchor'
                a.href = own(id)
                a.textContent = '#'
                el.append(a)
                return el
            }
            case 'list':
                el = document.createElement(n.ordered ? 'ol' : 'ul')
                break
            case 'table':
                el = document.createElement('table')
                break
            case 'callout':
                if (PLATFORMS[n.kind]) return platformPart(add(document.createElement('div'), n), n.kind)
                el = document.createElement('div')
                el.className = `callout callout-${n.kind}`
                el.setAttribute('role', 'note')
                break
            case 'callout-title': {
                // Its kind's icon, then its own title, else the kind's name.
                el = add(document.createElement('div'), n)
                if (PLATFORMS[n.kind]) {
                    el.className = 'platform-title'
                    return el
                }
                const kind = CALLOUT[n.kind ?? 'note']
                if (!el.textContent.trim()) el.replaceChildren(tr(kind[1]))
                el.className = 'callout-title'
                el.prepend(icon(kind[0]))
                return el
            }
            case 'row':
                el = document.createElement('tr')
                break
            case 'cell':
                el = document.createElement(n.head ? 'th' : 'td')
                if (n.span > 1) el.colSpan = n.span
                if (n.rows > 1) el.rowSpan = n.rows
                break
            case 'math':
            case 'mathblock': {
                const t = n.parts.find(p => p.text)
                const source = t ? src.slice(...t.text) : ''
                return mathml(tex(source, n.type === 'mathblock'), source)
            }
            case 'codeblock': {
                // ```mermaid: a diagram (diagram.mjs).
                if (n.lang?.toLowerCase() === 'mermaid') {
                    const t = n.parts.filter(p => p.text).map(p => src.slice(...p.text)).join('')
                    return diagram(t)
                }
                const pre = document.createElement('pre')
                const code = add(document.createElement('code'), n)
                if (n.lang) code.dataset.lang = n.lang
                pre.append(code)
                return codeBlock(pre, n.lang)
            }
            case 'link':
            case 'url':
                el = document.createElement('a')
                // No text (Writerside's `[](x.md)`): what it links to named,
                // its address till then (and if it's nothing of the site's).
                if (n.type === 'link' && n.parts.every(p => p.mark)) {
                    el.textContent = n.href
                    const post = postOf(n.href)
                    if (n.href.startsWith('#')) {
                        // A heading of this text: its words, once the text is drawn.
                        const id = slug(n.href.slice(1))
                        queueMicrotask(() => {
                            const h = [...box.querySelectorAll('[id]')].find(x => x.id === id)
                            if (!h) return
                            const c = h.cloneNode(true)
                            c.querySelector('.anchor')?.remove()
                            if (c.textContent.trim()) el.textContent = c.textContent.trim()
                        })
                    } else if (post) {
                        postNamed(post[1] ? `${post[0]}#${post[1]}` : post[0]).then(name => {
                            if (name) el.textContent = name
                        })
                    }
                }
                if (n.href.startsWith('#')) {
                    el.href = own(slug(n.href.slice(1)))
                    break
                }
                el.href = n.href
                // The site's own page: followed here, as its links are.
                if (n.href.startsWith('/')) break
                el.target = '_blank'
                el.rel = 'noopener nofollow ugc'
                break
            case 'include': {
                // Another post's part: drawn when it comes, under a link to it.
                el = document.createElement('div')
                el.className = 'include'
                const link = document.createElement('a')
                link.className = 'include-from'
                link.href = `/post/${n.id}${n.anchor ? `#${n.anchor}` : ''}`
                link.textContent = decodeURIComponent(link.pathname + link.hash)
                el.append(link)
                if (o.included) return el
                includedPart(n.id, n.anchor).then(part => {
                    if (!part) {
                        el.classList.add('missing')
                        link.dataset.tip = tr('Нет такого поста или заголовка в нём')
                        return
                    }
                    link.textContent = [part.title, part.heading].filter(Boolean).join(' › ')
                    const body = render(part.text, {post: part.id, by: o.by, included: true})
                    // Its headings' ids are its post's: not this page's.
                    for (const h of body.querySelectorAll('[id]')) h.removeAttribute('id')
                    el.append(body)
                })
                return el
            }
            case 'wiki': {
                // Its text: given, else the title (› the heading).
                el = document.createElement('a')
                el.className = 'wiki'
                if (n.label) add(el, n)
                else el.textContent = [n.title, n.heading].filter(Boolean).join(' › ')
                if (!n.title) {
                    el.href = own(n.anchor)
                    return el
                }
                postTitled(o.by ?? '', n.title).then(id => {
                    if (id) el.href = `/post/${id}${n.anchor ? `#${n.anchor}` : ''}`
                    else {
                        el.classList.add('missing')
                        el.dataset.tip = tr('Нет поста с таким названием')
                    }
                })
                return el
            }
            case 'hashtag':
                el = document.createElement('a')
                el.href = `/t/${encodeURIComponent(n.tag)}`
                el.className = 'tag'
                el.textContent = `#${n.tag}`
                return el
            case 'mention':
                // Their page (/u/<name or id>).
                el = document.createElement('a')
                el.className = 'mention'
                el.href = `/u/${encodeURIComponent(n.name ?? n.id)}`
                el.textContent = `@${n.name ?? n.id}`
                return el
            case 'spoiler':
                el = document.createElement('span')
                el.className = 'spoiler'
                el.addEventListener('click', () => el.classList.add('shown'))
                break
            case 'escape':
                el = document.createElement('span')
                break
            default:
                el = document.createElement(TAGS[n.type] ?? 'span')
        }
        if (n.type === 'item' && n.depth) el.style.marginLeft = `${n.depth * 1.5}em`
        return add(el, n)
    }
    // Its code coloured, the names a post describes linked (code.mjs).
    decorate(add(box, parse(src)))
    return box
}

/** A text as the editor shows it: every character there, in spans. */
function highlight(src) {
    const frag = document.createDocumentFragment()
    const add = (parent, node) => {
        for (const p of node.parts) {
            if (p.mark || p.text) {
                const t = src.slice(...(p.mark ?? p.text))
                if (p.mark) {
                    const m = document.createElement('span')
                    m.className = 'md-mark'
                    m.textContent = t
                    parent.append(m)
                } else {
                    parent.append(t)
                }
                continue
            }
            const el = document.createElement('span')
            el.className = `md-${p.type}${p.level ? ` md-h${p.level}` : ''}${p.name ? ` md-meta-${p.name}` : ''}`
            parent.append(add(el, p))
        }
        return parent
    }
    return add(frag, parse(src))
}

/** The characters before (`node`, `offset`) in `root`. */
function offsetOf(root, node, offset) {
    const r = document.createRange()
    r.selectNodeContents(root)
    r.setEnd(node, offset)
    return r.toString().length
}

/** Where the `n`th character is: a text node and an offset. */
function pointAt(root, n) {
    const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
    let last = null
    for (let t = walk.nextNode(); t; t = walk.nextNode()) {
        if (n <= t.length) return [t, n]
        n -= t.length
        last = t
    }
    return last ? [last, last.length] : [root, 0]
}

/**
 * The editor: a field whose text is markdown, shown as it will be while
 * typed (the marks dimmed). Its own undo (the field is drawn anew at each
 * change, which the browser's undo doesn't know).
 * `complete`: what `#` and `@` offer as they're typed (Discord's list
 * under the caret: ↑ ↓, Enter or Tab to take one, Esc to close), by the
 * mark: the text typed after it → items, each `{label, insert, hint?,
 * image?, after?}` (`insert` written after the mark, `after` after it: a
 * space if not given); by `<name>`: inside that element, its word being
 * typed; `<author>`: all of it typed (a name has spaces).
 * Taking one replaces what was typed.
 * @param {{value?: string, placeholder?: string, onInput?: (text: string) => void, onPasteFiles?: (files: File[]) => void, // pasted
 *   complete?: Record<string, (q: string) => Promise<{label: string, insert: string, hint?: string, image?: string}[]>>}} o
 */
export function editor(o = {}) {
    const el = document.createElement('div')
    el.className = 'md-editor'
    el.contentEditable = 'plaintext-only'
    el.spellcheck = true
    el.dataset.placeholder = o.placeholder ?? ''
    el.setAttribute('role', 'textbox')
    el.setAttribute('aria-multiline', 'true')
    let value = o.value ?? ''
    let composing = false
    const history = [{value, at: [value.length, value.length]}]
    let step = 0
    let lastPush = 0

    const selection = () => {
        const s = getSelection()
        if (!s.rangeCount || !el.contains(s.anchorNode)) return [value.length, value.length]
        return [offsetOf(el, s.anchorNode, s.anchorOffset), offsetOf(el, s.focusNode, s.focusOffset)]
    }
    const select = ([a, b]) => {
        const s = getSelection()
        const [an, ao] = pointAt(el, a)
        const [bn, bo] = pointAt(el, b)
        s.setBaseAndExtent(an, ao, bn, bo)
    }
    const draw = () => {
        el.replaceChildren(highlight(value))
        // A last empty line shows (and the caret can be on it).
        if (value === '' || value.endsWith('\n')) el.append(document.createElement('br'))
        el.classList.toggle('empty', value === '')
    }
    const read = () => {
        // The text nodes' text (the last line's <br> isn't text).
        let t = ''
        const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
        for (let n = walk.nextNode(); n; n = walk.nextNode()) t += n.data
        return t
    }
    const changed = (record = true) => {
        const at = selection()
        value = read()
        draw()
        if (document.activeElement === el) select(at)
        if (record) {
            const now = Date.now()
            // Typing close together: one step to undo.
            if (now - lastPush < 600 && step === history.length - 1 && step > 0) history[step] = {value, at}
            else {
                history.splice(step + 1)
                history.push({value, at})
                step = history.length - 1
            }
            lastPush = now
        }
        o.onInput?.(value)
    }
    /** The selection replaced by `text` (Enter, a paste): the caret after it. */
    const insert = text => {
        const [a, b] = selection().sort((x, y) => x - y)
        set(value.slice(0, a) + text + value.slice(b), [a + text.length, a + text.length])
    }
    /** The selection marked `m` on both sides (or the marks taken off). */
    const wrap = m => {
        const [a, b] = selection().sort((x, y) => x - y)
        const inner = value.slice(a, b)
        let next
        let at
        if (value.slice(a - m.length, a) === m && value.slice(b, b + m.length) === m) {
            next = value.slice(0, a - m.length) + inner + value.slice(b + m.length)
            at = [a - m.length, b - m.length]
        } else {
            next = value.slice(0, a) + m + inner + m + value.slice(b)
            at = [a + m.length, b + m.length]
        }
        set(next, at)
    }
    const set = (next, at, here = true) => {
        value = next
        draw()
        if (here) select(at)
        history.splice(step + 1)
        history.push({value, at})
        step = history.length - 1
        lastPush = 0
        o.onInput?.(value)
    }
    const go = to => {
        if (to < 0 || to >= history.length) return
        step = to
        value = history[step].value
        draw()
        select(history[step].at)
        o.onInput?.(value)
    }

    el.addEventListener('compositionstart', () => { composing = true })
    el.addEventListener('compositionend', () => {
        composing = false
        changed()
    })
    // The list of what `#` and `@` offer: shown while the caret is after
    // one and a word being typed.
    const menu = document.createElement('div')
    menu.className = 'md-complete'
    menu.hidden = true
    let items = []
    let chosen = 0
    let asking = null
    let asked = 0
    const close = () => {
        menu.hidden = true
        items = []
        asking = null
    }
    const typed = () => {
        const [a, b] = selection()
        if (a !== b || !o.complete) return null
        // Inside an element (`<tags>`): its word being typed.
        const inside = parse(value).parts.find(p => p.type === 'meta' && p.parts[0].mark[1] <= b && b <= p.parts.at(-1).mark[0])
        if (inside) {
            const typedIn = value.slice(inside.parts[0].mark[1], b)
            // An author's name: all of it (up to 100).
            const w = inside.name.startsWith('author') ? (typedIn.includes('\n') ? null : typedIn.slice(-100)) : /[^\s]{0,32}$/u.exec(typedIn)[0]
            if (w === null) return null
            const key = `<${inside.name}>`
            return o.complete[key] ? {mark: key, q: w, from: b - w.length, to: b, written: ''} : null
        }
        const m = /(^|[^\p{L}\p{N}_])([#@])([\p{L}\p{N}_.-]{0,32})$/u.exec(value.slice(0, b))
        if (!m || !o.complete[m[2]]) return null
        return {mark: m[2], q: m[3], from: b - m[3].length - 1, to: b, written: m[2]}
    }
    const show = () => {
        if (!el.isConnected) {
            menu.remove()
            return
        }
        menu.replaceChildren(...items.map((it, i) => {
            const row = document.createElement('div')
            row.className = `md-complete-item${i === chosen ? ' chosen' : ''}`
            if (it.image) {
                const img = document.createElement('img')
                img.src = it.image
                img.alt = ''
                row.append(img)
            }
            const label = document.createElement('span')
            label.textContent = it.label
            row.append(label)
            if (it.hint) {
                const hint = document.createElement('span')
                hint.className = 'hint'
                hint.textContent = it.hint
                row.append(hint)
            }
            // Taken by the mouse without the field losing its caret.
            row.addEventListener('mousedown', e => {
                e.preventDefault()
                take(i)
            })
            return row
        }))
        menu.hidden = !items.length
        if (!items.length) return
        // Under the caret, inside the window.
        const s = getSelection()
        const r = s.rangeCount ? s.getRangeAt(0).getBoundingClientRect() : el.getBoundingClientRect()
        const box = el.getBoundingClientRect()
        menu.style.left = `${Math.max(0, Math.min(r.left, innerWidth - 320))}px`
        menu.style.top = `${(r.bottom || box.top) + 4}px`
    }
    const ask = () => {
        const t = typed()
        if (!t) return close()
        const key = `${t.mark}${t.q}`
        if (asking === key) return
        asking = key
        const n = ++asked
        setTimeout(async () => {
            if (n !== asked) return
            const list = await o.complete[t.mark](t.q).catch(() => [])
            if (n !== asked || !typed()) return
            items = list
            chosen = 0
            show()
        }, 120)
    }
    const take = i => {
        const t = typed()
        const it = items[i]
        close()
        if (!t || !it) return
        const text = `${t.written}${it.insert}${it.after ?? ' '}`
        set(value.slice(0, t.from) + text + value.slice(t.to), [t.from + text.length, t.from + text.length])
    }
    el.addEventListener('keyup', e => { if (!['ArrowUp', 'ArrowDown', 'Enter', 'Tab', 'Escape'].includes(e.key)) ask() })
    el.addEventListener('click', ask)
    el.addEventListener('blur', () => setTimeout(close, 150))
    document.body.append(menu)

    el.addEventListener('input', () => { if (!composing) changed() })
    el.addEventListener('keydown', e => {
        if (!menu.hidden && items.length) {
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
                e.preventDefault()
                chosen = (chosen + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length
                return show()
            }
            if (e.key === 'Enter' || e.key === 'Tab') {
                e.preventDefault()
                return take(chosen)
            }
            if (e.key === 'Escape') {
                e.preventDefault()
                return close()
            }
        }
        const mod = e.metaKey || e.ctrlKey
        if (e.key === 'Enter' && !mod) {
            e.preventDefault()
            insert('\n')
        } else if (mod && !e.altKey && e.key.toLowerCase() === 'z') {
            e.preventDefault()
            go(e.shiftKey ? step + 1 : step - 1)
        } else if (mod && e.key.toLowerCase() === 'y') {
            e.preventDefault()
            go(step + 1)
        } else if (mod && ['b', 'i', 'u'].includes(e.key.toLowerCase())) {
            e.preventDefault()
            wrap({b: '**', i: '*', u: '__'}[e.key.toLowerCase()])
        }
    })
    el.addEventListener('paste', e => {
        const files = [...e.clipboardData.files]
        e.preventDefault()
        if (files.length) o.onPasteFiles?.(files)
        else insert(e.clipboardData.getData('text/plain'))
    })
    // (Files dropped on it are its form's: posts.mjs.)
    draw()
    return {
        element: el,
        get value() { return value },
        /** Another text: the caret, if it's here, where it was in what's the same. */
        set value(v) {
            const here = document.activeElement === el
            let same = 0
            while (same < v.length && v[same] === value[same]) same++
            const moved = n => n <= same ? n : Math.max(same, n + v.length - value.length)
            set(v, here ? selection().map(moved) : [v.length, v.length], here)
        },
        /** `before` and `after` put round the selection (where the caret was last), the caret between. */
        insert: (before, after = '') => {
            el.focus()
            const [a, b] = selection().sort((x, y) => x - y)
            const inner = value.slice(a, b)
            set(value.slice(0, a) + before + inner + after + value.slice(b), [a + before.length, a + before.length + inner.length])
        },
        focus: () => el.focus(),
        /** Focused, the caret at the `n`th character. */
        caret: n => {
            el.focus()
            select([n, n])
        },
    }
}
