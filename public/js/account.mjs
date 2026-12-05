import {h, me, api} from './dom.mjs'
import {icon} from './icons.mjs'
import {listen} from './live.mjs'
import {t, locale} from './i18n.mjs'

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'short', timeStyle: 'short'})

const post = (path, body = '{}') => api(path, {method: 'POST', headers: {'Content-Type': 'application/json'}, body})

/** What happened, said: answered, or mentioned (who and what put in). */
const KIND = {reply: '{who} ответил(а) вам: {what}', mention: '{who} упомянул(а) вас в {what}'}

/**
 * The bell: how many notifications are unread (live, by /api/ws); a
 * click shows the newest, the unread marked; one followed is read, and
 * "Прочитать все" reads every one.
 */
/** The bell drawn last's listening stopped (it's drawn again). */
let stop = () => {}

function said(n) {
    // The sentence's order is the language's: who and what put in.
    const parts = t(KIND[n.kind] ?? '{who} {what}').split(/(\{who\}|\{what\})/)
    return parts.map(s => s === '{who}' ? h('b', {}, n.from.name) : s === '{what}' ? h('span.what', {}, `«${n.post?.title || t('посте')}»`) : s)
}

function bell() {
    const badge = h('span.badge', {hidden: true})
    const button = h('button.icon-button.bell', {type: 'button', 'data-tip': t('Уведомления'), 'aria-label': t('Уведомления'), 'aria-expanded': 'false'}, icon('bell'), badge)
    const readAll = h('button.read-all', {type: 'button', disabled: true}, t('Прочитать все'))
    const list = h('div.notifications-list')
    const panel = h('div.notifications.block', {hidden: true}, h('div.notifications-head', {}, h('span', {}, t('Уведомления')), readAll), list)
    const box = h('span.bell-box', {}, button, panel)
    const count = n => {
        badge.hidden = !n
        badge.textContent = n > 99 ? '99+' : String(n)
        button.setAttribute('aria-label', n ? t('Уведомления: {n} новых', {n}) : t('Уведомления'))
        readAll.disabled = !n
    }
    const item = n => {
        const a = h(`a.notification${n.read ? '' : '.unread'}`, {href: `/post/${n.post?.id ?? ''}`},
            h('img.avatar', {src: n.from.avatar, alt: '', width: 24, height: 24}),
            h('span', {}, ...said(n), h('span.text-muted', {}, ` · ${when(n.created)}`)))
        a.addEventListener('click', () => {
            if (a.classList.contains('unread')) post(`notifications/${n.id}/read`).catch(() => {})
            a.classList.remove('unread')
            close()
        })
        return a
    }
    const close = () => {
        panel.hidden = true
        button.setAttribute('aria-expanded', 'false')
    }
    button.addEventListener('click', async () => {
        if (!panel.hidden) return close()
        panel.hidden = false
        button.setAttribute('aria-expanded', 'true')
        list.replaceChildren(h('p.text-muted', {}, t('Загрузка…')))
        try {
            const v = await api('notifications')
            list.replaceChildren(...(v.items.length ? v.items.map(item) : [h('p.text-muted', {}, t('Пока ничего: здесь будет, когда вам ответят или вас упомянут (@имя).'))]))
            count(v.unread)
        } catch (e) {
            list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
        }
    })
    readAll.addEventListener('click', async () => {
        await post('notifications/read').catch(() => {})
        for (const a of list.querySelectorAll('.unread')) a.classList.remove('unread')
        count(0)
    })
    const outside = e => { if (!box.contains(e.target)) close() }
    addEventListener('click', outside)
    // Drawn again (the language changed): this one's listening stopped.
    stop = () => {
        offLive()
        removeEventListener('click', outside)
    }
    const offLive = listen(msg => {
        if (msg.type !== 'unread' && msg.type !== 'notification') return
        count(msg.unread ?? 0)
        // Open: the new one on top.
        if (msg.type === 'notification' && msg.item && !panel.hidden) {
            list.querySelector(':scope > p')?.remove()
            list.prepend(item(msg.item))
        }
    })
    return box
}

export async function account(box) {
    stop()
    const user = await me()
    if (!user) {
        box.replaceChildren(h('a.button', {href: `/api/auth/login?back=${encodeURIComponent(location.pathname + location.search)}`, 'data-tip': t('Войти через Discord')},
            icon('login'), h('span.label', {}, t('Войти через Discord'))))
        return
    }
    // (No admin's icon without rights: what's not there left out.)
    box.replaceChildren(...[
        bell(),
        h('a.me', {href: `/u/${encodeURIComponent(user.username || user.id)}`, 'data-tip': t('Моя страница')},
            h('img.avatar', {src: user.avatar, alt: '', width: 28, height: 28}),
            h('span.name', {}, user.name)),
        h('a.icon-button', {href: '/files', 'data-tip': t('Мои файлы'), 'aria-label': t('Мои файлы')}, icon('folder')),
        user.rights?.length || user.superadmin ? h('a.icon-button', {href: '/admin', 'data-tip': t('Управление'), 'aria-label': t('Управление')}, icon('shield')) : null,
        h('button.icon-button', {type: 'button', 'data-tip': t('Выйти'), 'aria-label': t('Выйти'), onclick: async () => {
            await fetch('/api/auth/logout', {method: 'POST'})
            location.reload()
        }}, icon('logout')),
    ].filter(Boolean))
}
