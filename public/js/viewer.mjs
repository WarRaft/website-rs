// The model viewer (README "Asset store": the model viewer on the
// site): a model of the store drawn as the WC3 extension's viewer draws
// it, by its own renderer (public/js/viewer/: the extension's
// webview/editor files, copied by viewer-sync.sh, never edited here).
// The server gives the model as it's drawn (src/view.rs: its animation
// baked, its particles) and each texture's picture, post and variants
// (`<replaces>`); the page loads the pictures itself, so a variant
// picked is drawn at once. The variants picked are kept in the address
// (`?skin=<texture's key>~<variant's key>,…`), and so is the player's
// colour it's in (team.mjs: `?team=`), asked where the model has some of it.
//
// The mouse (or a finger): a drag turns it about its own axis, one with
// another button, with Shift or two fingers moves it over the view, the
// wheel (fingers apart) brings it nearer, a double click looks at all of
// it again.

import {h, loading, pageSignal, patient} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'
import {teamPicker, teamRgb} from './team.mjs'

/** The renderer's scripts, in their order (each a global of the extension's). */
const SCRIPTS = ['light', 'particles', 'objects', 'camera', 'protocol']
/** The largest texture side drawn (the extension's `CAP`). */
const CAP = 1024
/** A model's textures listed one under another; more: a grid. */
const FEW = 6
let loaded = null

/** The renderer's scripts loaded, once. */
function load() {
    loaded ??= SCRIPTS.reduce((p, n) => p.then(() => new Promise((ok, no) => {
        const s = document.createElement('script')
        // (Beside this file, so of its version: not an older one a browser kept.)
        s.src = new URL(`./viewer/${n}.js`, import.meta.url).href
        s.onload = ok
        s.onerror = () => no(new Error(`${n}.js`))
        document.head.append(s)
    })), Promise.resolve())
    return loaded
}

/**
 * A picture for a texture, `CAP` a side at most: as its file has it, the
 * colour of what its alpha hides too (a canvas loses it, and an opaque
 * layer draws it).
 */
async function pixels(url) {
    const r = await fetch(url)
    if (!r.ok) throw new Error(`${url}: ${r.status}`)
    const as = {premultiplyAlpha: 'none', colorSpaceConversion: 'none'}
    const file = await r.blob()
    let image = await createImageBitmap(file, as)
    const k = CAP / Math.max(image.width, image.height)
    if (k < 1) image = await createImageBitmap(file, {...as, resizeWidth: Math.max(1, Math.round(image.width * k)), resizeHeight: Math.max(1, Math.round(image.height * k)), resizeQuality: 'high'})
    return {width: image.width, height: image.height, image}
}

/** The variants picked, by the texture's key, from the address. */
export function skins() {
    const s = new URLSearchParams(location.search).get('skin') ?? ''
    return new Map(s.split(',').map(p => p.split('~')).filter(p => p.length === 2 && p[0] && p[1]))
}

export function keepSkins(map) {
    const u = new URL(location.href)
    const s = [...map].map(([a, b]) => `${a}~${b}`).join(',')
    if (s) u.searchParams.set('skin', s)
    else u.searchParams.delete('skin')
    history.replaceState(history.state, '', u)
}

/** A CSS colour as RGB 0–1 (any form the browser knows: oklch too). */
function rgb(css) {
    const c = new OffscreenCanvas(1, 1).getContext('2d')
    c.fillStyle = css
    c.fillRect(0, 0, 1, 1)
    const d = c.getImageData(0, 0, 1, 1).data
    return [d[0] / 255, d[1] / 255, d[2] / 255]
}

/** A texture worn by more models than this is a common one (a cloud, a glow): folded. */
const COMMON = 10

/** Where texture `i` goes: its path, else (an asset has no name) which it is. */
const placed = (t, i) => /^[0-9a-f]{64}\./i.test(t.path) ? tr('Текстура {n}', {n: i + 1}) : t.path

