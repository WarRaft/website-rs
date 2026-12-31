// /texture/<key>: a texture that came with a model, on a page of its own
// as if it were posted (src/texture.rs): its picture, the paths it's asked
// for by, its file, the models wearing it, what can stand for it, those
// like it. One posted by itself: its post is shown.

import {api, h} from '../dom.mjs'
import {t as tr} from '../i18n.mjs'
import {icon} from '../icons.mjs'
import {size} from './files.mjs'
import {credits, fileCard, post, replacing, tile, usedBy} from './posts.mjs'
import {notFound} from './stub.mjs'
import {assetTile, inMaps, unknown} from './found.mjs'

export async function texture(main, key) {
    let x
    try {
        x = await api(`textures/${key}`)
    } catch (_) {
        return notFound(main)
    }
    if (!main.isConnected) return
    if (x.own) {
        history.replaceState(history.state, '', `/post/${x.own}`)
        return post(main, x.own)
    }
    document.title = `${x.name} · WarRaft`
    // Those it came with that aren't among its models already.
    const others = x.posts.filter(p => !x.used_by.some(m => m.id === p.id))
    const section = (title, ...body) => h('section.asset-links', {}, h('h3.text-muted', {}, title), ...body)
    main.append(h('article.post.block', {},
        h('div.post-head', {}, h('h1', {}, x.name)),
        h('div.meta.text-muted', {}, tr('Текстура'), x.width ? ` · ${x.width}×${x.height}` : '', x.credits.length ? h('span', {}, ' · ', ...credits(x)) : ''),
        x.picture ? h('div.map-pictures', {}, h('figure.map-picture', {}, h('a', {href: x.picture, target: '_blank'}, h('img', {src: x.picture, alt: x.name, width: 256, height: 256})))) : null,
        x.paths.length ? h('p.text-muted.texture-paths', {}, ...x.paths.map(p => h('code', {}, p))) : null,
        h('div.files', {}, x.file
            ? fileCard(x.file.name, [size(x.file.size)], x.file.url)
            : x.closed ? fileCard(x.name, [tr('доступ закрыт')]) : x.game ? fileCard(x.name, [tr('файл игры — только просмотр')]) : x.only ? unknown(x) : null),
        x.used_by.length || !x.maps.length ? usedBy(x) : null,
        x.worn_in.length ? section(tr(x.used_by.length ? 'Модели из карт' : 'Где используется'), h('div.tiles.small', {}, ...x.worn_in.map(a => assetTile(a)))) : null,
        x.greyed.length ? section(tr('Неактивная иконка'), h('div.tiles.small.icons', {}, ...x.greyed.map(a => assetTile(a)))) : null,
        x.icon_of.length ? section(tr('Неактивный вид иконки'), h('div.tiles.small.icons', {}, ...x.icon_of.map(a => assetTile(a)))) : null,
        inMaps(x.maps),
        ...replacing(x),
        others.length ? section(tr('Посты с этой текстурой'), h('div.tiles.small', {}, ...others.map(p => tile(p)))) : null,
        x.alike.length ? section(tr('Похожие'), h('div.tiles.small', {}, ...x.alike.map(a => h('a.tile', {href: `/texture/${a.key}`},
            h('span.tile-pic', {}, a.picture ? h('img', {src: a.picture, alt: '', loading: 'lazy'}) : icon('image')),
            h('span.tile-title', {}, a.name ?? '…'))))) : null))
}
