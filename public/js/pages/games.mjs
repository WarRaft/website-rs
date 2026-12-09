// Games: the one list where people look for what to play (/api/maps, the
// launcher's list too): the maps as tiles over the whole page, the games
// hosted from each on them, live (the site's connection: `games` as they
// change). Searched (words), filtered (players, melee or custom), only the
// hosted ones by the switch; what's asked is in the address (?q= …).
import {h} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {listen, send} from '../live.mjs'
import {listHead, remember} from '../list-head.mjs'
import {t} from '../i18n.mjs'

const PAGE = 60
const PLAYERS = [['', 'Любое'], ['1-2', '1–2'], ['3-4', '3–4'], ['5-8', '5–8'], ['9-24', '9+']]
const LAYOUTS = [['', 'Любой'], ['melee', 'Мили'], ['custom', 'Свои силы']]

/** The page shown last's listening stopped (another page drawn). */
let stop = () => {}

/** A game on a tile: its name, its host, how full, its state. */
function gameLine(g) {
    const state = g.lobby !== 'go' ? t('Лобби {n}/{of}', {n: g.taken, of: g.slots}) : t('Идёт')
    return h('div.tile-game', {}, h('span.dot'), h('span.tile-game-name', {}, g.name), h('span.text-muted', {}, state))
}

function tile(m) {
    const pic = m.preview ?? m.minimap
    const players = m.map?.players
    const box = h('a.tile', {href: `/post/${m.post}`, 'data-post': m.post},
        h('div.tile-pic', {},
            pic ? h('img', {src: pic, alt: '', loading: 'lazy'}) : h('div.tile-blank', {}, icon('map')),
            h('span.tile-hosted', {hidden: true}),
            players ? h('span.tile-players', {}, icon('user'), String(players)) : null),
        h('div.tile-title', {}, m.title ?? m.map?.name ?? m.file_name),
        h('div.tile-meta.text-muted', {}, [m.author, m.map ? (m.map.layout === 'melee' ? t('Мили') : t('Свои силы')) : null].filter(Boolean).join(' · ')),
        h('div.tile-games'))
    hostedOn(box, m.games ?? [])
    return box
}

/** A tile's games drawn (its badge, its lines). */
function hostedOn(box, games) {
    const badge = box.querySelector('.tile-hosted')
    badge.hidden = !games.length
    badge.replaceChildren(h('span.dot'), games.length === 1 ? t('Хостится') : t('Игр: {n}', {n: games.length}))
    box.querySelector('.tile-games').replaceChildren(...games.slice(0, 3).map(gameLine))
    box.classList.toggle('hosted', games.length > 0)
}

export async function games(main) {
    stop()
    document.title = `${t('Игры')} · WarRaft`
    main.classList.add('wide')
    const ask = new URLSearchParams(location.search)
    // The words: the menu's head's (list-head.mjs).
    let words = ask.get('q') ?? ''
    const select = (opts, now) => h('select', {}, ...opts.map(([v, name]) => h('option', {value: v, selected: v === now}, t(name))))
    const players = select(PLAYERS, ask.get('players') ?? '')
    const layout = select(LAYOUTS, ask.get('layout') ?? '')
    const hosted = h('input', {type: 'checkbox', role: 'switch', checked: ask.get('hosted') === '1'})
    const filtersOn = () => players.value || layout.value
    const filterButton = h('button.filters-button', {type: 'button', 'aria-expanded': 'false'}, icon('palette'), h('span.label', {}, t('Фильтры')))
    const filters = h('div.filters.block', {hidden: true},
        h('label', {}, h('span', {}, t('Игроков')), players),
        h('label', {}, h('span', {}, t('Тип')), layout))
    filterButton.addEventListener('click', () => {
        filters.hidden = !filters.hidden
        filterButton.setAttribute('aria-expanded', String(!filters.hidden))
    })
    const bar = h('div.games-bar', {}, filterButton,
        h('label.switch', {}, hosted, h('span.switch-track'), h('span', {}, t('Только хостящиеся'))))
    const grid = h('div.tiles')
    const said = h('p.text-muted')
    const more = h('button.more', {type: 'button', hidden: true}, t('Ещё'))
    const head = h('div')
    main.replaceChildren(head, filters, said, grid, more)

    let shown = 0
    let asking = 0
    /** Hosted posts last seen (a new set: the list asked again, the hosted first). */
    let hostedPosts = null
    const params = () => {
        const p = new URLSearchParams()
        if (words.trim()) p.set('q', words.trim())
        if (players.value) p.set('players', players.value)
        if (layout.value) p.set('layout', layout.value)
        if (hosted.checked) p.set('hosted', '1')
        return p
    }
    /** The list asked (again: `keep` as many as shown). */
    const load = async (append = false, keep = 0) => {
        const p = params()
        history.replaceState(history.state, '', `/games${p.size ? `?${p}` : ''}`)
        remember()
        filterButton.classList.toggle('on', !!filtersOn())
        p.set('offset', String(append ? shown : 0))
        p.set('limit', String(Math.max(PAGE, keep)))
        const n = ++asking
        if (!append && !keep) said.textContent = t('Загрузка…')
        let v
        try {
            const r = await fetch(`/api/maps?${p}`)
            if (!r.ok) throw new Error(r.statusText)
            v = await r.json()
        } catch (_) {
            if (n === asking) said.textContent = t('Не удалось получить список карт.')
            return
        }
        if (n !== asking || !main.isConnected) return
        const tiles = v.maps.map(tile)
        if (append) grid.append(...tiles)
        else grid.replaceChildren(...tiles)
        shown = append ? shown + tiles.length : tiles.length
        more.hidden = shown >= v.total
        said.textContent = v.total ? '' : hosted.checked ? t('Сейчас ничего не хостится. Игры создают в wc3-launcher.') : t('Ничего не нашлось.')
    }
    for (const el of [players, layout, hosted]) el.addEventListener('change', () => load())
    more.addEventListener('click', () => load(true))
    await listHead(head, {title: t('Игры'), placeholder: t('Поиск карт…'), extra: bar, show: s => {
        words = s.q
        return load()
    }})

    // Live: each tile's games as they change; the hosted ones' set changed,
    // the list asked again (they come first, the switch's are those).
    let again = 0
    const off = listen(msg => {
        if (msg.type === 'open') return send({type: 'watch', games: true, game: null})
        if (msg.type !== 'games') return
        const by = new Map()
        for (const g of msg.games) if (g.post) by.set(g.post, [...(by.get(g.post) ?? []), g])
        const set = [...by.keys()].sort().join()
        if (hostedPosts !== null && set !== hostedPosts) {
            clearTimeout(again)
            again = setTimeout(() => load(false, shown), 300)
        }
        hostedPosts = set
        for (const box of grid.querySelectorAll('.tile')) hostedOn(box, by.get(box.dataset.post) ?? [])
    })
    stop = () => {
        off()
        send({type: 'watch', games: false, game: null})
        stop = () => {}
    }
}

/** Another page drawn: the games no longer watched. */
export function gamesLeft() {
    stop()
}
