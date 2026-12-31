// The theme, before the page is drawn (no flash): light, dark or the
// system's (auto), and each theme's background, the colour the rest of
// the page's colours are made of (main.css, OKLCH), and its accent (the
// links': its hue and chroma, the lightness the theme's). Or a scheme's
// palette, its colours shown as they are (the launcher's: the system
// theme it's in; main.css `.palette`), till that scheme's background or
// accent is picked here. Kept in localStorage, and with a signed-in
// user's account (theme-sync.mjs).
(() => {
    const modeKey = 'theme-mode'
    const baseKey = 'theme-base'
    const paletteKey = 'theme-palette'
    /** A palette's colours (auth.rs `PALETTE`). */
    const PALETTE = ['background', 'block', 'text', 'link', 'border']
    const defaults = {light: '#cccccc', dark: '#18191a', 'accent-light': '#2563eb', 'accent-dark': '#60a5fa'}
    const root = document.documentElement
    // The page over all its room (main.mjs's button), before it's drawn too.
    root.classList.toggle('wide-page', localStorage.getItem('page-wide') === '1')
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
    const isPalette = p => !!p && typeof p === 'object' && PALETTE.every(k => isHex(p[k]))
    /** Each scheme's palette, or none. */
    const palettes = {light: null, dark: null}
    const storedPalettes = read(paletteKey, v => v && typeof v === 'object', {})
    for (const s in palettes) if (isPalette(storedPalettes[s])) palettes[s] = storedPalettes[s]
    const keepPalettes = () => {
        if (palettes.light || palettes.dark) localStorage.setItem(paletteKey, JSON.stringify(palettes))
        else localStorage.removeItem(paletteKey)
    }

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
        const p = palettes[t]
        root.classList.toggle('palette', !!p)
        for (const k of PALETTE) {
            if (p) root.style.setProperty(`--palette-${k}`, p[k])
            else root.style.removeProperty(`--palette-${k}`)
        }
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
            // Picked here: the scheme's own colours, not a palette's.
            palettes[t.replace('accent-', '')] = null
            keepPalettes()
            apply()
            changed()
        },
        reset() {
            Object.assign(base, defaults)
            localStorage.removeItem(baseKey)
            palettes.light = palettes.dark = null
            keepPalettes()
            apply()
            changed()
        },
        /** @returns the theme as the account keeps it */
        get saved() {
            const t = {mode, ...base}
            for (const s in palettes) if (palettes[s]) t[`palette-${s}`] = palettes[s]
            return t
        },
        /** @param {'light'|'dark'} s @returns the scheme's palette, or null */
        palette: s => palettes[s],
        /** @param {'light'|'dark'} s the scheme's palette dropped: its colours made of its background and accent again */
        dropPalette(s) {
            if (!palettes[s]) return
            palettes[s] = null
            keepPalettes()
            apply()
            changed()
        },
        /** The account's theme (`saved`'s form) taken: kept here too, not told back. */
        load(t) {
            if (!t) return
            mode = t.mode === 'light' || t.mode === 'dark' ? t.mode : 'auto'
            for (const k in defaults) if (isHex(t[k])) base[k] = t[k]
            for (const s in palettes) palettes[s] = isPalette(t[`palette-${s}`]) ? t[`palette-${s}`] : null
            keepPalettes()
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
