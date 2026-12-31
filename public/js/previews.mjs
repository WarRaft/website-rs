// Models' previews to be made again (src/previews.rs), marked by who has
// the right `previews`: one model's by a button, tiles' picked together.
// They're drawn by VS Code's "WarRaft: Make model previews", the old one
// shown till the new comes.

import {api, h, me} from './dom.mjs'
import {t as tr} from './i18n.mjs'
import {icon} from './icons.mjs'

/** Whether who looks may mark them. */
export const mayRemake = async () => !!(await me())?.rights?.includes('previews')

/** The models `keys` marked to be made again (`off`: not after all): how many. */
export const remake = async (keys, off = false) => {
    let marked = 0
    // (The site takes 500 at once.)
    for (let i = 0; i < keys.length; i += 500) marked += (await api('previews/redo', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({keys: keys.slice(i, i + 500), off})})).marked
    return marked
}

/** A model's own button, or that it waits; nothing for who hasn't the right. */
export function remakeButton(key) {
    const box = h('div.row.remake', {hidden: true})
    const waits = () => box.replaceChildren(h('a.text-muted', {href: '/previews'}, tr('Превью в очереди')))
    const draw = async () => {
        if (!await mayRemake()) return
        const s = await api(`previews/state/${key}`, {page: false})
        box.hidden = false
        if (s.waiting) return waits()
        const said = h('span.text-muted', {}, s.failed ? tr('Превью не получилось: {e}', {e: s.failed}) : '')
        const go = h('button.small', {type: 'button', onclick: async () => {
            go.disabled = true
            try {
                await remake([key])
                waits()
            } catch (e) {
                said.textContent = tr('Не получилось: {e}', {e: e.message})
                go.disabled = false
            }
        }}, icon('undo'), h('span.label', {}, tr('Переделать превью')))
        box.replaceChildren(go, said)
    }
    draw().catch(() => {})
    return box
}

/**
 * Tiles of models (`tiles`: each with its `data-key`) picked together:
 * the line over them, shown to who may. While picking, a tile pressed is
 * picked, not followed. `off`: they may be taken out of the queue too;
 * `done` after either (none: the tiles say it themselves).
 */
export function picking(tiles, {off = false, done} = {}) {
    const line = h('div.row.remake', {hidden: true})
    const said = h('span.text-muted')
    let on = false
    const picked = () => [...tiles.querySelectorAll('.tile.picked')]
    const act = (name, label, isOff) => h('button.small', {type: 'button', disabled: true, onclick: async e => {
        const list = picked()
        e.currentTarget.disabled = true
        try {
            await remake(list.map(t => t.dataset.key), isOff)
            if (!done) for (const t of list) t.querySelector('.tile-pic').append(...t.querySelector('.tile-again') ? [] : [againNote()])
            stop()
            said.textContent = tr(isOff ? 'Убрано из очереди: {n}' : 'В очереди на превью: {n}', {n: list.length})
            await done?.()
        } catch (err) {
            said.textContent = tr('Не получилось: {e}', {e: err.message})
            count()
        }
    }}, icon(name), h('span.label', {}, tr(label)))
    const go = act('undo', 'Переделать превью', false)
    const out = off ? act('close', 'Убрать из очереди', true) : null
    const all = h('button.small', {type: 'button', onclick: () => {
        const list = [...tiles.querySelectorAll('.tile[data-key]')]
        const every = list.every(t => t.classList.contains('picked'))
        for (const t of list) t.classList.toggle('picked', !every)
        count()
    }}, icon('check'), h('span.label', {}, tr('Все показанные')))
    const count = () => {
        const n = picked().length
        said.textContent = tr('Выбрано: {n}', {n})
        for (const b of [go, out]) if (b) b.disabled = !n
    }
    const start = h('button.small', {type: 'button', onclick: () => {
        on = true
        tiles.classList.add('picking')
        line.replaceChildren(...[go, out, all, cancel, said].filter(Boolean))
        count()
    }}, icon('check'), h('span.label', {}, tr('Выбрать')))
    const stop = () => {
        on = false
        tiles.classList.remove('picking')
        for (const t of picked()) t.classList.remove('picked')
        said.textContent = ''
        line.replaceChildren(start, said)
    }
    const cancel = h('button.small', {type: 'button', onclick: stop}, icon('close'), h('span.label', {}, tr('Отмена')))
    tiles.addEventListener('click', e => {
        const t = on && e.target.closest('.tile[data-key]')
        if (!t) return
        e.preventDefault()
        e.stopPropagation()
        t.classList.toggle('picked')
        count()
    })
    stop()
    mayRemake().then(may => (line.hidden = !may)).catch(() => {})
    return line
}

/** Over a tile: its preview waits to be made again. */
export const againNote = () => h('span.tile-again', {'data-tip': tr('Превью в очереди')}, icon('undo'))
