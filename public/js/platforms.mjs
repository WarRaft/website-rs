// What a text says of one platform alone (`> [!JVM]`, `> [!UJAPI]`,
// `> [!REFORGED]`): read as the text around it, a thin line and the
// platform's name beside it, folded and unfolded by that name. A post
// having some has their switches above its text (`platformBar`): a
// platform switched off has its parts folded to their names, in every
// post (kept in this browser).
import {t} from './i18n.mjs'

/** The platforms, their names. */
export const PLATFORMS = {jvm: 'jvm', ujapi: 'UjAPI', reforged: 'Reforged'}

const KEY = 'platforms-off'
const off = () => new Set((localStorage.getItem(KEY) ?? '').split(',').filter(k => PLATFORMS[k]))

/** A part of one platform: `box` what's drawn of it (its title first, if it has one). */
export function platformPart(box, kind) {
    const el = document.createElement('details')
    el.className = `platform platform-${kind}`
    el.dataset.platform = kind
    el.open = !off().has(kind)
    const head = document.createElement('summary')
    const name = document.createElement('span')
    name.className = 'platform-name'
    name.textContent = PLATFORMS[kind]
    head.append(name)
    const title = box.firstElementChild?.classList.contains('platform-title') ? box.firstElementChild : null
    if (title?.textContent.trim()) head.append(' ', ...title.childNodes)
    title?.remove()
    el.append(head, ...box.childNodes)
    return el
}

/** The switches of the platforms `text` (drawn) has parts of, each with how many; none: null. */
export function platformBar(text) {
    const parts = [...text.querySelectorAll('details.platform')]
    if (!parts.length) return null
    const bar = document.createElement('div')
    bar.className = 'platform-bar'
    bar.setAttribute('role', 'group')
    bar.setAttribute('aria-label', t('Платформы'))
    for (const [kind, name] of Object.entries(PLATFORMS)) {
        const its = parts.filter(p => p.dataset.platform === kind)
        if (!its.length) continue
        const b = document.createElement('button')
        b.type = 'button'
        b.className = `platform-switch platform-${kind}`
        const count = document.createElement('span')
        count.className = 'chip-count'
        count.textContent = its.length
        b.append(name, count)
        const said = () => {
            const on = !off().has(kind)
            b.setAttribute('aria-pressed', String(on))
            b.dataset.tip = on ? t('Свернуть всё о {name}', {name}) : t('Развернуть всё о {name}', {name})
        }
        b.addEventListener('click', () => {
            const s = off()
            if (!s.delete(kind)) s.add(kind)
            localStorage.setItem(KEY, [...s].join(','))
            for (const p of its) p.open = !s.has(kind)
            said()
        })
        said()
        bar.append(b)
    }
    return bar
}
