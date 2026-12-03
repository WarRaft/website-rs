// The theme's switch: three buttons together, light, the system's, dark
// (theme.js's mode), the one in use pressed. In the top and on /settings.
import {icon} from './icons.mjs'
import {t, onLang} from './i18n.mjs'

const MODES = [['light', 'sun', 'Светлая'], ['auto', 'auto', 'Как в системе'], ['dark', 'moon', 'Тёмная']]

export class ThemeSwitch extends HTMLElement {
    /** @type {() => void} */ #off
    /** @type {() => void} */ #offLang

    connectedCallback() {
        this.setAttribute('role', 'group')
        const buttons = MODES.map(([mode, name]) => {
            const b = document.createElement('button')
            b.type = 'button'
            b.append(icon(name))
            b.addEventListener('click', () => { window.Theme.mode = mode })
            return b
        })
        this.replaceChildren(...buttons)
        const show = () => buttons.forEach((b, i) => b.setAttribute('aria-pressed', String(MODES[i][0] === window.Theme.mode)))
        this.#off = window.Theme.listen(show)
        show()
        // Its words in the page's language.
        const words = () => {
            this.setAttribute('aria-label', t('Тема'))
            buttons.forEach((b, i) => {
                b.dataset.tip = t(MODES[i][2])
                b.setAttribute('aria-label', t(MODES[i][2]))
            })
        }
        this.#offLang = onLang(words)
        words()
    }

    disconnectedCallback() {
        this.#off?.()
        this.#offLang?.()
    }
}

customElements.define('theme-switch', ThemeSwitch)
