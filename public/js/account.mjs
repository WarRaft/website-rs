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
    // What only maps have (src/map_files.rs), for who makes posts of it.
    document.querySelector('.nav .found').hidden = !user.rights?.includes('map_files')
    // Models' previews to be made (src/previews.rs), for who makes them.
    const draws = !!user.rights?.includes('previews')
    document.querySelector('.nav .previews').hidden = !draws
    document.documentElement.classList.toggle('draws-previews', draws)
    // Complaints (src/reports.rs), for who sees them: how many are open.
    const complaints = document.querySelector('.nav .complaints')
    const waiting = n => {
        complaints.hidden = false
        const badge = complaints.querySelector('.badge')
        badge.classList.toggle('none', !n)
        badge.textContent = String(n)
        const said = t('Жалобы и письма: открытых {n}', {n})
        complaints.dataset.tip = said
        complaints.setAttribute('aria-label', said)
    }
    stop = listen(msg => {
        if (msg.type === 'complaints') return waiting(msg.open)
        if (msg.type === 'unread' || msg.type === 'notification') count(msg.unread ?? 0)
        // Drawn again on a connection already open: its count asked.
        else if (msg.type === 'open') {
            api('notifications', {page: false}).then(v => count(v.unread)).catch(() => {})
            if (user.rights?.includes('reports')) api('reports/open', {page: false}).then(waiting).catch(() => {})
        }
    })
    box.replaceChildren(link)
}
