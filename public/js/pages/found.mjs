// What maps are made of (src/map_files.rs): a map's models and textures
// under its post (`insideOf`), the maps something is in (`inMaps`),
// /model/<key> a model that's in no post, and /found (the right
// `map_files`): all that only maps have, the author still to be found.

import {api, h, me} from '../dom.mjs'
import {t as tr} from '../i18n.mjs'
import {icon} from '../icons.mjs'
import {modelViewer} from '../viewer.mjs'
import {againNote, picking, remakeButton} from '../previews.mjs'
import {post, tile} from './posts.mjs'
import {notFound} from './stub.mjs'

/** An asset as a small tile: to its post, else to its own page; `note` over its corner, an icon's greyed twin in the other. */
export const assetTile = (a, note = null) => h('a.tile', {'data-key': a.kind === 'model' ? a.key : null, href: a.post ? `/post/${a.post.id}` : `/${a.kind}/${a.key}`, 'data-tip': [a.post?.title, a.path ?? a.name].filter(Boolean).join(' · ')},
    h('span.tile-pic', {}, a.picture ? h('img', {src: a.picture, alt: '', loading: 'lazy'}) : icon(a.kind === 'model' ? 'model' : 'image'), a.greyed?.picture ? h('img.tile-greyed', {src: a.greyed.picture, alt: '', loading: 'lazy'}) : null, a.again ? againNote() : null, note),
    h('span.tile-title', {}, a.name))

/** Tiles a page at a time: `ask(offset)` gives `{files, total}`, `of` a tile; `kind`: icons are smaller, models may be picked for their previews. */
export function paged(ask, of, kind) {
    const tiles = h(kind === 'icon' ? 'div.tiles.small.icons' : 'div.tiles.small')
    const more = h('button.more', {type: 'button', hidden: true}, icon('more'), h('span.label', {}, tr('Ещё')))
    const said = h('p.text-muted', {hidden: true})
    let at = 0
    const load = async () => {
        more.disabled = true
        try {
            const v = await ask(at)
            at += v.files.length
            tiles.append(...v.files.map(of))
            more.hidden = !v.files.length || at >= v.total
            more.querySelector('.label').textContent = `${tr('Ещё')} ${v.total - at}`
            said.hidden = !!v.total
            said.textContent = tr('Пока пусто.')
        } catch (e) {
            said.hidden = false
            said.textContent = tr('Не загрузилось: {e}', {e: e.message})
        }
        more.disabled = false
    }
    more.addEventListener('click', load)
    return {load, tiles, element: h('div', {}, kind === 'model' ? picking(tiles) : null, tiles, said, more)}
}

/** The maps something is in, as tiles (none: nothing). */
export const inMaps = maps => maps?.length ? h('section.asset-links', {}, h('h3.text-muted', {}, tr('В картах')), h('div.tiles.small', {}, ...maps.map(m => tile(m)))) : null

/** A map's models, textures and icons, folded under its post: asked for when opened. */
export function insideOf(p) {
    if (p.answers?.length || !p.tags.some(t => t.id === 'map')) return null
    const box = h('section.map-inside')
    api(`maps/${p.id}/files`).then(v => {
        if (v.state !== 'read') return
        for (const [kind, title, n] of [['model', 'Модели карты ({n})', v.models], ['texture', 'Текстуры карты ({n})', v.textures], ['icon', 'Иконки карты ({n})', v.icons]]) {
            if (!n) continue
            const list = paged(at => api(`maps/${p.id}/files?kind=${kind}&offset=${at}`), a => assetTile(a), kind)
            const fold = h('details.asset-links', {}, h('summary.text-muted', {}, tr(title, {n})), list.element)
            fold.addEventListener('toggle', () => fold.open && list.load(), {once: true})
            box.append(fold)
        }
    }).catch(() => {})
    return box
}

