// /previews (the right `previews`; in the menu): the queue of models'
// previews (src/previews.rs `queue`): those that wait, in their order,
// and those that couldn't be made, each with why; all portraits, or those
// made before a day, marked to be made again.

import {api, h, me} from '../dom.mjs'
import {t as tr} from '../i18n.mjs'
import {icon} from '../icons.mjs'
import {confirmUnder} from '../confirm.mjs'
import {picking} from '../previews.mjs'
import {assetTile, paged} from './found.mjs'

export async function previewsPage(main) {
    document.title = `${tr('Превью моделей')} · WarRaft`
    main.append(h('h1', {}, tr('Превью моделей')))
    if (!(await me())?.rights?.includes('previews')) return main.append(h('p.text-muted', {}, tr('Здесь ничего нет для вас.')))
    const tabs = h('div.row.found-tabs')
    const box = h('div')
    const said = h('p.text-muted', {hidden: true})
    const say = text => {
        said.hidden = false
        said.textContent = text
    }
    const post = async path => {
        const v = await api(`previews/${path}`, {method: 'POST'})
        await show()
        return v
    }
    const asking = (name, label, question, path) => {
        const b = h('button.small', {type: 'button', onclick: () => {
            const p = path()
            if (p) confirmUnder(b.closest('.row'), {question: tr(question), details: [tr('Старые превью видны, пока не придут новые.')], button: {icon: name, label: tr('Поставить в очередь')}, action: async () => say(tr('В очереди на превью: {n}', {n: (await post(p)).marked}))})
        }}, icon(name), h('span.label', {}, tr(label)))
        return b
    }
    const day = h('input', {type: 'date', 'aria-label': tr('Дата'), max: new Date().toISOString().slice(0, 10)})
    const before = () => day.value ? `redo?before=${new Date(`${day.value}T00:00:00`).getTime()}` : (day.focus(), null)
    main.append(
        h('p.text-muted', {}, tr('Рисует их VS Code командой «WarRaft: Make model previews», сверху вниз. Модели, нарисованные старой версией расширения, встают в очередь сами.')),
        h('div.row.found-tabs', {},
            asking('undo', 'Переделать все портреты', 'Переделать превью всех портретов?', () => 'redo?portraits=1'),
            asking('history', 'Переделать сделанные раньше', 'Переделать превью, сделанные до этой даты?', before), day),
        said, tabs, box)
    const asked = () => new URLSearchParams(location.search).get('state') === 'failed' ? 'failed' : 'waiting'
    const show = async () => {
        const state = asked()
        const tab = (s, label, n) => h('button.small', {type: 'button', 'aria-pressed': String(s === state), onclick: () => {
            history.replaceState(history.state, '', s === 'failed' ? '/previews?state=failed' : '/previews')
            show()
        }}, tr(label, {n}))
        const list = paged(async at => {
            const v = await api(`previews/queue?state=${state}&offset=${at}`)
            tabs.replaceChildren(...[tab('waiting', 'Ждут ({n})', v.waiting), tab('failed', 'Не получились ({n})', v.failed),
                state === 'failed' && v.failed ? h('button.small', {type: 'button', onclick: async e => {
                    e.currentTarget.disabled = true
                    try {
                        say(tr('В очереди на превью: {n}', {n: (await post('again')).again}))
                    } catch (err) {
                        say(tr('Не получилось: {e}', {e: err.message}))
                    }
                }}, icon('undo'), h('span.label', {}, tr('Повторить все'))) : null,
                h('span.text-muted', {}, tr('готовы: {n}', {n: v.made}))].filter(Boolean))
            return v
        }, a => {
            // (Everything here waits: only what's being drawn is said.)
            const tile = assetTile({...a, again: false}, a.taken ? h('span.tile-note', {}, tr('рисуется')) : null)
            if (a.failed) tile.append(h('span.tile-why.text-muted', {'data-tip': a.failed}, a.failed))
            return tile
        })
        box.replaceChildren(picking(list.tiles, {off: state === 'waiting', done: show}), list.element)
        await list.load()
    }
    await show()
}
