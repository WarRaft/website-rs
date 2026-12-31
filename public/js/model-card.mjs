// A model's card in its post (README "Asset store", "Elements"): the
// model or its portrait in the viewer, under it the looks whole, folded
// (its own elements, the skins of others' posts: a post's element of this
// model, a texture that `<replaces>` one of its), then the textures,
// picked one by one. What's shown is in the address (`?look=`, the
// viewer's `?skin=`); a look put together by hand may be made a post.

import {h} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'
import {modelViewer, skins, keepSkins} from './viewer.mjs'
import {remakeButton} from './previews.mjs'

/** The same textures replaced by the same. */
const same = (map, swaps) => map.size === swaps.length && swaps.every(([a, b]) => map.get(a) === b)

/**
 * The looks of the post's model, its own first, then other posts' models
 * it shows with them (`<elements>`): each `{id, name, author,
 * picture, model, portrait, worn, swaps}`. `worn` what the viewer is
 * asked for; `swaps` textures replaced over the first own one's.
 */
function looksOf(p) {
    const own = (p.elements ?? []).map((b, n) => ({...b, n})).filter(b => b.model).map(b => ({
        id: String(b.n), name: b.name ?? p.title ?? '…', picture: b.icon_picture ?? b.preview, icon: b.icon_picture, model: b.model, portrait: b.portrait, worn: `post=${p.id}&n=${b.n}`, swaps: [], textures: [...b.textures ?? [], ...b.portrait_textures ?? []],
    }))
    // Other posts' (`<elements>`): theirs, each with whose it is.
    const added = (p.others ?? []).map(b => ({
        id: `${b.post}.${b.n}`, post: b.post, name: b.name ?? b.title ?? '…', author: b.author, picture: b.icon_picture ?? b.preview, still: b.preview, icon: b.icon_picture, model: b.model, portrait: b.portrait, worn: `post=${b.post}&n=${b.n}`, swaps: [], closed: b.closed,
    }))
    if (!own.length) {
        const f = p.files?.find(f => f.asset && /\.(mdx|mdl)$/i.test(f.name))
        if (!f) return added
        own.push({id: '0', name: p.title ?? f.name, model: f.asset, worn: `file=${f.id}`, swaps: [], textures: p.textures ?? []})
    }
    const first = own[0]
    if (!first.picture) first.picture = p.preview?.url
    const others = (p.looks ?? []).filter(l => !added.some(a => a.id === `${l.post}.${l.n}`)).map(l => {
        const base = own.find(o => o.model === l.model) ?? first
        const says = {id: `${l.post}.${l.n}`, post: l.post, name: l.name ?? '…', author: l.author, picture: l.picture}
        return l.swaps
            ? {...base, ...says, swaps: l.swaps}
            : {...says, model: l.model, portrait: l.portrait, worn: `post=${l.post}&n=${l.n}`, swaps: []}
    })
    const textures = new Map()
    for (const o of own)
        for (const t of o.textures)
            for (const v of t.variants ?? []) textures.set(`${t.key}~${v.key}`, {...o, id: v.id, post: v.id, name: v.title || '…', picture: v.picture, swaps: [[t.key, v.key]]})
    return [...own, ...added, ...others, ...textures.values()]
}

