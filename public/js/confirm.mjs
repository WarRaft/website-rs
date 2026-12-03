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
 * same anchor asked again: shut. Escape or "Cancel": shut.
 * @param {Element} anchor
 * @param {{question: string, details?: (string | Node)[], action: () => Promise<void>}} o
 */
export function confirmUnder(anchor, o) {
    const again = open?.anchor === anchor
    open?.shut()
    if (again) return
    const error = h('p.confirm-error', {hidden: true})
    const cancel = h('button', {type: 'button'}, t('Отмена'))
    const go = h('button.danger', {type: 'button'}, icon('trash'), ' ', t('Удалить'))
    const panel = h('div.confirm', {role: 'alertdialog', 'aria-label': o.question},
        h('div.confirm-inner', {},
            h('p.confirm-question', {}, o.question),
            ...(o.details ?? []).map(d => h('p.confirm-details', {}, d)),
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
            await o.action()
            shut()
        } catch (e) {
            error.textContent = e.message
            error.hidden = false
            go.disabled = cancel.disabled = false
        }
    })
    anchor.after(panel)
    anchor.classList.add('confirming')
    open = {anchor, panel, shut}
    requestAnimationFrame(() => requestAnimationFrame(() => panel.classList.add('shown')))
    cancel.focus({preventScroll: true})
    panel.scrollIntoView({block: 'nearest', behavior: 'smooth'})
}