/** Where a model has the player's colour (the renderer's `TEAM_COLOR`, a team's glow, an HD layer's own). */
const teamed = msg => msg.models.some(m => m.geosets.some(g => g.layers.some(l => l.texture === -1 || l.glow || l.hd)))

/** What's drawn of a texture: it whole, else its tile (the game's). */
const whole = t => t.drawn ?? t.picture

/** What a texture is called: its own post's title (in its model's post: its file's name, none here). */
const named = t => t.post?.kind === 'texture' ? t.post.title : null

/**
 * What a thing attached is drawn by, as the game does: the matrix of its
 * point (between two frames' rows `a` and `b`) its whole. The view's
 * `mvp` with it, and the `camera` as the thing sees it.
 */
function attachedView(a, b, t, mvp, camera) {
    const m = a.map((v, i) => v + (b[i] - v) * t)
    const axis = c => [m[c], m[4 + c], m[8 + c]]
    const [x, y, z] = [0, 1, 2].map(axis), at = axis(3)
    const cross = (p, q) => [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
    const dot = (p, q) => p[0] * q[0] + p[1] * q[1] + p[2] * q[2]
    const volume = dot(x, cross(y, z))
    if (Math.abs(volume) < 1e-9) return null // (Of no size: nothing to see.)
    const back = [cross(y, z), cross(z, x), cross(x, y)].map(r => r.map(v => v / volume))
    const into = v => back.map(r => dot(r, v))
    const size = Math.cbrt(Math.abs(volume))
    const turned = v => into(v).map(k => k * size)
    const unit = v => v.map(k => k / (Math.hypot(...v) || 1))
    return {
        mvp: EditorCamera.mat4.multiply(mvp, new Float32Array([...x, 0, ...y, 0, ...z, 0, ...at, 1])),
        camera: {right: turned(camera.right), up: turned(camera.up), forward: turned(camera.forward), view: turned(camera.view), eye: into(camera.eye.map((v, i) => v - at[i])), light: unit(into(camera.light))},
    }
}

/**
 * The viewer of the model `key` (a store key), `poster` shown till it's
 * drawn (and if it can't be): an element. `worn`: what it's dressed in
 * (`file=<id>` an upload of it, `post=<id>&n=<n>` a post's element;
 * src/view.rs). `onSkin` told the variants picked, as they're picked.
 * `corner` (an element) over its animations: a card's other part; the
 * `small` one drawn there is the model alone, no list, not turned.
 * `seq`: the animation shown first (`portrait`: its Portrait; none: its
 * Stand); `onInfo` told what it is (src/view.rs) once it's known.
 * `under` (an element) between the model and its textures: a card's looks.
 * `el.wear()`: the variants picked elsewhere (the address') worn.
 * `on` (an attachment's: a promise of `{key, worn, at, seq}`): a model
 * it's shown on, at its point `at` (src/carrier.rs); the animations are
 * that one's then. `things` (a wardrobe's): what it wears instead of
 * `key` alone, `[{key, worn, at}]`, each at its own point;
 * `el.dress(things)`: others, the view and the animation as they are.
 * `turn`: from where the model alone is first looked at, degrees round it
 * from its front (`turn=` in `<model>`; a portrait: by its own camera).
 * `play`: its animations one after another (`play=` in `<model>`: their
 * numbers, none of them: all) till one's picked; `seq` given: that one.
 * `onTeam` told the player's colour was picked; `el.paint()`: the
 * address' one put on.
 * `onSeq` told the animation picked (null: one after another), `onPoints` the
 * points the model has and the one it's at (null: it has no such).
 */
export function modelViewer(key, poster, worn = '', {onSkin = null, onInfo = null, corner = null, under = null, small = false, seq: at = '', on = null, things = null, turn: aside = 0, play: turns = null, onSeq = null, onPoints = null, onTeam = null} = {}) {
    const canvas = h('canvas.viewer-canvas')
    const stage = h('div.viewer-stage', {}, poster ? h('img.viewer-poster', {src: poster, alt: '', width: 256, height: 256}) : null, canvas)
    const status = h('span.text-muted.viewer-status')
    // The animations: a list beside the model, the one shown marked.
    const sequence = h('div.viewer-sequences', {role: 'listbox', 'aria-label': tr('Анимация')})
    const play = h('button.icon-button.small', {type: 'button', 'aria-label': tr('Пауза'), 'data-tip': tr('Пауза')}, icon('pause'))
    // (A cinematic's: through the scene's own camera, or freely.)
    const film = h('button.icon-button.small', {type: 'button', hidden: true, onclick: () => through(!state.film)}, icon('camera'))
    const colour = small ? null : teamPicker(() => {
        el.paint()
        onTeam?.()
    })
    const slots = h('div.viewer-slots')
    const el = small ? stage : h('section.viewer', {}, h('div.viewer-main', {}, stage, h('div.viewer-side', {}, corner, h('div.viewer-bar', {}, play, film, colour, status), sequence)), under, slots)
    const gl = canvas.getContext('webgl2', {antialias: true, premultipliedAlpha: false, alpha: false})
    if (!gl) {
        status.textContent = tr('Браузер не рисует WebGL 2: только превью.')
        return el
    }
    // From the front (a model faces +X), a little to its left, above.
    const state = {yaw: 0.35 + (on ? 0 : aside) * Math.PI / 180, pitch: 0.25, distance: 300, about: [0, 0, 0], pan: [0, 0], start: performance.now(), paused: 0, playing: true, seq: -1, info: null, visible: false, frame: 0, diagonal: 0, worn: [], film: true, inTurn: false}
    let picked = skins()

    /** Where the server put the models of `msg` (one, in red's colour), in the colour picked. */
    const stand = ({objects, msg}) => {
        const rgb = teamRgb()
        objects.setInstances(msg.models.map(m => {
            const one = new Float32Array(m.instances)
            // (`placed::INSTANCE`: the team's colour.)
            one.set(rgb, 10)
            return one
        }))
    }

    /** The box `min`–`max` filling the view (60° high, the canvas' width). */
    const frame = (...box) => {
        const {target, min, max} = EditorObjects.about(box)
        state.about = target
        state.pan = [0, 0]
        const [w, d, hgt] = [0, 1, 2].map(k => Math.max(max[k] - min[k], 1))
        const across = Math.hypot(w, d)
        const tan = Math.tan(30 * Math.PI / 180)
        const aspect = canvas.clientWidth / Math.max(canvas.clientHeight, 1) || 4 / 3
        state.distance = Math.max(hgt / 2 / tan, across / 2 / (tan * aspect)) * 1.15 + across / 2
    }

    /** Looked at through the scene's own camera (`on`), or freely: by its button. */
    const through = on => {
        state.film = on
        const says = tr(on ? 'Свободный обзор' : 'Камера сцены')
        film.setAttribute('aria-label', says)
        film.dataset.tip = says
        film.setAttribute('aria-pressed', String(on))
        if (!on) home()
    }

    through(true)

    /** Seconds the animation's played. */
    const now = () => (state.playing ? performance.now() - state.start : state.paused) / 1000

    /** The scene's camera `seconds` in, between its frames: `{eye, target, roll, fov}`; null when it's looked at freely or has none. */
    const filmed = seconds => {
        const s = state.film && !state.under && state.shown?.scene
        if (!s) return null
        const n = s.rows.length, f = seconds * s.fps, i = Math.floor(f)
        // (Its last frame held: not on the way back to its first.)
        const a = s.rows[i % n], b = s.rows[Math.min(i % n + 1, n - 1)]
        const v = a.map((x, k) => x + (b[k] - x) * (f - i))
        return {eye: v.slice(0, 3), target: v.slice(3, 6), roll: v[6], fov: s.fov}
    }

    /** Looked at freely from where the scene's camera is now. */
    const letGo = () => {
        const c = filmed(now())
        if (!c) return
        through(false)
        lookFrom(c.eye, c.target)
        state.diagonal = c.fov
    }

    const lookFrom = (eye, target) => {
        const v = eye.map((p, k) => p - target[k])
        state.about = [...target]
        state.pan = [0, 0]
        state.distance = Math.max(1, Math.hypot(...v))
        state.yaw = Math.atan2(v[1], v[0])
        state.pitch = Math.asin(v[2] / state.distance)
    }

    /** Where it's looked at from first: a portrait's own camera, else framed. */
    const home = () => {
        const c = state.portrait && state.shown?.camera
        state.diagonal = c ? c.fov || Math.PI / 4 : 0
        if (!c) return state.bounds && frame(...state.bounds)
        lookFrom(c.position, c.target)
    }

    const marked = () => {
        for (const b of sequence.children) {
            const i = b.dataset.seq === undefined ? null : Number(b.dataset.seq)
            b.classList.toggle('chosen', i === null ? state.inTurn : i === state.seq)
            b.setAttribute('aria-selected', String(i === null ? state.inTurn : i === state.seq))
        }
    }

    /** The animations played one after another: their numbers, those it has; empty: none are. */
    const order = () => {
        const all = state.shown?.sequences.map((_, i) => i) ?? []
        return !turns || small || state.under ? [] : turns.length ? turns.filter(i => i < all.length) : all
    }
    // The next one, asked for while this one plays: `{seq, view}`.
    let ahead = null
    let place = 0
    const next = () => order()[(place + 1) % order().length]
    const fetchNext = () => {
        if (!state.inTurn || order().length < 2) return
        const seq = next()
        const view = thing({key, worn}, seq)
        view.catch(() => {})
        ahead = {seq, view}
    }
    /** From the first of them. */
    const playAll = () => {
        state.inTurn = true
        place = 0
        ahead = null
        return show(order()[0]).then(fetchNext)
    }
    let going = false
    const goOn = () => {
        if (going) return
        going = true
        const seq = next(), at = (place + 1) % order().length
        show(seq).then(() => {
            // (One picked meanwhile: that one's.)
            if (!state.inTurn || state.seq !== seq) return
            place = at
            fetchNext()
        }).catch(e => {
            state.inTurn = false
            marked()
            failed(e)
        }).finally(() => { going = false })
    }

    /** The texture `key` drawn by the picture `url`'s, in all that's shown with it. */
    const put = async (key, url) => {
        const t = await pixels(url)
        for (const {info, objects: o} of state.worn) info.textures.forEach((x, i) => {
            if (x.key !== key) return
            const old = o.textures[i]
            o.textures[i] = o.texture(t)
            if (old && old !== o.white) gl.deleteTexture(old)
        })
    }

    /**
     * Each slot: the texture and what can stand for it, the one drawn
     * marked. Of many, those nothing stands for are a grid, their paths
     * in the tips.
     */
    const slotsShown = () => {
        const many = state.info.textures.length > FEW
        const all = state.info.textures.map((t, i) => {
            // One the site hasn't: said so (drawn white).
            if (!t.picture) {
                return h(`div.viewer-slot${many ? '.cell' : ''}`, {}, !many && h('div.text-muted.viewer-slot-head', {}, t.path),
                    h('div.tiles.small', {}, h('span.tile.missing', {'data-tip': tr(/teamcolor/i.test(t.path) ? 'Цвет игрока' : 'Этой текстуры на сайте нет: не нарисована')}, h('span.tile-pic', {}, icon('image')), h('span.tile-title', {}, t.path.split(/[\\/]/).pop()))))
            }
            const chosen = picked.get(t.key) ?? t.key
            const tile = (x, original) => h(`button.tile${x.key === chosen ? '.chosen' : ''}`, {
                type: 'button',
                'data-tip': original ? (many ? placed(t, i) : named(t) ?? placed(t, i)) : x.title || placed(t, i),
                onclick: async () => {
                    if (original) picked.delete(t.key)
                    else picked.set(t.key, x.key)
                    keepSkins(picked)
                    onSkin?.(picked)
                    slotsShown()
                    fetchNext()
                    await put(t.key, whole(x))
                },
            }, h('span.tile-pic', {}, h('img', {src: x.picture, alt: '', loading: 'lazy'})), h('span.tile-title', {}, original ? (named(t) ?? placed(t, i).split(/[\\/]/).pop()) : x.title || '…'))
            // The page of the one drawn: where else it's worn, what's like it.
            // Its post, if it has one of its own; else its key's (texture.mjs).
            const its = chosen === t.key ? t.post : t.variants?.find(v => v.key === chosen)
            const to = its?.id && (chosen === t.key ? its.kind === 'texture' : its.kind !== 'model') ? `/post/${its.id}` : `/texture/${chosen}`
            const used = location.pathname !== to && h('a', {href: to}, tr('где используется'))
            if (many && !t.variants?.length) return h('div.viewer-slot.cell', {}, tile(t, true), used && h('div.viewer-slot-head', {}, used))
            return h('div.viewer-slot', {},
                h('div.text-muted.viewer-slot-head', {}, placed(t, i), ...(t.models > COMMON ? [` · ${tr('в моделях: {n}', {n: t.models})}`] : []), ...(used ? [' · ', used] : [])),
                h('div.tiles.small', {}, tile(t, true), ...(t.variants ?? []).map(v => tile(v, false))))
        })
        // Its own first; the common ones after, folded (unless one is changed, or they're all it has).
        const common = i => state.info.textures[i].models > COMMON && !picked.has(state.info.textures[i].key)
        const [own, rest] = [all.filter((_, i) => !common(i)), all.filter((_, i) => common(i))]
        const open = !own.length || slots.querySelector('details')?.open
        slots.classList.toggle('many', many)
        slots.replaceChildren(...own, ...(rest.length ? [h('details.viewer-common', open ? {open: true} : {}, h('summary.text-muted', {}, tr('Общие текстуры: {n}', {n: rest.length})), h(`div.viewer-slots${many ? '.many' : ''}`, {}, ...rest))] : []))
    }

    /** The model at the animation `seq` (a number; `portrait`; none: its Stand). */
    let turn = 0
    let dressing = false
    // What's been worn, drawn again as it was (`taken`, its GL).
    const wardrobe = new Map()
    /** The thing `t`, as it's dressed with the variants picked. */
    const thing = (t, seq) => {
        // (Its variants named too: one picked that nobody posted is drawn all the same.)
        const skin = [...picked].map(([a, b]) => `${a}~${b}`).join(',')
        const url = `/api/assets/${t.key}/view?seq=${seq}${t.worn && `&${t.worn}`}${skin && `&skin=${skin}`}`
        // (By itself it's asked for again: another animation of it, its GL the same.)
        if (!things) return taken(url, picked).then(({info, msg}) => ({info, msg, objects: state.worn[0]?.objects ?? new EditorObjects.Objects(gl)}))
        if (!wardrobe.has(url)) wardrobe.set(url, taken(url, picked).then(({info, msg}) => ({info, msg, objects: new EditorObjects.Objects(gl)})).catch(e => {
            wardrobe.delete(url)
            throw e
        }))
        return wardrobe.get(url)
    }
    const show = seq => loading(brought(seq, ++turn))
    const brought = async (seq, mine) => {
        const to = await on
        const list = to && things ? things : [{key, worn, at: to?.at}]
        const places = list.map(t => t.at).join(';')
        const [its, under] = await Promise.all([
            Promise.all(list.map(t => !to && state.inTurn && ahead?.seq === seq ? ahead.view : thing(t, to ? -1 : seq))),
            to && taken(`/api/assets/${to.key}/view?seq=${seq === '' ? to.seq ?? -1 : seq}${to.worn && `&${to.worn}`}&at=${encodeURIComponent(places)}`, new Map()),
        ])
        // Another animation asked for meanwhile: that one's shown.
        if (mine !== turn) return
        for (const t of its) {
            t.objects.set(t.msg)
            stand(t)
        }
        if (under) {
            state.under ??= new EditorObjects.Objects(gl)
            state.under.set(under.msg)
            state.underMsg = under.msg
            stand({objects: state.under, msg: under.msg})
            onPoints?.(under.info.points, under.info.at?.point ?? null)
        }
        state.worn = its.map((t, i) => ({...t, at: under ? under.info.places ? under.info.places[i] : under.info.at : null}))
        film.hidden = !(under ?? its[0]).info.scene || !!under
        if (colour) colour.hidden = ![...its, ...under ? [under] : []].some(t => teamed(t.msg))
        // Their textures, each once.
        const info = its.length === 1 ? its[0].info : {...its[0]?.info, textures: [...new Map(its.flatMap(t => t.info.textures).map(t => [t.key ?? t.path, t])).values()]}
        // What's shown (its animations, its camera, its size): what it's on.
        const shown = under?.info ?? info
        const first = !state.info
        const was = state.portrait
        state.portrait = /^portrait/i.test(shown.sequences[shown.sequence]?.name ?? '')
        state.info = info
        state.shown = shown
        state.seq = shown.sequence ?? -1
        // Looked at anew: at first, and from its portrait to the rest and back.
        if (first || was !== state.portrait) {
            const m = (under ?? its[0]).msg.models[0]
            if (m?.geosets.length) {
                state.bounds = EditorObjects.standing(m)
                home()
            }
        }
        if (first) {
            onInfo?.(info)
            const all = order().length > 1 && h('button.viewer-sequence', {type: 'button', role: 'option', onclick: () => {
                onSeq?.(null)
                playAll().catch(failed)
            }}, tr('Все подряд'))
            sequence.replaceChildren(...all ? [all] : [], ...shown.sequences.map((s, i) => h('button.viewer-sequence', {type: 'button', role: 'option', 'data-seq': i, onclick: () => {
                state.inTurn = false
                onSeq?.(i)
                show(i).catch(failed)
            }}, s.name)))
        }
        if (first || things) slotsShown()
        marked()
        // The one shown first in the list's sight (the page isn't moved).
        const one = first && sequence.querySelector(`[data-seq="${state.seq}"]`)
        if (one) sequence.scrollTop = one.offsetTop - sequence.offsetTop - sequence.clientHeight / 2
        // (Dressed in something else: the same animation goes on.)
        if (first || was !== state.portrait || !dressing) {
            state.start = performance.now()
            state.paused = 0
        }
        dressing = false
        stage.classList.add('drawn')
        status.textContent = ''
    }
    const failed = e => { status.textContent = tr('Не загрузилось: {e}', {e: e.message}) }

    /** A model's view (src/view.rs) from `url`, its textures' pictures in it, those of `picked` instead. */
    const taken = async (url, picked) => {
        const r = await patient(url, {signal: pageSignal()})
        if (!r.ok) throw new Error(`${r.status}`)
        const b = new Uint8Array(await r.arrayBuffer())
        const n = new DataView(b.buffer).getUint32(0, true)
        const info = JSON.parse(new TextDecoder().decode(b.subarray(4, 4 + n)))
        await load()
        const msg = EditorProtocol.decode(EditorProtocol.KIND.OBJECTS, b.subarray(4 + n))
        // Each slot's picture (the variant picked, else its own).
        await Promise.all(info.textures.map(async (t, i) => {
            const v = t.variants?.find(v => v.key === picked.get(t.key))
            const url = whole(v ?? t)
            if (url) Object.assign(msg.textures[i], await pixels(url).catch(() => ({})))
            // One the site hasn't: not drawn (a team colour's is its
            // colour: white under it, as the game's TeamColor00 is).
            else if (!/teamcolor/i.test(t.path)) Object.assign(msg.textures[i], {width: 1, height: 1, rgba: new Uint8Array(4)})
        }))
        return {info, msg}
    }

    play.addEventListener('click', () => {
        state.playing = !state.playing
        if (state.playing) state.start = performance.now() - state.paused
        else state.paused = performance.now() - state.start
        play.replaceChildren(icon(state.playing ? 'pause' : 'play'))
        play.setAttribute('aria-label', tr(state.playing ? 'Пауза' : 'Играть'))
        play.dataset.tip = tr(state.playing ? 'Пауза' : 'Играть')
    })

    el.paint = () => {
        for (const t of state.worn) stand(t)
        if (state.under) stand({objects: state.under, msg: state.underMsg})
    }
    el.wear = () => {
        picked = skins()
        if (state.info) show(state.seq).then(fetchNext).catch(() => {})
    }
    el.dress = list => {
        things = list
        picked = skins()
        if (!state.info) return
        dressing = true
        show(state.seq).catch(failed)
    }

    // Turning about it, nearer and farther; moved over the view by another
    // button than the left one, by Shift with it, by two fingers (apart:
    // nearer). Moved, it still turns about itself (`aim`).
    const held = new Map()
    let moving = false
    const middle = () => {
        const all = [...held.values()]
        const at = ['x', 'y'].map(k => all.reduce((n, p) => n + p[k], 0) / all.length)
        return {at, wide: all.length > 1 ? Math.hypot(all[0].x - all[1].x, all[0].y - all[1].y) : 0}
    }
    const move = (dx, dy) => {
        // (The view is 60° high: as far as the pointer, at the model.)
        const k = state.distance * 2 * Math.tan(Math.PI / 6) / Math.max(canvas.clientHeight, 1)
        state.pan = [state.pan[0] - dx * k, state.pan[1] + dy * k]
    }
    if (!small) canvas.addEventListener('pointerdown', e => {
        if (!held.size) moving = e.button !== 0 || e.shiftKey
        held.set(e.pointerId, {x: e.clientX, y: e.clientY})
        canvas.setPointerCapture(e.pointerId)
        // (The middle button's own scrolling.)
        if (e.button === 1) e.preventDefault()
    })
    canvas.addEventListener('pointermove', e => {
        if (!held.has(e.pointerId)) return
        const was = middle()
        held.set(e.pointerId, {x: e.clientX, y: e.clientY})
        const is = middle()
        const [dx, dy] = [0, 1].map(k => is.at[k] - was.at[k])
        if (dx || dy) letGo()
        if (held.size > 1) {
            move(dx, dy)
            if (was.wide && is.wide) state.distance = Math.max(1, state.distance * was.wide / is.wide)
        } else if (moving) move(dx, dy)
        else {
            state.yaw -= dx * 0.01
            state.pitch = Math.max(-1.5, Math.min(1.5, state.pitch + dy * 0.01))
        }
    })
    for (const type of ['pointerup', 'pointercancel']) canvas.addEventListener(type, e => { held.delete(e.pointerId) })
    // The browser's menu not over the model (a drag with the right button moves it).
    canvas.addEventListener('contextmenu', e => e.preventDefault())
    if (!small) canvas.addEventListener('wheel', e => {
        e.preventDefault()
        letGo()
        state.distance = Math.max(1, state.distance * Math.exp(e.deltaY * 0.001))
    }, {passive: false})
    if (!small) canvas.addEventListener('dblclick', () => {
        if (state.shown?.scene && !state.under) through(true)
        else home()
    })

    let there = false
    const draw = () => {
        // Taken off the page (another look shown): its WebGL given back (a
        // browser has few).
        if (there && !el.isConnected) {
            seen.disconnect()
            gl.getExtension('WEBGL_lose_context')?.loseContext()
            return
        }
        there ||= el.isConnected
        requestAnimationFrame(draw)
        if (!state.visible || !state.info) return
        const dpr = devicePixelRatio || 1
        const [w, hgt] = [Math.max(1, Math.round(canvas.clientWidth * dpr)), Math.max(1, Math.round(canvas.clientHeight * dpr))]
        if (canvas.width !== w || canvas.height !== hgt) [canvas.width, canvas.height] = [w, hgt]
        gl.viewport(0, 0, w, hgt)
        const bg = rgb(getComputedStyle(stage).backgroundColor)
        gl.clearColor(bg[0], bg[1], bg[2], 1)
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
        // (Its last frame held till the next one's here.)
        const m = state.inTurn && state.worn[0]?.msg.models[0]
        const ends = m && m.anim.frames ? m.anim.frames / m.anim.fps : m ? 1 : Infinity
        const seconds = Math.min(now(), ends - 0.001)
        if (now() >= ends) goOn()
        const shot = filmed(seconds)
        const {yaw, pitch} = state
        const target = shot?.target ?? EditorObjects.aim(state)
        const eye = shot?.eye ?? [target[0] + Math.cos(pitch) * Math.cos(yaw) * state.distance, target[1] + Math.cos(pitch) * Math.sin(yaw) * state.distance, target[2] + Math.sin(pitch) * state.distance]
        const view = target.map((v, i) => v - eye[i])
        const l = Math.hypot(...view) || 1
        const distance = l
        const forward = view.map(v => v / l)
        const rr = [forward[1], -forward[0], 0]
        const rl = Math.hypot(...rr) || 1
        const x = rr.map(v => v / rl)
        const y = [x[1] * forward[2] - x[2] * forward[1], x[2] * forward[0] - x[0] * forward[2], x[0] * forward[1] - x[1] * forward[0]]
        const [c, s] = [Math.cos(shot?.roll ?? 0), Math.sin(shot?.roll ?? 0)]
        const right = x.map((v, k) => v * c + y[k] * s)
        const up = y.map((v, k) => v * c - x[k] * s)
        const {mat4} = EditorCamera
        const aspect = canvas.clientWidth / Math.max(canvas.clientHeight, 1)
        // (A model's camera says its field over the view's diagonal, as the game takes it.)
        const diagonal = shot?.fov ?? state.diagonal
        const fov = diagonal ? diagonal / Math.hypot(1, aspect) : Math.PI / 3
        // (From inside a scene all of it is in sight, its sky too.)
        const across = state.shown?.scene && state.bounds ? Math.hypot(...state.bounds[1].map((v, k) => v - state.bounds[0][k])) : 0
        const projection = mat4.perspective(fov, aspect, across ? Math.max(distance / 1000, 1) : Math.max(distance / 1000, 0.1), distance * 20 + 1000 + across * 2)
        const mvp = mat4.multiply(projection, mat4.lookAt(eye, target, up))
        const camera = {right, up, forward, view: forward, eye, light: EditorObjects.headlight({forward, right, up})}
        if (state.under) {
            state.under.draw(mvp, seconds, camera, null, 12)
            for (const {at, objects} of state.worn) {
                if (!at) continue
                // What's attached goes with its point, between the same frames; not seen when the point isn't.
                const {rows, fps, seen} = at
                const n = rows.length / 12
                const f = seconds * fps, i = Math.floor(f)
                if (seen && !seen[i % n]) continue
                const row = k => rows.slice((k % n) * 12, (k % n) * 12 + 12)
                const its = attachedView(row(i), row(i + 1), f % 1, mvp, camera)
                if (its) objects.draw(its.mvp, seconds, its.camera, null, 12)
            }
            return
        }
        state.worn[0]?.objects.draw(mvp, seconds, camera, null, 12)
    }
    // Drawn only while it's on the screen; loaded when it first is.
    const seen = new IntersectionObserver(es => {
        state.visible = es.some(e => e.isIntersecting)
        if (state.visible && !state.info && !state.loading) {
            state.loading = true
            // (Played in turn: its first said, so that no other's shown before it.)
            const film = at === '' && turns && !small && !on
            state.inTurn = film
            show(film ? turns[0] ?? 0 : at).then(() => {
                if (!film) return
                if (order().length > 1) return fetchNext()
                state.inTurn = false
                marked()
            }).catch(failed)
        }
    })
    seen.observe(stage)
    requestAnimationFrame(draw)
    return el
}
