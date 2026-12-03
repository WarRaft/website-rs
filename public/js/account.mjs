import {h, me, api} from './dom.mjs'
import {icon} from './icons.mjs'
import {listen} from './live.mjs'

const when = ms => new Date(ms).toLocaleString('ru', {dateStyle: 'short', timeStyle: 'short'})

const post = (path, body = '{}') => api(path, {method: 'POST', headers: {'Content-Type': 'application/json'}, body})

/** What happened, said: answered, or mentioned. */
const KIND = {reply: ' ответил(а) вам: ', mention: ' упомянул(а) вас в '}

/**
 * The bell: how many notifications are unread (live, by /api/ws); a
 * click shows the newest, the unread marked; one followed is read, and
 * "Прочитать все" reads every one.
 */
function bell() {
    const badge = h('span.badge', {hidden: true})
    const button = h('button.icon-button.bell', {type: 'button', 'data-tip': 'Уведомления', 'aria-label': 'Уведомления', 'aria-expanded': 'false'}, icon('bell'), badge)
    const readAll = h('button.read-all', {type: 'button', disabled: true}, 'Прочитать все')
    const list = h('div.notifications-list')
    const panel = h('div.notifications.block', {hidden: true}, h('div.notifications-head', {}, h('span', {}, 'Уведомления'), readAll), list)
    const box = h('span.bell-box', {}, button, panel)
    const count = n => {
        badge.hidden = !n
        badge.textContent = n > 99 ? '99+' : String(n)
        button.setAttribute('aria-label', n ? `Уведомления: ${n} новых` : 'Уведомления')
        readAll.disabled = !n
    }
    const item = n => {
        const a = h(`a.notification${n.read ? '' : '.unread'}`, {href: `/post/${n.post?.id ?? ''}`},
            h('img.avatar', {src: n.from.avatar, alt: '', width: 24, height: 24}),
            h('span', {}, h('b', {}, n.from.name), KIND[n.kind] ?? ' ', h('span.what', {}, `«${n.post?.title || 'посте'}»`),
                h('span.text-muted', {}, ` · ${when(n.created)}`)))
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
        list.replaceChildren(h('p.text-muted', {}, 'Загрузка…'))
        try {
            const v = await api('notifications')
            list.replaceChildren(...(v.items.length ? v.items.map(item) : [h('p.text-muted', {}, 'Пока ничего: здесь будет, когда вам ответят или вас упомянут (@имя).')]))
            count(v.unread)
        } catch (e) {
            list.replaceChildren(h('p.text-muted', {}, `Не удалось загрузить: ${e.message}`))
        }
    })
    readAll.addEventListener('click', async () => {
        await post('notifications/read').catch(() => {})
        for (const a of list.querySelectorAll('.unread')) a.classList.remove('unread')
        count(0)
    })
    addEventListener('click', e => { if (!box.contains(e.target)) close() })
    listen(msg => {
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
    const user = await me()
    if (!user) {
        box.replaceChildren(h('a.button', {href: `/api/auth/login?back=${encodeURIComponent(location.pathname + location.search)}`, 'data-tip': 'Войти через Discord'},
            icon('login'), h('span.label', {}, 'Войти через Discord')))
        return
    }
    // (No admin's icon without rights: what's not there left out.)
    box.replaceChildren(...[
        bell(),
        h('a.me', {href: `/u/${encodeURIComponent(user.username || user.id)}`, 'data-tip': 'Моя страница'},
            h('img.avatar', {src: user.avatar, alt: '', width: 28, height: 28}),
            h('span.name', {}, user.name)),
        h('a.icon-button', {href: '/files', 'data-tip': 'Мои файлы', 'aria-label': 'Мои файлы'}, icon('folder')),
        user.rights?.length ? h('a.icon-button', {href: '/admin', 'data-tip': 'Управление', 'aria-label': 'Управление'}, icon('shield')) : null,
        h('button.icon-button', {type: 'button', 'data-tip': 'Выйти', 'aria-label': 'Выйти', onclick: async () => {
            await fetch('/api/auth/logout', {method: 'POST'})
            location.reload()
        }}, icon('logout')),
    ].filter(Boolean))
}
