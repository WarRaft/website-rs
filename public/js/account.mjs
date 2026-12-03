import {h, me, api} from './dom.mjs'
import {icon} from './icons.mjs'
import {listen} from './live.mjs'

const when = ms => new Date(ms).toLocaleString('ru', {dateStyle: 'short', timeStyle: 'short'})

/**
 * The bell: how many notifications are unread (live, by /api/ws); a
 * click shows the newest (and they're read), each a link to its post.
 */
function bell() {
    const badge = h('span.badge', {hidden: true})
    const button = h('button.icon-button.bell', {type: 'button', 'data-tip': 'Уведомления', 'aria-label': 'Уведомления', 'aria-expanded': 'false'}, icon('bell'), badge)
    const panel = h('div.notifications.block', {hidden: true})
    const box = h('span.bell-box', {}, button, panel)
    const count = n => {
        badge.hidden = !n
        badge.textContent = n > 99 ? '99+' : String(n)
        button.setAttribute('aria-label', n ? `Уведомления: ${n} новых` : 'Уведомления')
    }
    const item = n => h(`a.notification${n.read ? '' : '.unread'}`, {href: `/post/${n.post?.id ?? ''}`},
        h('img.avatar', {src: n.from.avatar, alt: '', width: 24, height: 24}),
        h('span', {}, h('b', {}, n.from.name), n.kind === 'mention' ? ' упомянул(а) вас в ' : ' ', h('span.what', {}, `«${n.post?.title || 'посте'}»`),
            h('span.text-muted', {}, ` · ${when(n.created)}`)))
    const close = () => {
        panel.hidden = true
        button.setAttribute('aria-expanded', 'false')
    }
    button.addEventListener('click', async () => {
        if (!panel.hidden) return close()
        panel.hidden = false
        button.setAttribute('aria-expanded', 'true')
        panel.replaceChildren(h('p.text-muted', {}, 'Загрузка…'))
        try {
            const v = await api('notifications')
            panel.replaceChildren(h('div.notifications-head', {}, 'Уведомления'), ...(v.items.length ? v.items.map(item) : [h('p.text-muted', {}, 'Пока ничего: здесь будет, когда вас упомянут (@имя).')]))
            if (v.unread) await api('notifications/read', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: '{}'})
            count(0)
        } catch (e) {
            panel.replaceChildren(h('p.text-muted', {}, `Не удалось загрузить: ${e.message}`))
        }
    })
    panel.addEventListener('click', e => { if (e.target.closest('a')) close() })
    addEventListener('click', e => { if (!box.contains(e.target)) close() })
    listen(msg => {
        count(msg.unread ?? 0)
        // Open: the new one on top (and read, as it's seen).
        if (msg.type === 'notification' && msg.item && !panel.hidden) {
            panel.querySelector('.notifications-head')?.after(item(msg.item))
            api('notifications/read', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: '{}'}).then(() => count(0)).catch(() => {})
        }
    })
    return box
}

/**
 * The top's account: "Войти через Discord" (the server's sign-in), or
 * the user signed in (/api/me), their avatar and name, and a sign-out.
 * @param {HTMLElement} box
 */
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
