// The player's colour a model is drawn in (viewer.mjs): one of the game's
// or any other, in the address (`?team=0042ff`; none: red, the first
// player's). Its button: a swatch of the one in use; its press opens the
// game's colours and the browser's own picker for the rest.

import {h} from './dom.mjs'
import {t as tr} from './i18n.mjs'

/** The players' colours, in the game's order (the extension's viewer has the same). */
export const TEAMS = [
    ['Красный', 'ff0303'], ['Синий', '0042ff'], ['Бирюзовый', '1ce6b9'], ['Фиолетовый', '540081'],
    ['Жёлтый', 'fffc01'], ['Оранжевый', 'feba0e'], ['Зелёный', '20c000'], ['Розовый', 'e55bb0'],
    ['Серый', '959697'], ['Голубой', '7ebff1'], ['Тёмно-зелёный', '106246'], ['Коричневый', '4e2a04'],
]

/** The colour in the address, as `rrggbb`. */
export function team() {
    const s = new URLSearchParams(location.search).get('team')?.toLowerCase() ?? ''
    return /^[0-9a-f]{6}$/.test(s) ? s : TEAMS[0][1]
}

/** It as the renderer takes it: RGB 0–1. */
export const teamRgb = () => [0, 2, 4].map(i => parseInt(team().slice(i, i + 2), 16) / 255)

function keep(colour) {
    const u = new URL(location.href)
    if (colour === TEAMS[0][1]) u.searchParams.delete('team')
    else u.searchParams.set('team', colour)
    history.replaceState(history.state, '', u)
}

/** The button and its list: an element; `onPick` told a colour was picked (it's in the address by then). */
export function teamPicker(onPick) {
    const name = tr('Цвет игрока')
    const button = h('button.icon-button.small.team-button', {type: 'button', 'aria-label': name, 'data-tip': name, 'aria-haspopup': 'dialog'}, h('span.team-swatch'))
    const other = h('input', {type: 'color'})
    const pick = colour => {
        keep(colour)
        show()
        onPick()
    }
    const tiles = TEAMS.map(([said, colour]) => h('button.team-colour', {type: 'button', 'aria-label': tr(said), 'data-tip': tr(said), onclick: () => {
        pick(colour)
        menu.hidePopover()
    }}))
    const menu = h('div.team-menu', {popover: 'auto', role: 'dialog', 'aria-label': name},
        h('div.team-colours', {}, ...tiles),
        h('label.team-other', {}, other, tr('Другой цвет')))
    // (Not by a `style` attribute: the page's policy may refuse it.)
    tiles.forEach((b, i) => b.style.setProperty('--team', `#${TEAMS[i][1]}`))
    // (As it's moved over the picker: the model at once.)
    other.addEventListener('input', () => pick(other.value.slice(1)))
    button.popoverTargetElement = menu
    menu.addEventListener('toggle', e => {
        button.setAttribute('aria-expanded', String(e.newState === 'open'))
        if (e.newState !== 'open') return
        const at = button.getBoundingClientRect(), {offsetWidth: w, offsetHeight: tall} = menu
        const below = at.bottom + 6
        menu.style.top = `${below + tall <= innerHeight - 4 ? below : Math.max(4, at.top - tall - 6)}px`
        menu.style.left = `${Math.max(4, Math.min(at.left, innerWidth - w - 4))}px`
        ;(tiles.find(b => b.getAttribute('aria-pressed') === 'true') ?? other).focus()
    })
    const show = () => {
        const now = team()
        button.style.setProperty('--team', `#${now}`)
        other.value = `#${now}`
        tiles.forEach((b, i) => b.setAttribute('aria-pressed', String(TEAMS[i][1] === now)))
    }
    show()
    return h('div.team', {hidden: true}, button, menu)
}