/** The card of the post `p`'s model; null: it has none. */
export function modelCard(p) {
    const looks = looksOf(p)
    if (!looks.length) return null
    // Said by the address: which dressing is worn (an own one or another
    // post's whole); the textures replaced are the viewer's.
    const whole = looks.filter(l => !l.swaps.length)
    const q = new URLSearchParams(location.search)
    let worn = whole.find(l => l.id === q.get('look')) ?? whole[0]
    let portrait = q.get('part') === 'portrait'
    const keep = () => {
        const u = new URL(location.href)
        const set = (k, v) => v ? u.searchParams.set(k, v) : u.searchParams.delete(k)
        set('look', worn === whole[0] ? '' : worn.id)
        set('part', portrait ? 'portrait' : '')
        history.replaceState(history.state, '', u)
    }
    const place = h('div')
    // Its files' access closed (src/closed.rs): not drawn, its preview only.
    const shut = new Set((p.files ?? []).filter(f => f.closed && f.asset).map(f => f.asset))
    const tiles = h('div.tiles.small')
    const made = h('div.buttons.look-made')
    // Folded, till opened by hand: then so on every post (kept).
    const fold = looks.length > 1 ? h('details.asset-links.looks', localStorage.getItem('looks-open') ? {open: true} : {}, h('summary.text-muted', {}, tr('Образы ({n})', {n: looks.length})), tiles) : null
    fold?.addEventListener('toggle', () => fold.open ? localStorage.setItem('looks-open', '1') : localStorage.removeItem('looks-open'))
    // (What can be made of a look is at the end of the fold's own line:
    // the tiles don't move from under the pointer as they're tried.)
    // The model's shown now (its portrait's, that): its preview made again.
    const remake = h('div')
    let remakes = null
    const under = h('div', {}, remake, h(`div${fold ? '.looks-under' : ''}`, {}, fold, made))
    /** What's marked, what can be made of it: as the textures are now. */
    const said = picked => {
        tiles.replaceChildren(...looks.map(l => {
            const on = l.worn === worn.worn && same(picked, l.swaps)
            return h(`button.tile${on ? '.chosen' : ''}`, {type: 'button', 'aria-pressed': String(on), 'data-tip': [l.name, l.author].filter(Boolean).join(' · '), onclick: () => wear(l)},
                h('span.tile-pic', {}, l.picture ? h('img', {src: l.picture, alt: '', loading: 'lazy'}) : icon('model')),
                h('span.tile-title', {}, l.name),
                l.author ? h('span.tile-title.text-muted', {}, l.author) : null)
        }))
        const shown = looks.find(l => l.worn === worn.worn && same(picked, l.swaps))
        // Another's post shown; a look nobody posted: a post of it.
        const skin = [...picked].map(([a, b]) => `${a}~${b}`).join(',')
        made.replaceChildren(...[
            shown?.post && shown.post !== p.id ? h('a.button', {href: `/post/${shown.post}`}, icon('image'), h('span.label', {}, tr('Пост этого образа'))) : null,
            !shown ? h('a.button', {href: `/new?look=${worn.model}&${worn.worn}&skin=${skin}`}, icon('plus'), h('span.label', {}, tr('Опубликовать этот образ'))) : null,
        ].filter(Boolean))
    }
    const show = () => {
        if (worn.closed || shut.has(worn.model)) {
            const still = worn.post ? worn.still : (p.animation ?? p.preview)?.url
            place.replaceChildren(h('div.map-pictures', {},
                still ? h('figure.map-picture', {}, h('img', {src: still, alt: tr('Превью'), width: 256, height: 256, loading: 'lazy'})) : null,
                h('p.text-muted', {}, tr('Доступ к файлам закрыт: модель не показывается.'))), under)
            return said(skins())
        }
        // A model with no portrait of its own is shown as one by its own
        // Portrait animation, as the game shows it.
        const asked = is => worn.worn + (is && worn.portrait && worn.worn.startsWith('post=') ? '&portrait=1' : '')
        const key = is => is && worn.portrait ? worn.portrait : worn.model
        // (One of its own too: its file may have a Stand before it, not to
        // be looked at from its camera. With no Portrait: the Stand.)
        const seq = is => is ? 'portrait' : ''
        // The other part (the portrait; it shown large, the model) drawn in
        // the corner over the animations: pressed, they change places.
        let other = null
        const name = portrait ? tr('Показать модель') : tr('Показать портрет')
        const swap = () => h('button.viewer-corner', {type: 'button', 'aria-label': name, 'data-tip': name, onclick: () => {
            portrait = !portrait
            keep()
            show()
        }}, other = modelViewer(key(!portrait), null, asked(!portrait), {small: true, seq: seq(!portrait)}))
        // Its button in the game beside it.
        const icon = worn.icon && h('img.element-icon', {src: worn.icon, alt: tr('Иконка'), 'data-tip': tr('Иконка'), width: 32, height: 32})
        const corner = h('div.viewer-corners', {}, worn.portrait ? swap() : null, icon)
        const onInfo = info => {
            if (worn.portrait) return
            const has = info.sequences.filter(s => /^portrait/i.test(s.name)).length
            // (All of them: it's a portrait itself.)
            if (has && has < info.sequences.length) corner.prepend(swap())
        }
        if (remakes !== key(portrait)) remake.replaceChildren(remakeButton(remakes = key(portrait)))
        const poster = worn === whole[0] && !worn.post && !portrait && !skins().size ? (p.animation ?? p.preview)?.url : null
        place.replaceChildren(modelViewer(key(portrait), poster, asked(portrait), {corner, under, onInfo, seq: seq(portrait), onSkin: picked => {
            said(picked)
            other?.wear()
        }}))
        said(skins())
    }
    const wear = l => {
        worn = whole.find(w => w.worn === l.worn) ?? worn
        keepSkins(new Map(l.swaps))
        keep()
        show()
        // Picked far down a long list: the model brought back in view.
        const stage = place.querySelector('.viewer-stage, .map-pictures')?.getBoundingClientRect()
        if (stage && stage.top + stage.height / 2 < 0) place.scrollIntoView({block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth'})
    }
    show()
    return h('div.model-card', {}, place)
}
