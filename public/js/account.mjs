import {h, me, api} from './dom.mjs'
import {icon} from './icons.mjs'
import {listen} from './live.mjs'
import {t} from './i18n.mjs'

/** The account drawn last's listening stopped (it's drawn again). */
let stop = () => {}

/** Signed out, and the page shown again as anyone's. */
export async function logout() {
    await fetch('/api/auth/logout', {method: 'POST'})
    location.reload()
}

/**
 * The menu's top: the user (their page; how many notifications are
 * unread on their picture, live by /api/ws), or signing in. What else is
 * theirs (notifications, files, management, rights, signing out) is on
 * their page.
 */
export async function account(box) {
    stop()
    const user = await me({page: false})
    if (!user) {
        box.replaceChildren(h('a.button', {href: `/api/auth/login?back=${encodeURIComponent(location.pathname + location.search)}`, 'data-tip': t('Войти через Discord')},
            icon('login'), h('span.label', {}, t('Войти через Discord'))))
        return
    }
    const badge = h('span.badge', {hidden: true})
    const link = h('a.me', {href: `/u/${encodeURIComponent(user.username || user.id)}`, 'data-tip': t('Моя страница')},
        h('span.avatar-box', {}, h('img.avatar', {src: user.avatar, alt: '', width: 28, height: 28}), badge),
        h('span.name', {}, user.name))
    const count = n => {
        badge.hidden = !n
        badge.textContent = n > 99 ? '99+' : String(n)
        link.setAttribute('aria-label', n ? `${user.name} · ${t('Уведомления: {n} новых', {n})}` : user.name)
    }
    stop = listen(msg => {
        if (msg.type === 'unread' || msg.type === 'notification') count(msg.unread ?? 0)
        // Drawn again on a connection already open: its count asked.
        else if (msg.type === 'open') api('notifications', {page: false}).then(v => count(v.unread)).catch(() => {})
    })
    box.replaceChildren(link)
}
