// The theme's switch: three buttons together, light, the system's, dark
// (theme.js's mode), the one in use pressed. In the top and on /settings.
import {icon} from './icons.mjs'

const MODES = [['light', 'sun', 'Светлая'], ['auto', 'auto', 'Как в системе'], ['dark', 'moon', 'Тёмная']]

export class ThemeSwitch extends HTMLElement {
    /** @type {() => void} */ #off

    connectedCallback() {
        this.setAttribute('role', 'group')
        this.setAttribute('aria-label', 'Тема')
        const buttons = MODES.map(([mode, name, tip]) => {
            const b = document.createElement('button')
            b.type = 'button'
            b.dataset.tip = tip
            b.setAttribute('aria-label', tip)
            b.append(icon(name))
            b.addEventListener('click', () => { window.Theme.mode = mode })
            return b
        })
        this.replaceChildren(...buttons)
        const show = () => buttons.forEach((b, i) => b.setAttribute('aria-pressed', String(MODES[i][0] === window.Theme.mode)))
        this.#off = window.Theme.listen(show)
        show()
    }

    disconnectedCallback() {
        this.#off?.()
    }
}

customElements.define('theme-switch', ThemeSwitch)
