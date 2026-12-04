/**
 * Diagrams: a ```mermaid code block drawn by Mermaid (vendor/mermaid.min.js,
 * MIT, mermaid.LICENSE; GitHub and Writerside draw the same blocks), its
 * script loaded the first time a page has one. Its text the source; its
 * colours the theme's, drawn again when the theme changes. Labels as
 * text only (Mermaid's `strict`: no HTML, no clicks).
 */

let loading = null

function mermaid() {
    loading ??= new Promise((ok, fail) => {
        const s = document.createElement('script')
        s.src = new URL('./vendor/mermaid.min.js', import.meta.url).href
        s.onload = () => ok(globalThis.mermaid)
        s.onerror = () => {
            loading = null
            fail(new Error('mermaid.min.js'))
        }
        document.head.append(s)
    })
    return loading
}

/** A CSS colour (a variable's: `oklch(from …)` too) as `#rrggbb`: Mermaid reads no oklch. */
function hex(css) {
    const probe = document.createElement('i')
    probe.style.color = css
    document.body.append(probe)
    const computed = getComputedStyle(probe).color
    probe.remove()
    const c = document.createElement('canvas').getContext('2d', {willReadFrequently: true})
    c.fillStyle = computed
    c.fillRect(0, 0, 1, 1)
    const [r, g, b] = c.getImageData(0, 0, 1, 1).data
    return '#' + [r, g, b].map(x => x.toString(16).padStart(2, '0')).join('')
}

function theme() {
    const v = name => hex(`var(--${name})`)
    const text = v('color')
    const block = v('blockBackground')
    const node = hex('color-mix(in oklch, var(--link) 14%, var(--blockBackground))')
    const line = v('muted')
    return {
        darkMode: document.documentElement.classList.contains('dark') || (!document.documentElement.classList.contains('light') && matchMedia('(prefers-color-scheme: dark)').matches),
        background: block,
        fontFamily: getComputedStyle(document.body).fontFamily,
        fontSize: '14px',
        primaryColor: node,
        primaryTextColor: text,
        primaryBorderColor: v('link'),
        secondaryColor: hex('color-mix(in oklch, var(--muted) 18%, var(--blockBackground))'),
        tertiaryColor: block,
        lineColor: line,
        textColor: text,
        mainBkg: node,
        nodeBorder: v('link'),
        clusterBkg: hex('color-mix(in oklch, var(--muted) 10%, var(--blockBackground))'),
        clusterBorder: line,
        edgeLabelBackground: block,
        noteBkgColor: hex('color-mix(in oklch, var(--muted) 18%, var(--blockBackground))'),
        noteTextColor: text,
        actorBkg: node,
        actorBorder: v('link'),
        actorTextColor: text,
        signalColor: text,
        signalTextColor: text,
    }
}

let count = 0

async function draw(el) {
    const m = await mermaid()
    m.initialize({startOnLoad: false, securityLevel: 'strict', theme: 'base', themeVariables: theme()})
    const {svg} = await m.render(`diagram-${++count}`, el.dataset.source)
    el.innerHTML = svg
    el.classList.remove('broken')
}

/** A diagram's element: its source shown till it's drawn (or if it can't be). */
export function diagram(source) {
    const el = document.createElement('div')
    el.className = 'diagram'
    el.dataset.source = source
    const pre = document.createElement('pre')
    pre.textContent = source
    el.append(pre)
    draw(el).catch(e => {
        el.classList.add('broken')
        el.dataset.tip = String(e?.message ?? e).split('\n')[0]
    })
    return el
}

// The theme changed (its class or colours on <html>, or the system's): drawn again.
const redraw = () => {
    if (!loading) return
    for (const el of document.querySelectorAll('.diagram:not(.broken)')) draw(el).catch(() => {})
}
new MutationObserver(redraw).observe(document.documentElement, {attributes: true, attributeFilter: ['class', 'style']})
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', redraw)