/** Its author not known: said so; a post made of it by who has the right. */
export function unknown(x) {
    const said = h('span.text-muted')
    const make = x.take ? h('button.button', {type: 'button', onclick: async () => {
        make.disabled = true
        try {
            const v = await api(`found/${x.key}/take`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: '{}'})
            history.pushState(null, '', `/new?${new URLSearchParams({kind: v.kind, title: v.name.replace(/\.[^.]+$/, ''), files: v.files.join(',')})}`)
            dispatchEvent(new PopStateEvent('popstate'))
        } catch (e) {
            said.textContent = tr('Не получилось: {e}', {e: e.message})
            make.disabled = false
        }
    }}, icon('plus'), h('span.label', {}, tr('Создать пост'))) : null
    return h('div.file-unknown', {},
        h('p.text-muted', {}, tr('Найдено в карте, автор пока не известен: можно посмотреть, скачать нельзя.')),
        make ? h('div.row', {}, make, said) : null)
}

/** /model/<key>: a model that's in no post; one in a post: its post is shown. */
export async function model(main, key) {
    let x
    try {
        x = await api(`models/${key}`)
    } catch (_) {
        return notFound(main)
    }
    if (!main.isConnected) return
    if (x.own) {
        history.replaceState(history.state, '', `/post/${x.own}`)
        return post(main, x.own)
    }
    document.title = `${x.name} · WarRaft`
    main.append(h('article.post.block', {},
        h('div.post-head', {}, h('h1', {}, x.name)),
        h('div.meta.text-muted', {}, tr('Модель')),
        x.closed ? h('p.text-muted', {}, tr('Доступ к файлам закрыт: модель не показывается.')) : h('div.model-card', {}, modelViewer(x.key, x.preview)),
        x.closed ? null : remakeButton(x.key),
        x.paths.length ? h('p.text-muted.texture-paths', {}, ...x.paths.map(p => h('code', {}, p))) : null,
        x.only ? unknown(x) : null,
        inMaps(x.maps),
        x.alike.length ? h('section.alike', {}, h('h3.text-muted', {}, tr('Похожие')), h('div.tiles', {}, ...x.alike.map(q => tile(q, h('span.tile-note', {'data-tip': tr('Насколько совпадают части модели, больше всего — геометрия')}, `${Math.round(q.score * 100)}%`))))) : null))
}

/** /found: what only maps have, those in the most maps first. */
export async function found(main) {
    document.title = `${tr('Найдено в картах')} · WarRaft`
    main.append(h('h1', {}, tr('Найдено в картах')))
    if (!(await me())?.rights?.includes('map_files')) return main.append(h('p.text-muted', {}, tr('Здесь ничего нет для вас.')))
    const about = h('p.text-muted', {}, tr('Модели, текстуры и иконки, которые есть в картах, но ни в одном посте: их автора ещё нужно найти.'))
    const box = h('div')
    const tabs = h('div.row.found-tabs')
    main.append(about, tabs, box)
    const asked = () => {
        const k = new URLSearchParams(location.search).get('kind')
        return ['texture', 'icon'].includes(k) ? k : 'model'
    }
    const show = async () => {
        const kind = asked()
        const list = paged(async at => {
            const v = await api(`found?kind=${kind}&offset=${at}`)
            const tab = (k, label, n) => h('button.small', {type: 'button', 'aria-pressed': String(k === kind), onclick: () => {
                history.replaceState(history.state, '', k === 'model' ? '/found' : `/found?kind=${k}`)
                show()
            }}, tr(label, {n}))
            tabs.replaceChildren(tab('model', 'Модели ({n})', v.models), tab('texture', 'Текстуры ({n})', v.textures), tab('icon', 'Иконки ({n})', v.icons),
                h('span.text-muted', {}, [tr('карт: {n}', {n: v.maps}), v.waiting ? tr('ждут чтения: {n}', {n: v.waiting}) : '', v.failed ? tr('не прочитаны: {n}', {n: v.failed}) : ''].filter(Boolean).join(' · ')))
            return v
        }, a => assetTile(a, a.maps > 1 ? h('span.tile-note', {'data-tip': tr('в скольких картах')}, String(a.maps)) : null), kind)
        box.replaceChildren(list.element)
        await list.load()
    }
    await show()
}
