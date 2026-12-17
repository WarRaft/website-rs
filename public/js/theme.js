// The theme, before the page is drawn (no flash): light, dark or the
// system's (auto), and each theme's background, the colour the rest of
// the page's colours are made of (main.css, OKLCH), and its accent (the
// links': its hue and chroma, the lightness the theme's). Kept in
// localStorage, and with a signed-in user's account (theme-sync.mjs).
(() => {
    const modeKey = 'theme-mode'
    const baseKey = 'theme-base'
    const defaults = {light: '#cccccc', dark: '#18191a', 'accent-light': '#2563eb', 'accent-dark': '#60a5fa'}
    const root = document.documentElement
    const system = matchMedia('(prefers-color-scheme: dark)')

    const read = (key, check, fallback) => {
        try {
            const v = JSON.parse(localStorage.getItem(key))
            return check(v) ? v : fallback
        } catch (_) {
            return fallback
        }
    }
    const isHex = v => typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v)

    /** @type {'light'|'dark'|'auto'} */
    let mode = read(modeKey, v => v === 'light' || v === 'dark', 'auto')
    const base = {...defaults}
    const stored = read(baseKey, v => v && typeof v === 'object', {})
    for (const t in defaults) if (isHex(stored[t])) base[t] = stored[t]

    const listeners = new Set()
    /** Told of the user's own changes (theme-sync.mjs: to the account). */
    const changes = new Set()
    const changed = () => {
        for (const f of changes) f()
    }

    /** @returns {'light'|'dark'} the theme shown */
    const shown = () => mode === 'auto' ? (system.matches ? 'dark' : 'light') : mode

    const apply = () => {
        const t = shown()
        root.classList.toggle('dark', t === 'dark')
        root.classList.toggle('light', t === 'light')
        root.style.setProperty('--base-light', base.light)
        root.style.setProperty('--base-dark', base.dark)
        root.style.setProperty('--accent-light', base['accent-light'])
        root.style.setProperty('--accent-dark', base['accent-dark'])
        // The browser's bar the page's background.
        const meta = document.querySelector('meta[name="theme-color"]')
        if (meta && document.readyState !== 'loading') meta.content = getComputedStyle(root).backgroundColor
        for (const f of listeners) f()
    }

    system.addEventListener('change', () => mode === 'auto' && apply())

    window.Theme = {
        shown,
        /** @returns {'light'|'dark'|'auto'} */
        get mode() {
            return mode
        },
        /** @param {'light'|'dark'|'auto'} m */
        set mode(m) {
            mode = m === 'light' || m === 'dark' ? m : 'auto'
            if (mode === 'auto') localStorage.removeItem(modeKey)
            else localStorage.setItem(modeKey, JSON.stringify(mode))
            apply()
            changed()
        },
        toggle() {
            this.mode = shown() === 'dark' ? 'light' : 'dark'
        },
        /** @param {'light'|'dark'|'accent-light'|'accent-dark'} t */
        base: t => base[t],
        /** @param {'light'|'dark'|'accent-light'|'accent-dark'} t @param {string} hex */
        setBase(t, hex) {
            if (!isHex(hex) || !(t in base)) return
            base[t] = hex
            localStorage.setItem(baseKey, JSON.stringify(base))
            apply()
            changed()
        },
        reset() {
            Object.assign(base, defaults)
            localStorage.removeItem(baseKey)
            apply()
            changed()
        },
        /** @returns the theme as the account keeps it */
        get saved() {
            return {mode, ...base}
        },
        /** The account's theme (`saved`'s form) taken: kept here too, not told back. */
        load(t) {
            if (!t) return
            mode = t.mode === 'light' || t.mode === 'dark' ? t.mode : 'auto'
            for (const k in defaults) if (isHex(t[k])) base[k] = t[k]
            if (mode === 'auto') localStorage.removeItem(modeKey)
            else localStorage.setItem(modeKey, JSON.stringify(mode))
            localStorage.setItem(baseKey, JSON.stringify(base))
            apply()
        },
        /** @param {() => void} f called after each change the user makes; returns its removal */
        onChange: f => {
            changes.add(f)
            return () => changes.delete(f)
        },
        /** @param {() => void} f called after every change; returns its removal */
        listen: f => {
            listeners.add(f)
            return () => listeners.delete(f)
        },
    }

    apply()
    // The bar's colour needs the stylesheet: set again once it's loaded.
    addEventListener('load', apply)
})()
