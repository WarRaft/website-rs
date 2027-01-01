// The model viewer (README "Asset store": the model viewer on the
// site): a model of the store drawn as the WC3 extension's viewer draws
// it, by its own renderer (public/js/viewer/: the extension's
// webview/editor files, copied by viewer-sync.sh, never edited here).
// The server gives the model as it's drawn (src/view.rs: its animation
// baked, its particles) and each texture's picture, post and variants
// (`<replaces>`); the page loads the pictures itself, so a variant
// picked is drawn at once. The variants picked are kept in the address
// (`?skin=<texture's key>~<variant's key>,…`).
//
// The mouse (or a finger): a drag turns about the model, the wheel
// brings it nearer, a double click looks at all of it again.

import {h, loading, pageSignal, patient} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'

/** The renderer's scripts, in their order (each a global of the extension's). */
const SCRIPTS = ['light', 'particles', 'objects', 'camera', 'protocol']
/** The largest texture side drawn (the extension's `CAP`). */
const CAP = 1024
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

/** A picture's pixels (RGBA, rows top to bottom), `CAP` a side at most. */
async function pixels(url) {
    const img = new Image()
    img.decoding = 'async'
    img.src = url
    await img.decode()
    const k = Math.min(1, CAP / Math.max(img.naturalWidth, img.naturalHeight))
    const [width, height] = [Math.max(1, Math.round(img.naturalWidth * k)), Math.max(1, Math.round(img.naturalHeight * k))]
    const c = new OffscreenCanvas(width, height)
    const g = c.getContext('2d')
    g.drawImage(img, 0, 0, width, height)
    return {width, height, rgba: new Uint8Array(g.getImageData(0, 0, width, height).data.buffer)}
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
 * that one's then. `onSeq` told the animation picked, `onPoints` the
 * points the model has and the one it's at (null: it has no such).
 */
export function modelViewer(key, poster, worn = '', {onSkin = null, onInfo = null, corner = null, under = null, small = false, seq: at = '', on = null, onSeq = null, onPoints = null} = {}) {
    const canvas = h('canvas.viewer-canvas')
    const stage = h('div.viewer-stage', {}, poster ? h('img.viewer-poster', {src: poster, alt: '', width: 256, height: 256}) : null, canvas)
    const status = h('span.text-muted.viewer-status')
    // The animations: a list beside the model, the one shown marked.
    const sequence = h('div.viewer-sequences', {role: 'listbox', 'aria-label': tr('Анимация')})
    const play = h('button.icon-button.small', {type: 'button', 'aria-label': tr('Пауза'), 'data-tip': tr('Пауза')}, icon('pause'))
    const slots = h('div.viewer-slots')
    const el = small ? stage : h('section.viewer', {}, h('div.viewer-main', {}, stage, h('div.viewer-side', {}, corner, h('div.viewer-bar', {}, play, status), sequence)), under, slots)
    const gl = canvas.getContext('webgl2', {antialias: true, premultipliedAlpha: false, alpha: false})
    if (!gl) {
        status.textContent = tr('Браузер не рисует WebGL 2: только превью.')
        return el
    }
    // From the front (a model faces +X), a little to its left, above.
    const state = {yaw: 0.35, pitch: 0.25, distance: 300, target: [0, 0, 0], start: performance.now(), paused: 0, playing: true, seq: -1, info: null, objects: null, visible: false, frame: 0, diagonal: 0}
    let picked = skins()

    /** The box `min`–`max` filling the view (60° high, the canvas' width). */
    const frame = (min, max) => {
        state.target = min.map((v, k) => (v + max[k]) / 2)
        const [w, d, hgt] = [0, 1, 2].map(k => Math.max(max[k] - min[k], 1))
        const across = Math.hypot(w, d)
        const tan = Math.tan(30 * Math.PI / 180)
        const aspect = canvas.clientWidth / Math.max(canvas.clientHeight, 1) || 4 / 3
        state.distance = Math.max(hgt / 2 / tan, across / 2 / (tan * aspect)) * 1.15 + across / 2
    }

    /**
     * The model's body: the box of its geosets drawn opaque or cut out
     * (a glow, a shadow, a spell's planes left out: wide and flat, they'd
     * make it small), else of all.
     */
    const body = m => {
        const solid = m.geosets.filter(g => g.layers.some(l => l.filterMode <= 1))
        const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity]
        for (const g of solid.length ? solid : m.geosets) {
            for (let i = 0; i < g.positions.length; i += 3) {
                for (let k = 0; k < 3; k++) {
                    min[k] = Math.min(min[k], g.positions[i + k])
                    max[k] = Math.max(max[k], g.positions[i + k])
                }
            }
        }
        return min[0] <= max[0] ? [min, max] : [m.min, m.max]
    }

    /** As `body`, of what's seen in the first frame of its animation: its bones' matrices on it, what's hidden then left out. */
    const standing = m => {
        const {bones, geosets, frames, matrices} = m.anim
        const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity]
        for (const g of frames && bones ? m.geosets : []) {
            if (!g.skin.length || matrices[bones * 16 + g.index * 4 + 3] <= 0.001 || !g.layers.some(l => l.filterMode <= 1)) continue
            for (let v = 0; v * 3 < g.positions.length; v++) {
                for (let k = 0; k < 3; k++) {
                    let sum = 0
                    for (let b = 0; b < 4; b++) {
                        const at = g.skin[v * 8 + b] * 16 + k * 4
                        sum += g.skin[v * 8 + 4 + b] / 255 * (matrices[at] * g.positions[v * 3] + matrices[at + 1] * g.positions[v * 3 + 1] + matrices[at + 2] * g.positions[v * 3 + 2] + matrices[at + 3])
                    }
                    min[k] = Math.min(min[k], sum)
                    max[k] = Math.max(max[k], sum)
                }
            }
        }
        return min[0] <= max[0] ? [min, max] : body(m)
    }

    /** Where it's looked at from first: a portrait's own camera, else framed. */
    const home = () => {
        const c = state.portrait && state.shown?.camera
        state.diagonal = c ? c.fov || Math.PI / 4 : 0
        if (!c) return state.bounds && frame(...state.bounds)
        const v = c.position.map((p, k) => p - c.target[k])
        state.target = [...c.target]
        state.distance = Math.max(1, Math.hypot(...v))
        state.yaw = Math.atan2(v[1], v[0])
        state.pitch = Math.asin(v[2] / state.distance)
    }

    const marked = () => [...sequence.children].forEach((b, i) => {
        b.classList.toggle('chosen', i === state.seq)
        b.setAttribute('aria-selected', String(i === state.seq))
    })

    /** A slot's texture drawn: the picture `url`'s. */
    const put = async (i, url) => {
        const t = await pixels(url)
        const o = state.objects
        const old = o.textures[i]
        o.textures[i] = o.texture(t)
        if (old && old !== o.white) gl.deleteTexture(old)
    }

    /** Each slot: the texture and what can stand for it, the one drawn marked. */
    const slotsShown = () => {
        const all = state.info.textures.map((t, i) => {
            // One the site hasn't: said so (drawn white).
            if (!t.picture) {
                return h('div.viewer-slot', {}, h('div.text-muted.viewer-slot-head', {}, t.path),
                    h('div.tiles.small', {}, h('span.tile.missing', {'data-tip': tr(/teamcolor/i.test(t.path) ? 'Цвет игрока' : 'Этой текстуры на сайте нет: не нарисована')}, h('span.tile-pic', {}, icon('image')), h('span.tile-title', {}, t.path.split(/[\\/]/).pop()))))
            }
            const chosen = picked.get(t.key) ?? t.key
            const tile = (x, original) => h(`button.tile${x.key === chosen ? '.chosen' : ''}`, {
                type: 'button',
                'data-tip': original ? (named(t) ?? placed(t, i)) : x.title || placed(t, i),
                onclick: async () => {
                    if (original) picked.delete(t.key)
                    else picked.set(t.key, x.key)
                    keepSkins(picked)
                    onSkin?.(picked)
                    slotsShown()
                    await put(i, whole(x))
                },
            }, h('span.tile-pic', {}, h('img', {src: x.picture, alt: '', loading: 'lazy'})), h('span.tile-title', {}, original ? (named(t) ?? placed(t, i).split(/[\\/]/).pop()) : x.title || '…'))
            // The page of the one drawn: where else it's worn, what's like it.
            // Its post, if it has one of its own; else its key's (texture.mjs).
            const its = chosen === t.key ? t.post : t.variants?.find(v => v.key === chosen)
            const to = its?.id && (chosen === t.key ? its.kind === 'texture' : its.kind !== 'model') ? `/post/${its.id}` : `/texture/${chosen}`
            return h('div.viewer-slot', {},
                h('div.text-muted.viewer-slot-head', {}, placed(t, i), ...(t.models > COMMON ? [` · ${tr('в моделях: {n}', {n: t.models})}`] : []), ...(location.pathname !== to ? [' · ', h('a', {href: to}, tr('где используется'))] : [])),
                h('div.tiles.small', {}, tile(t, true), ...(t.variants ?? []).map(v => tile(v, false))))
        })
        // Its own first; the common ones after, folded (unless one is changed, or they're all it has).
        const common = i => state.info.textures[i].models > COMMON && !picked.has(state.info.textures[i].key)
        const [own, rest] = [all.filter((_, i) => !common(i)), all.filter((_, i) => common(i))]
        const open = !own.length || slots.querySelector('details')?.open
        slots.replaceChildren(...own, ...(rest.length ? [h('details.viewer-common', open ? {open: true} : {}, h('summary.text-muted', {}, tr('Общие текстуры: {n}', {n: rest.length})), h('div.viewer-slots', {}, ...rest))] : []))
    }

    /** The model at the animation `seq` (a number; `portrait`; none: its Stand). */
    let turn = 0
    const show = seq => loading(brought(seq, ++turn))
    const brought = async (seq, mine) => {
        const to = await on
        // (Its variants named too: one picked that nobody posted is drawn all the same.)
        const skin = [...picked].map(([a, b]) => `${a}~${b}`).join(',')
        const [{info, msg}, under] = await Promise.all([
            taken(`/api/assets/${key}/view?seq=${to ? -1 : seq}${worn && `&${worn}`}${skin && `&skin=${skin}`}`, picked),
            to && taken(`/api/assets/${to.key}/view?seq=${seq === '' ? to.seq ?? -1 : seq}${to.worn && `&${to.worn}`}&at=${encodeURIComponent(to.at)}`, new Map()),
        ])
        // Another animation asked for meanwhile: that one's shown.
        if (mine !== turn) return
        state.objects ??= new EditorObjects.Objects(gl)
        state.objects.set(msg)
        // The one model where it is, in red's colour (the server's instance).
        state.objects.setInstances(msg.models.map(m => new Float32Array(m.instances)))
        if (under) {
            state.under ??= new EditorObjects.Objects(gl)
            state.under.set(under.msg)
            state.under.setInstances(under.msg.models.map(m => new Float32Array(m.instances)))
            state.at = under.info.at
            onPoints?.(under.info.points, under.info.at?.point ?? null)
        }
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
            const m = (under ?? {msg}).msg.models[0]
            if (m?.geosets.length) {
                state.bounds = under ? standing(m) : body(m)
                home()
            }
        }
        if (first) {
            onInfo?.(info)
            sequence.replaceChildren(...shown.sequences.map((s, i) => h('button.viewer-sequence', {type: 'button', role: 'option', onclick: () => {
                onSeq?.(i)
                show(i).catch(failed)
            }}, s.name)))
            slotsShown()
        }
        marked()
        // The one shown first in the list's sight (the page isn't moved).
        const one = first && sequence.children[state.seq]
        if (one) sequence.scrollTop = one.offsetTop - sequence.offsetTop - sequence.clientHeight / 2
        state.start = performance.now()
        state.paused = 0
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

    el.wear = () => {
        picked = skins()
        if (state.info) show(state.seq).catch(() => {})
    }

    // Turning about it, nearer and farther.
    let drag = null
    if (!small) canvas.addEventListener('pointerdown', e => {
        drag = {x: e.clientX, y: e.clientY}
        canvas.setPointerCapture(e.pointerId)
    })
    canvas.addEventListener('pointermove', e => {
        if (!drag) return
        state.yaw -= (e.clientX - drag.x) * 0.01
        state.pitch = Math.max(-1.5, Math.min(1.5, state.pitch + (e.clientY - drag.y) * 0.01))
        drag = {x: e.clientX, y: e.clientY}
    })
    canvas.addEventListener('pointerup', () => { drag = null })
    // The browser's menu not over the model (a drag with any button turns it).
    canvas.addEventListener('contextmenu', e => e.preventDefault())
    canvas.addEventListener('pointercancel', () => { drag = null })
    if (!small) canvas.addEventListener('wheel', e => {
        e.preventDefault()
        state.distance = Math.max(1, state.distance * Math.exp(e.deltaY * 0.001))
    }, {passive: false})
    if (!small) canvas.addEventListener('dblclick', () => {
        home()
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
        if (!state.visible || !state.objects) return
        const dpr = devicePixelRatio || 1
        const [w, hgt] = [Math.max(1, Math.round(canvas.clientWidth * dpr)), Math.max(1, Math.round(canvas.clientHeight * dpr))]
        if (canvas.width !== w || canvas.height !== hgt) [canvas.width, canvas.height] = [w, hgt]
        gl.viewport(0, 0, w, hgt)
        const bg = rgb(getComputedStyle(stage).backgroundColor)
        gl.clearColor(bg[0], bg[1], bg[2], 1)
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
        const {yaw, pitch, distance, target} = state
        const eye = [target[0] + Math.cos(pitch) * Math.cos(yaw) * distance, target[1] + Math.cos(pitch) * Math.sin(yaw) * distance, target[2] + Math.sin(pitch) * distance]
        const view = target.map((v, i) => v - eye[i])
        const l = Math.hypot(...view) || 1
        const forward = view.map(v => v / l)
        const rr = [forward[1], -forward[0], 0]
        const rl = Math.hypot(...rr) || 1
        const right = rr.map(v => v / rl)
        const up = [right[1] * forward[2] - right[2] * forward[1], right[2] * forward[0] - right[0] * forward[2], right[0] * forward[1] - right[1] * forward[0]]
        const {mat4} = EditorCamera
        const aspect = canvas.clientWidth / Math.max(canvas.clientHeight, 1)
        // (A model's camera says its field over the view's diagonal, as the game takes it.)
        const fov = state.diagonal ? state.diagonal / Math.hypot(1, aspect) : Math.PI / 3
        const projection = mat4.perspective(fov, aspect, Math.max(distance / 1000, 0.1), distance * 20 + 1000)
        const mvp = mat4.multiply(projection, mat4.lookAt(eye, target, [0, 0, 1]))
        const seconds = (state.playing ? performance.now() - state.start : state.paused) / 1000
        const camera = {right, up, forward, view: forward, eye, light: EditorObjects.headlight({forward, right, up})}
        if (state.under) {
            state.under.draw(mvp, seconds, camera, null, 12)
            if (!state.at) return
            // What's attached goes with its point, between the same frames; not seen when the point isn't.
            const {rows, fps, seen} = state.at
            const n = rows.length / 12
            const f = seconds * fps, i = Math.floor(f)
            if (seen && !seen[i % n]) return
            const row = k => rows.slice((k % n) * 12, (k % n) * 12 + 12)
            const its = attachedView(row(i), row(i + 1), f % 1, mvp, camera)
            if (its) state.objects.draw(its.mvp, seconds, its.camera, null, 12)
            return
        }
        state.objects.draw(mvp, seconds, camera, null, 12)
    }
    // Drawn only while it's on the screen; loaded when it first is.
    const seen = new IntersectionObserver(es => {
        state.visible = es.some(e => e.isIntersecting)
        if (state.visible && !state.info && !state.loading) {
            state.loading = true
            show(at).catch(failed)
        }
    })
    seen.observe(stage)
    requestAnimationFrame(draw)
    return el
}
