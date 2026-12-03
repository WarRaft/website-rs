// Markdown (md.mjs) in the page: a post's text shown (`render`), and the
// editor where what's typed shows as it will be, Discord's way: the text
// as typed, its marks dimmed, what they mark styled (`editor`).
import {parse, BLOCKS} from './md.mjs'

const TAGS = {
    bold: 'strong', italic: 'em', underline: 'u', strike: 's', code: 'code',
    subtext: 'small', quote: 'blockquote', item: 'li',
}

/**
 * A text shown: elements of its parts, the marks gone, nothing of it as
 * HTML (text nodes only); links only to http(s).
 * @param {string} src
 * @param {(id: string) => string} [userName] a mention's name by its id
 * @returns {HTMLElement}
 */
export function render(src, userName) {
    const box = document.createElement('div')
    box.className = 'md'
    const add = (parent, node) => {
        let afterBlock = false
        for (const p of node.parts) {
            if (p.mark) continue
            if (p.text) {
                let [a, b] = p.text
                // The newline after a block is the block's end.
                if (afterBlock && src[a] === '\n') a++
                if (node.type === 'codeblock' && src[b - 1] === '\n') b--
                if (a < b) parent.append(src.slice(a, b))
                afterBlock = false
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
            case 'heading':
                el = document.createElement(`h${n.level + 2}`)
                break
            case 'list':
                el = document.createElement(n.ordered ? 'ol' : 'ul')
                break
            case 'codeblock': {
                el = document.createElement('pre')
                const code = add(document.createElement('code'), n)
                if (n.lang) code.dataset.lang = n.lang
                el.append(code)
                return el
            }
            case 'link':
            case 'url':
                el = document.createElement('a')
                el.href = n.href
                el.target = '_blank'
                el.rel = 'noopener nofollow ugc'
                break
            case 'hashtag':
                el = document.createElement('a')
                el.href = `/t/${encodeURIComponent(n.tag)}`
                el.className = 'tag'
                el.textContent = `#${n.tag}`
                return el
            case 'mention':
                el = document.createElement('span')
                el.className = 'mention'
                el.textContent = `@${n.name ?? userName?.(n.id) ?? n.id}`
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
    return add(box, parse(src))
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
            el.className = `md-${p.type}${p.level ? ` md-h${p.level}` : ''}`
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
 * @param {{value?: string, placeholder?: string, onInput?: (text: string) => void, onPasteFiles?: (files: File[]) => void}} o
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
    const set = (next, at) => {
        value = next
        draw()
        select(at)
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
    el.addEventListener('input', () => { if (!composing) changed() })
    el.addEventListener('keydown', e => {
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
    // Dropped text: as text.
    el.addEventListener('drop', e => {
        const files = [...(e.dataTransfer?.files ?? [])]
        if (files.length) {
            e.preventDefault()
            o.onPasteFiles?.(files)
        }
    })
    draw()
    return {
        element: el,
        get value() { return value },
        set value(v) { set(v, [v.length, v.length]) },
        focus: () => el.focus(),
    }
}
