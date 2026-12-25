/**
 * An element: its tag (with `.classes`), its attributes, its children
 * (strings as text: never HTML).
 * @param {string} spec `div.a.b`
 * @param {Record<string, any>} [attrs]
 * @param {...(Node|string|null|undefined|false)} children
 * @returns {HTMLElement}
 */
export function h(spec, attrs = {}, ...children) {
    const [tag, ...classes] = spec.split('.')
    const el = document.createElement(tag || 'div')
    if (classes.length) el.className = classes.join(' ')
    for (const [k, v] of Object.entries(attrs)) {
        if (v === undefined || v === null || v === false) continue
        if (k.startsWith('on')) el.addEventListener(k.slice(2), v)
        else el.setAttribute(k, v === true ? '' : v)
    }
    for (const c of children) if (c || c === 0) el.append(c)
    return el
}

/** The page shown: aborted as another is (main.mjs `show`). */
let leaving = new AbortController()

/** Another page is shown: what the last one was still asking is dropped. */
export function pageLeft() {
    leaving.abort()
    leaving = new AbortController()
}

/** The page's signal, for its own `fetch`es: aborted once it's left. */
export const pageSignal = () => leaving.signal

const never = new Promise(() => {})

/** What's being loaded or sent now, and the line at the window's top that says so. */
let busy = 0, line = null, soon = 0

/**
 * The site's one sign of loading: a thin line along the window's top (as
 * YouTube's) while `work` goes, creeping right, run to the end as it's
 * done. What's on the page stays as it is meanwhile. Work done at once
 * doesn't show it. Gives `work`.
 */
export function loading(work) {
    if (!busy++) {
        soon = setTimeout(() => {
            line?.remove()
            line = h('div.loading-bar', {role: 'progressbar'})
            document.body.append(line)
        }, 150)
    }
    const done = () => {
        if (--busy) return
        clearTimeout(soon)
        const old = line
        line = null
        if (!old) return
        // From where it's got to, to the end.
        old.style.transform = getComputedStyle(old).transform
        old.classList.add('done')
        requestAnimationFrame(() => { old.style.transform = 'none' })
        setTimeout(() => old.remove(), 450)
    }
    work.then(done, done)
    return work
}

/**
 * `fetch`, asked again when the server says too many at once (429: its
 * limit a second, nginx's): after a second, two, four; then as it is.
 */
export async function patient(url, options) {
    for (let wait = 1000; ; wait *= 2) {
        const r = await fetch(url, options)
        if (r.status !== 429 || wait > 4000) return r
        await new Promise(ok => setTimeout(ok, wait))
    }
}

/**
 * JSON from the API; throws its error's text. What a page reads (no
 * `method`) is dropped once another page is shown: its request aborted,
 * its answer never given, so nothing after the `await` runs (no list, no
 * title, no address of a page that's gone). `page: false`: what outlives
 * a page (the chat, the account, a book's tree). What's written (a
 * `method`) always goes through and is answered.
 */
export async function api(path, {page = true, ...options} = {}) {
    const signal = page && !options.method ? leaving.signal : undefined
    // Tags' names in the page's language.
    const headers = {'X-Lang': document.documentElement.lang, ...options.headers}
    let r, v
    const ask = async () => {
        // (What's written is sent once: said at once when it can't be.)
        r = await (options.method ? fetch : patient)(`/api/${path}`, {...options, headers, signal})
        v = await r.json().catch(() => null)
    }
    try {
        // What outlives a page is asked quietly.
        await (page ? loading(ask()) : ask())
    } catch (e) {
        if (!signal?.aborted) throw e
    }
    if (signal?.aborted) return never
    // The error's whole answer with it (a 409's current state …).
    if (!r.ok) throw Object.assign(new Error(v?.error ?? r.statusText), {status: r.status, body: v})
    return v
}

/** The user signed in (null: not), asked once; for a page as `api`: never answered once it's left. */
let mePromise
export async function me({page = true} = {}) {
    const signal = leaving.signal
    const user = await (mePromise ??= api('me', {page: false}).catch(() => null))
    return page && signal.aborted ? never : user
}

/**
 * A list's "More": `load` (the next page; true: there's more) asked when
 * it's clicked or comes into view (the list loads itself as it's
 * scrolled); one at a time; gone when there's no more.
 */
export function moreButton(label, load) {
    const button = h('button.more', {type: 'button'}, ...[label].flat())
    let busy = false
    const next = async () => {
        if (busy || !button.isConnected) return
        busy = true
        button.disabled = true
        try {
            if (!await load()) {
                seen.disconnect()
                button.remove()
            }
        } finally {
            busy = false
            button.disabled = false
        }
        // Still in view (a short page): the next one too.
        const r = button.getBoundingClientRect()
        if (button.isConnected && r.top < innerHeight && r.bottom > 0) next()
    }
    const seen = new IntersectionObserver(es => es.some(e => e.isIntersecting) && next(), {rootMargin: '600px 0px'})
    seen.observe(button)
    button.addEventListener('click', next)
    return button
}
