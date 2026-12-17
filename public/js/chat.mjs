// The chat, the page's right column (a drawer where it's narrower): the
// site's rooms on the live connection (live.mjs, src/chat.rs). Everyone's
// (`global`) always; a map's (`map:<post id>`) while its post is shown,
// shown then. Read by anyone; said by the signed in. A room's new lines
// counted on its tab while another's shown, on the chat's buttons while
// the chat is closed.
import {h, me} from './dom.mjs'
import {icon} from './icons.mjs'
import {listen, send} from './live.mjs'
import {t, locale} from './i18n.mjs'

/** Where the chat is a column of its own (wider: a drawer). */
const wide = matchMedia('(min-width: 1200px)')

/** @type {{id: string, name: () => string}[]} the rooms joined, everyone's first. */
const rooms = [{id: 'global', name: () => t('Общий')}]
/** Each room's lines, its new ones not seen. */
const lines = new Map()
const unread = new Map()
let shown = 'global'
let box = null
let log, tabs, form, input
let closedNew = 0

/** The server's reasons, in the reader's words. */
const ERRORS = {'sign in': 'Войдите, чтобы писать.', 'one line a second': 'Не чаще строки в секунду.', 'no such map': 'Нет такой карты.'}

const at = ms => new Date(ms).toLocaleTimeString(locale(), {hour: '2-digit', minute: '2-digit'})

/** Whether the chat's on the screen. */
const seen = () => wide.matches || document.body.classList.contains('chat-open')

function line(l) {
    if (l.error) return h('div.chat-line.chat-error', {}, l.error)
    return h('div.chat-line', {},
        h('span.chat-at.text-muted', {}, l.at ? at(l.at) : ''),
        l.user ? h('a.chat-name', {href: `/u/${encodeURIComponent(l.user)}`}, l.name) : h('b.chat-name', {}, l.name),
        ' ', h('span.chat-text', {}, l.text))
}

function drawTabs() {
    tabs.replaceChildren(...rooms.map(r => {
        const n = unread.get(r.id) ?? 0
        return h(`button.chat-tab${r.id === shown ? '.on' : ''}`, {type: 'button', onclick: () => show(r.id)},
            h('span.chat-tab-name', {}, r.name()), n ? h('span.badge', {}, n > 99 ? '99+' : String(n)) : null)
    }))
}

function drawLog() {
    const list = lines.get(shown)
    log.replaceChildren(...(list?.length ? list.map(line) : [list ? h('p.text-muted', {}, t('Пока тихо: напишите первым.')) : h('div.loading-line', {role: 'progressbar', 'aria-label': t('Загрузка…')})]))
    log.scrollTop = log.scrollHeight
}

function drawBadges() {
    for (const b of document.querySelectorAll('.open-chat .badge')) {
        b.hidden = !closedNew
        b.textContent = closedNew > 99 ? '99+' : String(closedNew)
    }
}

function show(id) {
    shown = id
    unread.delete(id)
    drawTabs()
    drawLog()
}

function got(msg) {
    if (msg.type === 'open') {
        for (const r of rooms) send({type: 'join', room: r.id})
        return
    }
    if (msg.type === 'chat_error') {
        if (!lines.has(msg.room)) return
        lines.get(msg.room).push({error: t(ERRORS[msg.error] ?? msg.error)})
        if (msg.room === shown) drawLog()
        return
    }
    if (msg.type !== 'chat' || !rooms.some(r => r.id === msg.room)) return
    if (msg.history) {
        lines.set(msg.room, msg.lines)
    } else {
        const list = lines.get(msg.room) ?? []
        list.push(...msg.lines)
        if (list.length > 200) list.splice(0, list.length - 200)
        lines.set(msg.room, list)
        if (msg.room !== shown) unread.set(msg.room, (unread.get(msg.room) ?? 0) + msg.lines.length)
        if (!seen()) closedNew += msg.lines.length
        drawBadges()
    }
    if (msg.room === shown) {
        // Kept at the end only if it was there (one reading back isn't moved).
        const end = log.scrollHeight - log.scrollTop - log.clientHeight < 40
        const top = log.scrollTop
        drawLog()
        if (!end && !msg.history) log.scrollTop = top
    }
    drawTabs()
}

/** The chat's opened (a drawer): its new lines seen. */
export function chatSeen() {
    closedNew = 0
    drawBadges()
    log?.scrollTo(0, log.scrollHeight)
}

/**
 * A map's room while its post is shown (shown at once); none: it's left
 * (another page).
 */
export function chatMap(id, title) {
    const old = rooms.findIndex(r => r.id.startsWith('map:'))
    const room = id ? `map:${id}` : null
    if (old >= 0 && rooms[old].id === room) return
    if (old >= 0) {
        const gone = rooms.splice(old, 1)[0].id
        send({type: 'leave', room: gone})
        lines.delete(gone)
        unread.delete(gone)
        if (shown === gone) shown = 'global'
    }
    if (room) {
        rooms.push({id: room, name: () => t('Карта: {name}', {name: title})})
        send({type: 'join', room})
        shown = room
    }
    if (box) {
        drawTabs()
        drawLog()
    }
}

/** The chat drawn in its column (again: the language changed). */
export async function chat(el) {
    box = el
    tabs = h('div.chat-tabs')
    log = h('div.chat-log', {'aria-live': 'polite'})
    const user = await me({page: false})
    if (user) {
        input = h('input.chat-input', {type: 'text', maxlength: 500, placeholder: t('Написать…'), 'aria-label': t('Написать…')})
        form = h('form.chat-form', {}, input, h('button.icon-button', {type: 'submit', 'data-tip': t('Отправить'), 'aria-label': t('Отправить')}, icon('send')))
        form.addEventListener('submit', e => {
            e.preventDefault()
            const text = input.value.trim()
            if (!text) return
            send({type: 'say', room: shown, text})
            input.value = ''
        })
    } else {
        form = h('p.chat-form.text-muted', {}, h('a', {href: `/api/auth/login?back=${encodeURIComponent(location.pathname + location.search)}`}, t('Войдите')), ' ', t('чтобы писать в чат.'))
    }
    el.replaceChildren(h('div.chat-head', {}, h('b', {}, t('Чат')), h('button.icon-button.close-chat', {type: 'button', 'data-tip': t('Закрыть'), 'aria-label': t('Закрыть')}, icon('close'))), tabs, log, form)
    drawTabs()
    drawLog()
}

let listening = false
/** Listening on the live connection (once). */
export function chatStart() {
    if (listening) return
    listening = true
    listen(got)
}
