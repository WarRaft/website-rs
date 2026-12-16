// A book's tree beside the page (series.rs's `sidebar`): its links and
// groups. A link with children: the link opens its post, the arrow beside
// it folds; a group (words, no link): the words and the arrow both fold.
// The way to the post shown is open, the post marked; what's folded or
// opened by hand is kept for the book while the site is open. A book in
// it not loaded yet (`more`: a big one) is asked when opened. Its right
// edge dragged makes it wider or narrower (kept; a double click: as it was).

import {h, api} from './dom.mjs'
import {icon} from './icons.mjs'
import {t} from './i18n.mjs'

/** Each book's items opened (true) or folded (false) by hand, by their place (`0.3.1`). */
const opened = new Map()

const aside = () => document.querySelector('.book')

/** The tree's width (`--book`), dragged by its right edge: kept between these. */
const narrowest = 200, widest = 560
const widthKey = 'book-width'
const widthSet = px => {
    const w = Math.round(Math.min(widest, Math.max(narrowest, px)))
    document.documentElement.style.setProperty('--book', `${w}px`)
    return w
}
{
    const kept = Number(localStorage.getItem(widthKey))
    if (kept) widthSet(kept)
}

/** The right edge's handle: dragged, the tree as wide as the pointer. */
const resizer = box => {
    const handle = h('div.book-resize', {'aria-hidden': 'true'})
    handle.addEventListener('pointerdown', e => {
        if (e.button !== 0) return
        e.preventDefault()
        handle.setPointerCapture(e.pointerId)
        const left = box.getBoundingClientRect().left
        document.body.classList.add('book-resizing')
        const move = m => widthSet(m.clientX - left)
        const up = () => {
            handle.removeEventListener('pointermove', move)
            document.body.classList.remove('book-resizing')
            localStorage.setItem(widthKey, String(widthSet(box.getBoundingClientRect().width)))
        }
        handle.addEventListener('pointermove', move)
        handle.addEventListener('pointerup', up, {once: true})
        handle.addEventListener('pointercancel', up, {once: true})
    })
    handle.addEventListener('dblclick', () => {
        document.documentElement.style.removeProperty('--book')
        localStorage.removeItem(widthKey)
    })
    return handle
}

/** No book on this page. */
export function bookHidden() {
    document.body.classList.remove('has-book', 'book-open')
    aside()?.replaceChildren()
}

/** The tree of `series` (`{of, sidebar}`) beside the page, `current` the post shown. */
export function bookShown(series, current) {
    const box = aside()
    if (!box || !series?.sidebar) return bookHidden()
    const book = series.of.id
    if (!opened.has(book)) opened.set(book, new Map())
    const mine = opened.get(book)
    // The way to the post shown: each item above it.
    const way = new Set()
    const find = (items, at) => items.some((v, k) => {
        const key = at ? `${at}.${k}` : `${k}`
        if (v.id === current || find(v.children, key)) {
            way.add(key)
            return true
        }
        return false
    })
    find(series.sidebar, '')

    const list = (items, at) => h('ul', {}, ...items.map((v, k) => {
        const key = at ? `${at}.${k}` : `${k}`
        const kids = v.children?.length || v.more ? v.children : null
        const isOpen = () => mine.get(key) ?? way.has(key)
        const li = h('li', {})
        const fold = async () => {
            mine.set(key, !isOpen())
            if (isOpen() && v.more) {
                v.more = false
                v.children = (await api(`books/${v.id}`, {page: false}).catch(() => null))?.sidebar ?? []
            }
            draw()
        }
        const twisty = kids ? h('button.twisty', {type: 'button', 'aria-label': v.label, onclick: fold}, icon('chevron')) : h('span.twisty')
        const name = v.id
            ? h('a', {href: `/post/${v.id}`, 'aria-current': v.id === current ? 'page' : null, class: v.book ? 'inner-book' : null}, v.label)
            : h('button.group', {type: 'button', onclick: kids ? fold : null}, v.label)
        const draw = () => {
            twisty.setAttribute?.('aria-expanded', String(isOpen()))
            li.replaceChildren(h('div.book-row', {}, twisty, name), kids && isOpen() && v.children.length ? list(v.children, key) : '')
        }
        draw()
        return li
    }))

    box.replaceChildren(
        h('div.book-head', {},
            h('a.book-title', {href: `/post/${book}`, 'aria-current': book === current ? 'page' : null}, series.of.title),
            h('button.icon-button.close-book', {type: 'button', 'data-tip': t('Закрыть'), 'aria-label': t('Закрыть')}, icon('close'))),
        h('nav.book-tree', {}, list(series.sidebar, '')),
        resizer(box))
    document.body.classList.add('has-book')
    box.querySelector('[aria-current="page"]')?.scrollIntoView({block: 'nearest'})
}
