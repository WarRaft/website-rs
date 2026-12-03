// The language's switch in the top: three buttons together, RU, EN, 中,
// the one in use pressed; a click shows the site in it at once (i18n.mjs).
import {LANGS, lang, setLang, onLang, t} from './i18n.mjs'

export class LangSwitch extends HTMLElement {
    /** @type {() => void} */ #off

    connectedCallback() {
        this.setAttribute('role', 'group')
        const buttons = LANGS.map(([code, label, name]) => {
            const b = document.createElement('button')
            b.type = 'button'
            b.lang = code
            b.textContent = label
            b.dataset.tip = name
            b.setAttribute('aria-label', name)
            b.addEventListener('click', () => setLang(code))
            return b
        })
        this.replaceChildren(...buttons)
        const show = () => {
            this.setAttribute('aria-label', t('Язык'))
            buttons.forEach((b, i) => b.setAttribute('aria-pressed', String(LANGS[i][0] === lang)))
        }
        this.#off = onLang(show)
        show()
    }

    disconnectedCallback() {
        this.#off?.()
    }
}

customElements.define('lang-switch', LangSwitch)
