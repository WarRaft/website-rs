// /notifications: what happened to the user (answered, mentioned), the
// newest first, the unread marked; one followed is read, "Прочитать все"
// reads every one; a new one comes in on top (live, by /api/ws).
import {ownHeader} from './user.mjs'
import {h, me, api} from '../dom.mjs'
import {listen} from '../live.mjs'
import {t, locale} from '../i18n.mjs'

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'short', timeStyle: 'short'})
const post = (path, body = '{}') => api(path, {method: 'POST', headers: {'Content-Type': 'application/json'}, body})

/** What happened, said: answered, or mentioned (who and what put in). */
const KIND = {reply: '{who} ответил(а) вам: {what}', mention: '{who} упомянул(а) вас в {what}'}

function said(n) {
    // The sentence's order is the language's: who and what put in.
    const parts = t(KIND[n.kind] ?? '{who} {what}').split(/(\{who\}|\{what\})/)
    return parts.map(s => s === '{who}' ? h('b', {}, n.from.name) : s === '{what}' ? h('span.what', {}, `«${n.post?.title || t('посте')}»`) : s)
}

/** The page drawn last's listening stopped (another page, or drawn again). */
let stop = () => {}

export async function notificationsPage(main) {
    stop()
    document.title = `${t('Уведомления')} · WarRaft`
    await ownHeader(main, 'notifications')
    const user = await me()
    if (!user) {
        main.append(h('h1', {}, t('Уведомления')), h('p.text-muted', {}, t('Войдите, чтобы видеть уведомления.')))
        return
    }
    const readAll = h('button.read-all', {type: 'button', disabled: true}, t('Прочитать все'))
    const list = h('div.notifications-list.block')
    main.append(h('div.page-head', {}, h('h1', {}, t('Уведомления')), readAll), list)
    const item = n => {
        const a = h(`a.notification${n.read ? '' : '.unread'}`, {href: `/post/${n.post?.id ?? ''}`},
            h('img.avatar', {src: n.from.avatar, alt: '', width: 24, height: 24}),
            h('span', {}, ...said(n), h('span.text-muted', {}, ` · ${when(n.created)}`)))
        a.addEventListener('click', () => {
            if (a.classList.contains('unread')) post(`notifications/${n.id}/read`).catch(() => {})
            a.classList.remove('unread')
        })
        return a
    }
    const empty = () => h('p.text-muted', {}, t('Пока ничего: здесь будет, когда вам ответят или вас упомянут (@имя).'))
    list.replaceChildren(h('p.text-muted', {}, t('Загрузка…')))
    try {
        const v = await api('notifications')
        list.replaceChildren(...(v.items.length ? v.items.map(item) : [empty()]))
        readAll.disabled = !v.unread
    } catch (e) {
        list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
    }
    readAll.addEventListener('click', async () => {
        await post('notifications/read').catch(() => {})
        for (const a of list.querySelectorAll('.unread')) a.classList.remove('unread')
        readAll.disabled = true
    })
    const off = listen(msg => {
        if (!main.isConnected || !main.contains(list)) return stop()
        if (msg.type === 'unread') readAll.disabled = !msg.unread
        if (msg.type === 'notification' && msg.item) {
            list.querySelector(':scope > p')?.remove()
            list.prepend(item(msg.item))
            readAll.disabled = false
        }
    })
    stop = () => {
        off()
        stop = () => {}
    }
}
