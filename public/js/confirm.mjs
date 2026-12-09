// Asking before something is deleted: no browser dialog, a panel of our
// own that slides out right under what's to go (a file's line, a post),
// saying what it is; its look the "danger" one, unlike any block of the
// page whatever its colours (main.css `.confirm`).

import {h} from './dom.mjs'
import {icon} from './icons.mjs'
import {t} from './i18n.mjs'

/** The open one: one at a time (another asked: this one shut). */
let open = null

/**
 * A panel under `anchor` asking `question` (`details`: what it is, what
 * follows); `action` run on "Delete" (its error shown in the panel). The
 * same anchor asked again: shut. Escape or "Cancel": shut. `text`: a
 * text asked too (its placeholder; `action` gets it, sent only with some);
 * `button`: another than "Delete" (`{icon, label}`, not the danger look).
 * @param {Element} anchor
 * @param {{question: string, details?: (string | Node)[], text?: string, button?: {icon: string, label: string}, action: (text: string) => Promise<void>}} o
 */
export function confirmUnder(anchor, o) {
    const again = open?.anchor === anchor
    open?.shut()
    if (again) return
    const error = h('p.confirm-error', {hidden: true})
    const cancel = h('button', {type: 'button'}, t('Отмена'))
    const go = o.button ? h('button', {type: 'button'}, icon(o.button.icon), ' ', o.button.label) : h('button.danger', {type: 'button'}, icon('trash'), ' ', t('Удалить'))
    const text = o.text ? h('textarea.confirm-text', {rows: 3, maxlength: 2000, placeholder: o.text}) : null
    if (text) {
        go.disabled = true
        text.addEventListener('input', () => (go.disabled = !text.value.trim()))
    }
    const panel = h('div.confirm', {role: 'alertdialog', 'aria-label': o.question},
        h('div.confirm-inner', {},
            h('p.confirm-question', {}, o.question),
            ...(o.details ?? []).map(d => h('p.confirm-details', {}, d)),
            text,
            error,
            h('div.confirm-buttons', {}, go, cancel)))
    const shut = () => {
        if (open?.panel === panel) open = null
        panel.classList.remove('shown')
        panel.addEventListener('transitionend', () => panel.remove(), {once: true})
        // No transition (reduced motion): gone at once.
        setTimeout(() => panel.remove(), 400)
        anchor.classList.remove('confirming')
    }
    cancel.addEventListener('click', shut)
    panel.addEventListener('keydown', e => {
        if (e.key === 'Escape') shut()
    })
    go.addEventListener('click', async () => {
        go.disabled = cancel.disabled = true
        try {
            await o.action(text?.value.trim() ?? '')
            shut()
        } catch (e) {
            error.textContent = e.message
            error.hidden = false
            go.disabled = cancel.disabled = false
            if (text && !text.value.trim()) go.disabled = true
        }
    })
    anchor.after(panel)
    anchor.classList.add('confirming')
    open = {anchor, panel, shut}
    requestAnimationFrame(() => requestAnimationFrame(() => panel.classList.add('shown')))
    ;(text ?? cancel).focus({preventScroll: true})
    panel.scrollIntoView({block: 'nearest', behavior: 'smooth'})
}
