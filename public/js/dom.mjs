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

/** JSON from the API; throws its error's text. */
export async function api(path, options = {}) {
    // Tags' names in the page's language.
    const headers = {'X-Lang': document.documentElement.lang, ...options.headers}
    const r = await fetch(`/api/${path}`, {...options, headers})
    const v = await r.json().catch(() => null)
    // The error's whole answer with it (a 409's current state …).
    if (!r.ok) throw Object.assign(new Error(v?.error ?? r.statusText), {status: r.status, body: v})
    return v
}

/** The user signed in (null: not), asked once. */
let mePromise
export const me = () => mePromise ??= api('me').catch(() => null)
