// A model's card in its post (README "Asset store", "Elements"): the
// model or its portrait in the viewer, under it its recolours (the looks
// one post has of one model: a small picture each), then the looks whole,
// a model's recolours one tile of them (its own elements, the
// skins of others' posts: a post's element of this model, a texture that
// `<replaces>` one of its), then the textures, picked one by one. What's shown is in the address (`?look=`, the
// viewer's `?skin=`, the animation's `?seq=`); an attachment (`<carrier>` in its
// text, or the tag) is shown on a model, its author's or any of
// the site's by a link (`?on=`, `?at=` the point; src/carrier.rs); a look put together by hand may be made a post.

import {api, h} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'
import {modelViewer, skins, keepSkins} from './viewer.mjs'
import {remakeButton} from './previews.mjs'

/** The same textures replaced by the same. */
const same = (map, swaps) => map.size === swaps.length && swaps.every(([a, b]) => map.get(a) === b)

/**
 * The looks of the post's model, its own first, then other posts' models
 * it shows with them (`<elements>`): each `{id, name, author,
 * picture, still, skin, look, model, portrait, worn, swaps}`. `still` its
 * preview, `skin` the texture it's in instead, `look` whose preview it is (src/looks.rs); `worn` what the viewer is asked
 * for; `swaps` textures replaced over the first own one's.
 */
