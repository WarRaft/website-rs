import {h, me} from './dom.mjs'
import {icon} from './icons.mjs'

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
        h('img.avatar', {src: user.avatar, alt: '', width: 28, height: 28, 'data-tip': user.name}),
        h('span.name', {}, user.name),
        h('a.icon-button', {href: '/files', 'data-tip': 'Мои файлы', 'aria-label': 'Мои файлы'}, icon('folder')),
        user.rights?.length ? h('a.icon-button', {href: '/admin', 'data-tip': 'Управление', 'aria-label': 'Управление'}, icon('shield')) : null,
        h('button.icon-button', {type: 'button', 'data-tip': 'Выйти', 'aria-label': 'Выйти', onclick: async () => {
            await fetch('/api/auth/logout', {method: 'POST'})
            location.reload()
        }}, icon('logout')),
    ].filter(Boolean))
}
