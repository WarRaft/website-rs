// The head of each page of the menu, the same on all: its title, a
// search box, chips (what narrows it: those in filled, those left out
// struck through, each taken back by its ×; the others offered with how
// many they'd leave: clicked, in; its −, out). What's chosen is kept in
// the address (`?q=&tags=a,b&not=c`) and in this browser for that page
// (localStorage, not the profile): opened bare, a page shows what was
// left there; a link with its own shows what it says (and is kept).
import {h} from './dom.mjs'
import {icon} from './icons.mjs'
import {t} from './i18n.mjs'

/** The menu's pages: each opened again as it was left. */
const KEPT = new Set(['/', '/games', '/maps', '/models', '/textures', '/tags', '/authors', '/users', '/declarations'])
const key = path => `list:${path}`

/** The page's address kept (what's chosen on it), if it's one of the menu's. */
export function remember() {
    if (!KEPT.has(location.pathname)) return
    if (location.search) localStorage.setItem(key(location.pathname), location.search)
    else localStorage.removeItem(key(location.pathname))
}

/** Opened bare: what was chosen there last (main.mjs, before the page reads its address). */
export function recall() {
    if (location.search || !KEPT.has(location.pathname)) return
    const s = localStorage.getItem(key(location.pathname))
    if (s) history.replaceState(history.state, '', location.pathname + s)
}

/**
 * Chips: `on` and `off` chosen (`{id, name}`), `offered` (`{id, name,
 * count}`; `out: false`: none left out, only in), `change({on, off})`.
 */
export function chips({on = [], off = [], offered = [], out = true}, change) {
    return h('div.chips', {},
        ...on.map(x => h('button.chip.chosen', {type: 'button', 'data-tip': t('Убрать'), onclick: () => change({on: on.filter(y => y !== x), off})}, x.name, icon('close'))),
        ...off.map(x => h('button.chip.excluded', {type: 'button', 'data-tip': t('Показывать снова'), onclick: () => change({on, off: off.filter(y => y !== x)})}, h('s', {}, x.name), icon('close'))),
        ...offered.filter(x => !on.some(y => y.id === x.id) && !off.some(y => y.id === x.id)).map(x => h('span.chip.offered', {},
            h('button.chip-in', {type: 'button', onclick: () => change({on: [...on, x], off})}, x.name, x.count != null ? h('span.chip-count', {}, String(x.count)) : null),
            out ? h('button.chip-out', {type: 'button', 'data-tip': t('Исключить'), 'aria-label': t('Исключить {tag}', {tag: x.name}), onclick: () => change({on, off: [...off, x]})}, '−') : null)))
}

/**
 * A page's head: `title`, `about` (its info's tip), a search box
 * (`placeholder`; none: no box), chips (`names(ids)` → `[{id, name}]`
 * the chosen ones named; `offer(state)` → the offered, or none), `extra`
 * (the page's own controls, beside the box), then `show(state)` the
 * list drawn again (`{q, on, off}`), each time something's chosen.
 * `path(on)`: a page whose tags are its path (/t/a+b), not `?tags=`.
 * The state's keys in the address: `keys` (`{tags, not}` by default).
 */
export async function listHead(main, {title, about, placeholder, names, offer, extra, show, path, start, out = true, keys = {tags: 'tags', not: 'not'}}) {
    const a = new URLSearchParams(location.search)
    const ids = k => (a.get(k) ?? '').split(',').filter(Boolean)
    let state = {
        q: a.get('q') ?? '',
        on: names ? await names(start ?? ids(keys.tags)) : [],
        off: names ? await names(ids(keys.not)) : [],
    }
    const head = h('h1', {}, title)
    const input = placeholder ? h('input.list-search', {type: 'search', placeholder, 'aria-label': placeholder, value: state.q}) : null
    const box = h('div.list-chips')
    main.append(h('div.list-head', {},
        h('div.list-title', {}, head, about ? h('span.list-about', {'data-tip': about, 'aria-label': about, tabindex: 0}, icon('info')) : null),
        input || extra ? h('div.list-bar', {}, input ? h('label.list-search-box', {}, icon('search'), input) : null, extra ?? null) : null,
        box))
    let asked = 0
    const draw = async () => {
        const n = ++asked
        const s = new URLSearchParams(location.search)
        const set = (k, v) => v ? s.set(k, v) : s.delete(k)
        set('q', state.q.trim())
        if (!path) set(keys.tags, state.on.map(x => x.id).join(','))
        set(keys.not, state.off.map(x => x.id).join(','))
        const base = path ? path(state.on) : location.pathname
        history.replaceState(history.state, '', s.size ? `${base}?${s}` : base)
        remember()
        const shown = show(state, head)
        if (offer) {
            const offered = await offer(state)
            if (n !== asked) return
            box.replaceChildren(state.on.length || state.off.length || offered?.length ? chips({...state, offered: offered ?? [], out}, next => {
                state = {...state, ...next}
                draw()
            }) : '')
        }
        await shown
    }
    let timer
    input?.addEventListener('input', () => {
        clearTimeout(timer)
        timer = setTimeout(() => {
            // (The page left meanwhile.)
            if (!input.isConnected) return
            state = {...state, q: input.value}
            draw()
        }, 250)
    })
    await draw()
    return {redraw: draw, state: () => state}
}
