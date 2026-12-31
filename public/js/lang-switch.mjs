// The language's switch (the menu's foot, /settings): a button with the
// one in use, its press opens the list of them all, above it (below where
// there's no room); a pick shows the site in it at once (i18n.mjs). A list,
// not a row of buttons: there's room for more languages. It's a popover:
// over everything, shut by a press outside and by Escape.
import {LANGS, lang, setLang, onLang, t} from './i18n.mjs'
import {icon} from './icons.mjs'

export class LangSwitch extends HTMLElement {
    /** @type {() => void} */ #off

    connectedCallback() {
        const label = document.createElement('span')
        const button = document.createElement('button')
        button.type = 'button'
        button.className = 'lang-button'
        button.setAttribute('aria-haspopup', 'menu')
        button.append(label, icon('up'))
        const menu = document.createElement('div')
        menu.className = 'lang-menu'
        menu.popover = 'auto'
        menu.setAttribute('role', 'menu')
        const items = LANGS.map(([code, short, name]) => {
            const b = document.createElement('button')
            b.type = 'button'
            b.lang = code
            b.setAttribute('role', 'menuitemradio')
            const mark = document.createElement('span')
            mark.className = 'lang-short'
            mark.textContent = short
            b.append(mark, name)
            b.addEventListener('click', () => {
                menu.hidePopover()
                setLang(code)
            })
            return b
        })
        menu.append(...items)
        button.popoverTargetElement = menu
        menu.addEventListener('toggle', e => {
            button.setAttribute('aria-expanded', String(e.newState === 'open'))
            if (e.newState !== 'open') return
            const at = button.getBoundingClientRect(), {offsetWidth: w, offsetHeight: tall} = menu
            const above = at.top - tall - 6
            menu.style.top = `${above >= 4 ? above : at.bottom + 6}px`
            menu.style.left = `${Math.max(4, Math.min(at.left, innerWidth - w - 4))}px`
            items.find(b => b.lang === lang)?.focus()
        })
        menu.addEventListener('keydown', e => {
            // (Escape shuts the list alone, not the drawer it's in.)
            if (e.key === 'Escape') e.stopPropagation()
            const step = {ArrowDown: 1, ArrowUp: -1}[e.key]
            if (!step) return
            e.preventDefault()
            items[(items.indexOf(document.activeElement) + step + items.length) % items.length].focus()
        })
        this.replaceChildren(button, menu)
        const show = () => {
            const [, short, name] = LANGS.find(([c]) => c === lang)
            label.textContent = short
            button.setAttribute('aria-label', `${t('Язык')}: ${name}`)
            button.dataset.tip = `${t('Язык')}: ${name}`
            menu.setAttribute('aria-label', t('Язык'))
            items.forEach(b => b.setAttribute('aria-checked', String(b.lang === lang)))
        }
        this.#off = onLang(show)
        show()
    }

    disconnectedCallback() {
        this.#off?.()
    }
}

customElements.define('lang-switch', LangSwitch)