function looksOf(p) {
    const own = (p.elements ?? []).map((b, n) => ({...b, n})).filter(b => b.model).map(b => ({
        id: String(b.n), name: b.name ?? p.title ?? '…', picture: b.icon_picture ?? b.preview, still: b.preview, skin: b.swaps?.[0]?.picture ?? b.textures?.find(x => x.slot?.startsWith('r'))?.picture, look: b.look, icon: b.icon_picture, model: b.model, portrait: b.portrait, worn: `post=${p.id}&n=${b.n}`, swaps: [], textures: [...b.textures ?? [], ...b.portrait_textures ?? []],
    }))
    // Other posts' (`<elements>`): theirs, each with whose it is.
    const added = (p.others ?? []).map(b => ({
        id: `${b.post}.${b.n}`, post: b.post, name: b.name ?? b.title ?? '…', author: b.author, picture: b.icon_picture ?? b.preview, still: b.preview, skin: b.swaps?.[0]?.picture, look: b.look, icon: b.icon_picture, model: b.model, portrait: b.portrait, worn: `post=${b.post}&n=${b.n}`, swaps: [], closed: b.closed,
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
        const says = {id: `${l.post}.${l.n}`, post: l.post, name: l.name ?? '…', author: l.author, picture: l.preview ?? l.picture, still: l.preview, look: null}
        return l.swaps
            ? {...base, ...says, swaps: l.swaps}
            : {...says, model: l.model, portrait: l.portrait, worn: `post=${l.post}&n=${l.n}`, swaps: []}
    })
    const textures = new Map()
    for (const o of own)
        for (const t of o.textures)
            for (const v of t.variants ?? []) textures.set(`${t.key}~${v.key}`, {...o, id: v.id, post: v.id, name: v.title || '…', picture: v.picture, still: null, look: null, swaps: [[t.key, v.key]]})
    return [...own, ...added, ...others, ...textures.values()]
}

/**
 * The looks by what they're of: those one post has of one model are its
 * recolours, in a group of its own, in their order: `[{name, looks}]`.
 */
export function grouped(looks) {
    const groups = new Map()
    for (const l of looks) {
        const of = `${l.post ?? ''}|${l.model}`
        groups.get(of)?.push(l) ?? groups.set(of, [l])
    }
    return [...groups.values()].map(list => ({name: shared(list.map(l => l.name)), looks: list}))
}

/**
 * What the names begin with, whole words of it, to where they part ("Shield
 * A2, red", "Shield A2, red fist": "Shield A2"); nothing shared: the first.
 */
export function shared(names) {
    const [first, ...rest] = names.map(n => n.split(/\s+/))
    let n = 0
    const bare = w => w?.replace(/[,;:.(–—-]+$/, '')
    while (n < first.length && rest.every(r => bare(r[n]) === bare(first[n]))) n++
    // (Names all the same are it whole.)
    const part = first.slice(0, n).findLastIndex(w => /[,;:]$/.test(w))
    if (part >= 0 && new Set(names).size > 1) n = part + 1
    return first.slice(0, n).join(' ').replace(/[\s,;:.(–—-]+$/, '') || names[0]
}

/** Where an attachment is when nobody says. */
const HAND = 'hand right'
/** Of an attachment by itself (`?on=`). */
const ALONE = 'none'

/** What `of` (a link; '': the site's villager) is: src/carrier.rs; asked once. */
const found = new Map()
const carrier = of => {
    if (!found.has(of)) found.set(of, api(`carrier?of=${encodeURIComponent(of)}`, {page: false}).catch(e => {
        found.delete(of)
        throw e
    }))
    return found.get(of)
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
    let seq = q.get('seq') ?? ''
    // What an attachment's shown on: none said, its author's.
    const attachment = (p.tags ?? []).some(t => (t.id ?? t) === 'attachment')
    let [on, point] = [q.get('on') ?? '', q.get('at') ?? '']
    const attached = p.carrier != null || attachment
    const keep = () => {
        const u = new URL(location.href)
        const set = (k, v) => v ? u.searchParams.set(k, v) : u.searchParams.delete(k)
        set('look', worn === whole[0] ? '' : worn.id)
        set('part', portrait ? 'portrait' : '')
        set('seq', seq)
        set('on', on)
        set('at', point)
        history.replaceState(history.state, '', u)
    }
    const place = h('div')
    // Its files' access closed (src/closed.rs): not drawn, its preview only.
    const shut = new Set((p.files ?? []).filter(f => f.closed && f.asset).map(f => f.asset))
    const tiles = h('div.tiles.small')
    const made = h('div.buttons.look-made')
    const groups = grouped(looks)
    // The recolours of the one shown, each its picture; its name after them.
    const colors = h('div.recolors', {hidden: true})
    const all = groups.length > 1 ? h('section.asset-links.looks', {}, h('h3.text-muted', {}, tr('Образы ({n})', {n: groups.length})), tiles) : null
    // (What can be made of a look is at the end of their heading's line:
    // the tiles don't move from under the pointer as they're tried.)
    // The model's shown now (its portrait's, that): its preview made again.
    const remake = h('div')
    let remakes = null
    const carried = h('form.carrier', {hidden: true})
    /** The line of what an attachment's on: a model's link, back to its author's, the point, it alone. */
    const carry = () => {
        carried.hidden = !attached
        if (carried.hidden) return
        const again = () => {
            keep()
            show()
        }
        const link = h('input', {type: 'text', 'aria-label': tr('Ссылка на модель'), placeholder: tr('Ссылка на модель с сайта'), autocomplete: 'off'})
        const back = h('button.icon-button.small', {type: 'button', disabled: !on && !point && !seq, 'aria-label': tr('Как указал автор'), 'data-tip': tr('Как указал автор'), onclick: () => {
            on = point = seq = ''
            again()
        }}, icon('undo'))
        const where = h('select', {'aria-label': tr('Точка крепления'), 'data-tip': tr('Точка крепления'), hidden: true, onchange: () => {
            point = where.value
            again()
        }})
        const alone = h('button.small', {type: 'button', 'aria-pressed': String(on === ALONE), onclick: () => {
            on = on === ALONE ? '' : ALONE
            point = seq = ''
            again()
        }}, tr('Без модели'))
        const said = h('p.text-muted', {role: 'status', hidden: true})
        const say = text => {
            said.hidden = !text
            said.textContent = text
        }
        carried.onsubmit = async e => {
            e.preventDefault()
            const asked = link.value.trim()
            try {
                // (Its own point and animation, if the link says them.)
                const c = await carrier(asked)
                ;[on, point, seq] = [asked ? c.of : '', c.at ?? '', String(c.seq ?? '')]
                again()
            } catch (err) {
                say(tr('Не получилось: {e}', {e: err.message}))
            }
        }
        link.onchange = () => carried.requestSubmit()
        carried.replaceChildren(h('span.text-muted', {}, tr('На модели')), link, back, where, alone, said)
        if (on !== ALONE) carrier(on || p.carrier || '').then(c => { link.value = new URL(c.link, location.href).href }, e => say(tr('Не получилось: {e}', {e: e.message})))
        return (points, at) => {
            where.hidden = !points.length
            const clean = s => s.replace(/\bref\b/i, '').replace(/[\s-]+/g, ' ').trim()
            where.replaceChildren(...at ? [] : [h('option', {value: '', selected: true}, '—')], ...points.map(n => h('option', {value: clean(n).toLowerCase(), selected: n === at}, clean(n))))
            say(at ? '' : tr('У этой модели нет такой точки крепления'))
        }
    }
    const under = h('div', {}, colors, carried, remake, h(`div${all ? '.looks-under' : ''}`, {}, all, made))
    // Both made and moved anew as one is picked: what was in hand (the
    // keyboard's) is the one picked after.
    const holding = change => {
        const held = [colors, tiles].find(x => x.contains(document.activeElement))
        change()
        held?.querySelector('.chosen')?.focus({preventScroll: true})
    }
    /** What's marked, what can be made of it: as the textures are now. */
    const said = picked => holding(() => {
        const shown = looks.find(l => l.worn === worn.worn && same(picked, l.swaps))
        tiles.replaceChildren(...groups.map(g => {
            const on = g.looks.includes(shown)
            const l = on ? shown : g.looks[0]
            const many = g.looks.length > 1 ? tr('Расцветок: {n}', {n: g.looks.length}) : ''
            return h(`button.tile${on ? '.chosen' : ''}`, {type: 'button', 'aria-pressed': String(on), 'data-tip': [g.name, l.author, many].filter(Boolean).join(' · '), onclick: () => wear(l)},
                h('span.tile-pic', {}, l.picture ? h('img', {src: l.picture, alt: '', loading: 'lazy'}) : icon('model'), many ? h('span.tile-note', {'aria-label': many}, `×${g.looks.length}`) : null),
                h('span.tile-title', {}, g.name),
                l.author ? h('span.tile-title.text-muted', {}, l.author) : null)
        }))
        // (Dressed by hand: still one of its model's.)
        const its = groups.find(g => g.looks.includes(shown ?? worn))
        colors.hidden = its.looks.length < 2
        colors.replaceChildren(...colors.hidden ? [] : [
            h('div.recolors-list', {role: 'group', 'aria-label': tr('Расцветки')}, ...its.looks.map(l => {
                // (Not drawn yet: its texture.)
                const pic = l.still ?? l.skin ?? l.picture
                return h(`button.recolor${l === shown ? '.chosen' : ''}`, {type: 'button', 'aria-pressed': String(l === shown), 'aria-label': l.name, 'data-tip': l.name, onclick: () => wear(l)},
                    pic ? h('img', {src: pic, alt: '', loading: 'lazy'}) : icon('model'))
            })),
            h('span.recolors-name', {}, shown?.name ?? '')])
        // Another's post shown; a look nobody posted: a post of it.
        const skin = [...picked].map(([a, b]) => `${a}~${b}`).join(',')
        made.replaceChildren(...[
            shown?.post && shown.post !== p.id ? h('a.button', {href: `/post/${shown.post}`}, icon('image'), h('span.label', {}, tr('Пост этого образа'))) : null,
            !shown ? h('a.button', {href: `/new?look=${worn.model}&${worn.worn}&skin=${skin}`}, icon('plus'), h('span.label', {}, tr('Опубликовать этот образ'))) : null,
        ].filter(Boolean))
    })
    const show = () => {
        if (worn.closed || shut.has(worn.model)) {
            const still = worn === whole[0] && !worn.post ? (p.animation ?? p.preview)?.url : worn.still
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
        // The other part (the portrait; it shown large, the model) drawn in
        // the corner over the animations: pressed, they change places.
        let other = null
        const name = portrait ? tr('Показать модель') : tr('Показать портрет')
        const swap = () => h('button.viewer-corner', {type: 'button', 'aria-label': name, 'data-tip': name, onclick: () => {
            portrait = !portrait
            seq = ''
            keep()
            show()
        }}, other = modelViewer(key(!portrait), null, asked(!portrait), {small: true, seq: portrait ? '' : 'portrait'}))
        // Its button in the game beside it.
        const icon = worn.icon && h('img.element-icon', {src: worn.icon, alt: tr('Иконка'), 'data-tip': tr('Иконка'), width: 32, height: 32})
        const corner = h('div.viewer-corners', {}, worn.portrait ? swap() : null, icon)
        const onInfo = info => {
            if (worn.portrait) return
            const has = info.sequences.filter(s => /^portrait/i.test(s.name)).length
            // (All of them: it's a portrait itself.)
            if (has && has < info.sequences.length) corner.prepend(swap())
        }
        const drawn = !portrait && worn.look || key(portrait)
        if (remakes !== drawn) remake.replaceChildren(remakeButton(remakes = drawn))
        const onPoints = carry()
        const to = attached && on !== ALONE && !portrait ? carrier(on || p.carrier || '').then(c => ({...c, at: point || (on ? '' : c.at) || HAND, seq: seq || (on ? null : c.seq)}), () => null) : null
        const poster = !to && worn === whole[0] && !worn.post && !portrait && !skins().size ? (p.animation ?? p.preview)?.url : null
        place.replaceChildren(modelViewer(key(portrait), poster, asked(portrait), {corner, under, onInfo, on: to, onPoints, seq: to ? '' : portrait ? 'portrait' : seq, onSeq: n => {
            seq = String(n)
            keep()
            const back = carried.querySelector('.icon-button')
            if (back) back.disabled = false
        }, onSkin: picked => {
            said(picked)
            other?.wear()
        }}))
        said(skins())
    }
    const wear = l => {
        const was = worn
        worn = whole.find(w => w.worn === l.worn) ?? worn
        // (Another model's animations are others; of what both are on, the same.)
        if (worn.model !== was.model && (!attached || on === ALONE)) seq = ''
        keepSkins(new Map(l.swaps))
        keep()
        holding(show)
        // Picked far down a long list: the model brought back in view.
        const stage = place.querySelector('.viewer-stage, .map-pictures')?.getBoundingClientRect()
        if (stage && stage.top + stage.height / 2 < 0) place.scrollIntoView({block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth'})
    }
    show()
    return h('div.model-card', {}, place)
}
