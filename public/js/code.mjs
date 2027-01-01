// Code in posts: ```jass (vjass, zinc), ```lua and ```angelscript (as) blocks coloured (its
// words, strings, numbers, comments), and the names a post describes
// (`<declaration>`: src/declarations.rs) made links to it, its declaration their
// tip: in those blocks, and an `inline` code that is one name. The
// names are asked of the site together (a page's at once), once.

const JASS = new Set(`function endfunction takes returns return local set call if then else elseif endif
loop endloop exitwhen globals endglobals constant native type extends array and or not debug
library endlibrary library_once scope endscope struct endstruct method endmethod static private public
requires needs uses initializer interface endinterface module endmodule implement stub operator readonly
delegate keyword hook textmacro textmacro_once runtextmacro endtextmacro optional defaults inject endinject
import while for break new destroy`.split(/\s+/))
const JASS_TYPES = new Set('nothing integer real boolean string code handle thistype key'.split(' '))
const JASS_VALUES = new Set('true false null this'.split(' '))
const LUA = new Set(`and break do else elseif end for function goto if in local not or repeat return then until while`.split(/\s+/))
const LUA_VALUES = new Set('true false nil self'.split(' '))
const AS = new Set(`and break case cast catch class const continue default do else enum for foreach funcdef if import
interface is mixin namespace not or private protected return switch try typedef using while xor`.split(/\s+/))
const AS_TYPES = new Set(`void bool int int8 int16 int32 int64 uint uint8 uint16 uint32 uint64 float double auto
string array dictionary`.split(/\s+/))
const AS_VALUES = new Set('true false null nil this super'.split(' '))
// Words of AngelScript's that are keywords only in their place (names elsewhere): what's before, what's after.
const AS_PLACED = [
    [/^(?:in|out|inout)$/, /&[ \t]*$/, /^/],
    [/^delete$/, /\)[^;{]*$/, /^\s*;/],
    [/^(?:override|final|explicit|property)$/, /\)[^;{]*$/, /^/],
    [/^(?:shared|external|abstract|final)$/, /(?:^|[\s;}])$/, /^[ \t]+(?:shared|external|abstract|final|mixin|class|interface|enum|funcdef|void|[A-Za-z_]\w*@?[ \t]+\w+[ \t]*\()/],
    [/^function$/, /^/, /^\s*\(/],
]
// A name that's a type by its place: a variable or a function named after it (`unit u`, `A@ a`, `grid<int> g`,
// `K[] list`, `A& a`, `const A &in a`), the only word of a list `<…>`, a class's name and its parents.
const AS_BEFORE_NAME = /^(?:<[\w \t,<>@:[\]]*>)?(?:\[\])*(?:[ \t]*@[ \t]*(?:const[ \t]+)?|[ \t]*&[ \t]*(?:inout|in|out)\b[ \t]*|&[ \t]+|[ \t]+)([A-Za-z_]\w*)/
const asType = (before, after) => {
    const m = AS_BEFORE_NAME.exec(after)
    if (m && !AS.has(m[1])) return true
    if (/\w<$/.test(before) && /^(?:@|\[\])*>/.test(after)) return true
    return /\b(?:class|interface|enum)[ \t]+(?:\w+[ \t]*:[^{;]*)?$/.test(before)
}

/** A language's words: keywords, types, values; its comments; its numbers, whether '…' is one (a rawcode); of
 * AngelScript, how else words are told: `placed`, `type` (by what's before and after), `member` (after it a name
 * only), `line` (a directive), `long` (a string of many lines). */
function language(lang) {
    switch (lang?.toLowerCase()) {
        case 'jass': case 'vjass': case 'zinc': case 'j': return {kw: JASS, types: JASS_TYPES, values: JASS_VALUES, comment: '//', block: ['/*', '*/'], raw: true}
        case 'angelscript': case 'as': return {
            kw: AS, types: AS_TYPES, values: AS_VALUES, comment: '//', block: ['/*', '*/'], raw: true,
            number: /^(?:0x[0-9a-f]+|0b[01]+|0o[0-7]+|0d\d+|(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?f?)/i,
            placed: AS_PLACED, type: asType, member: '.', line: /^#[a-z]+/, long: '"""',
        }
        case 'lua': return {kw: LUA, types: new Set(), values: LUA_VALUES, comment: '--', block: ['--[[', ']]']}
        default: return null
    }
}

import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'

const span = (cls, text) => {
    const s = document.createElement('span')
    s.className = cls
    s.textContent = text
    return s
}

const NUMBER = /^(?:0x[0-9a-f]+|\$[0-9a-f]+|\d+\.?\d*|\.\d+)/i

/** `text` in `lang` as coloured pieces (null: a language not known). */
export function colour(text, lang) {
    const l = language(lang)
    if (!l) return null
    const out = document.createDocumentFragment()
    let plain = ''
    const flush = () => {
        if (plain) out.append(plain)
        plain = ''
    }
    const put = (cls, t) => {
        flush()
        out.append(span(cls, t))
    }
    let i = 0
    while (i < text.length) {
        const rest = text.slice(i)
        let m
        if (rest.startsWith(l.block[0])) {
            const end = text.indexOf(l.block[1], i + l.block[0].length)
            const to = end < 0 ? text.length : end + l.block[1].length
            put('tok-comment', text.slice(i, to))
            i = to
        } else if (rest.startsWith(l.comment)) {
            const end = text.indexOf('\n', i)
            const to = end < 0 ? text.length : end
            put('tok-comment', text.slice(i, to))
            i = to
        } else if (l.long && rest.startsWith(l.long)) {
            const end = text.indexOf(l.long, i + l.long.length)
            const to = end < 0 ? text.length : end + l.long.length
            put('tok-string', text.slice(i, to))
            i = to
        } else if (l.line && (m = l.line.exec(rest)) && /(?:^|\n)[ \t]*$/.test(text.slice(0, i))) {
            put('tok-keyword', m[0])
            i += m[0].length
        } else if (text[i] === '"' || text[i] === "'") {
            const q = text[i]
            let j = i + 1
            while (j < text.length && text[j] !== q && text[j] !== '\n') j += text[j] === '\\' ? 2 : 1
            const to = Math.min(j + 1, text.length)
            // 'hfoo': a rawcode, a number.
            put(q === "'" && l.raw ? 'tok-number' : 'tok-string', text.slice(i, to))
            i = to
        } else if ((m = (l.number ?? NUMBER).exec(rest)) && !/\w/.test(text[i - 1] ?? '')) {
            put('tok-number', m[0])
            i += m[0].length
        } else if ((m = /^[A-Za-z_]\w*/.exec(rest))) {
            const w = m[0]
            const before = l.type ? text.slice(Math.max(0, i - 200), i) : ''
            const after = l.type ? rest.slice(w.length) : ''
            if (l.member && text[i - 1] === l.member) plain += w
            else if (l.placed?.some(([word, b, a]) => word.test(w) && b.test(before) && a.test(after))) put('tok-keyword', w)
            else if (l.kw.has(w)) put('tok-keyword', w)
            else if (l.types.has(w)) put('tok-type', w)
            else if (l.values.has(w)) put('tok-value', w)
            // A type a post describes is linked too.
            else put(l.type?.(before, after) ? 'tok-type tok-name' : 'tok-name', w)
            i += w.length
        } else {
            plain += text[i]
            i++
        }
    }
    flush()
    return out
}

/** Names asked of the site: name → `{post, declaration}` or null. */
const known = new Map()
const waiting = new Map()
let timer = 0

function ask(name, el) {
    if (known.has(name)) return show(el, known.get(name))
    if (!waiting.has(name)) waiting.set(name, [])
    waiting.get(name).push(el)
    timer ||= setTimeout(flush, 0)
}

async function flush() {
    timer = 0
    const names = [...waiting.keys()].slice(0, 500)
    const els = new Map(names.map(n => [n, waiting.get(n)]))
    names.forEach(n => waiting.delete(n))
    if (waiting.size) timer = setTimeout(flush, 0)
    let found = []
    try {
        const r = await fetch('/api/declarations/lookup', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({names})})
        if (r.ok) found = await r.json()
    } catch {
        // Offline: the names stay text.
    }
    for (const n of names) known.set(n, null)
    for (const f of found) known.set(f.name, f)
    for (const [n, list] of els) list.forEach(el => show(el, known.get(n)))
}

/** A name a post describes: a link to it (not on its own post). */
function show(el, f) {
    if (!f || location.pathname === `/post/${f.post}`) return
    const a = document.createElement('a')
    a.className = `${el.className} declaration-link`
    a.href = `/post/${f.post}`
    a.dataset.tip = f.declaration ?? ''
    a.textContent = el.textContent
    el.replaceWith(a)
}

/** A post's rendered text: its code blocks coloured, the names in its code made links. */
export function decorate(root) {
    for (const code of root.querySelectorAll('pre > code[data-lang]')) {
        const pieces = colour(code.textContent, code.dataset.lang)
        if (!pieces) continue
        code.replaceChildren(pieces)
        code.classList.add('coloured')
        for (const s of code.querySelectorAll('.tok-name')) ask(s.textContent, s)
    }
    for (const code of root.querySelectorAll(':not(pre) > code')) {
        const m = /^([A-Za-z_]\w*)(\(\))?$/.exec(code.textContent)
        if (m && m[1].length > 1) {
            const s = span('tok-name', code.textContent)
            code.replaceChildren(s)
            ask(m[1], s)
        }
    }
}

/** A small button: its icon, its tip. */
function tool(name, tip, onClick) {
    const b = document.createElement('button')
    b.type = 'button'
    b.className = 'icon-button small code-tool'
    b.dataset.tip = tip
    b.setAttribute('aria-label', tip)
    b.append(icon(name))
    b.addEventListener('click', onClick)
    return b
}

/** Its text copied; the button a tick a moment. */
const copier = pre => copyButton(() => pre.querySelector('code')?.textContent ?? pre.textContent)

/** A button that copies what `text` gives; a tick a moment. */
export function copyButton(text) {
    const b = tool('copy', tr('Скопировать'), async () => {
        try {
            await navigator.clipboard.writeText(text())
        } catch {
            return
        }
        b.replaceChildren(icon('check'))
        b.classList.add('done')
        b.dataset.tip = tr('Скопировано')
        clearTimeout(b.timer)
        b.timer = setTimeout(() => {
            b.replaceChildren(icon('copy'))
            b.classList.remove('done')
            b.dataset.tip = tr('Скопировать')
        }, 1500)
    })
    return b
}

/** The block on the whole screen (a modal dialog: Esc or ✕ closes it), coloured and linked as it is. */
function fullscreen(pre, lang, ...tools) {
    const dialog = document.createElement('dialog')
    dialog.className = 'code-full'
    const head = document.createElement('div')
    head.className = 'code-full-head'
    const name = document.createElement('span')
    name.className = 'code-lang'
    name.textContent = lang ?? ''
    const big = pre.cloneNode(true)
    head.append(name, ...tools.map(t => tool(t.icon, t.tip, () => {
        dialog.close()
        t.act()
    })), copier(big), tool('close', tr('Закрыть'), () => dialog.close()))
    dialog.append(head, big)
    dialog.addEventListener('close', () => dialog.remove())
    // A click on the dim around it closes it, and a link followed (a declaration's post).
    dialog.addEventListener('click', e => (e.target === dialog || e.target.closest('a')) && dialog.close())
    document.body.append(dialog)
    dialog.showModal()
}

/** A text as it's written (a post's markup) on the whole screen, to read and copy; `tools` beside: `{icon, tip, act}` each. */
export function source(text, name, ...tools) {
    const [pre, code] = [document.createElement('pre'), document.createElement('code')]
    code.textContent = text
    pre.className = 'source'
    pre.append(code)
    fullscreen(pre, name, ...tools)
}

/** A code block with its tools: copy, the whole screen (shown over its corner). */
export function codeBlock(pre, lang) {
    const box = document.createElement('div')
    box.className = 'code-block'
    const tools = document.createElement('div')
    tools.className = 'code-tools'
    if (lang) {
        const name = document.createElement('span')
        name.className = 'code-lang'
        name.textContent = lang
        tools.append(name)
    }
    tools.append(copier(pre), tool('expand', tr('Во весь экран'), () => fullscreen(pre, lang)))
    box.append(pre, tools)
    return box
}
