// /u/<Discord name or id>: a user's page: its header (who, since when,
// their Discord profile, outside; on one's own, what's theirs:
// notifications, changes proposed, files, management, signing out; the header on those
// pages too, its button of the page shown pressed); their rights behind
// a button (public: rights.mjs; #rights opens them); their posts,
// narrowed by tags one after another as /t/ narrows (the chain kept in
// the address: ?tags=a,b).
import {h, api, me} from '../dom.mjs'
import {moving} from '../avatars.mjs'
import {icon} from '../icons.mjs'
import {postList, tagFilter} from './posts.mjs'
import {t, locale} from '../i18n.mjs'
import {rightsSection} from '../rights.mjs'
import {logout} from '../account.mjs'

export async function user(main, key) {
    let u
    try {
        u = await api(`users/${encodeURIComponent(decodeURIComponent(key))}`)
    } catch (_) {
        document.title = `${t('Не найдено')} · WarRaft`
        main.append(h('h1', {}, t('Нет такого пользователя')), h('p.text-muted', {}, t('Он ещё не заходил на сайт, или имя другое.')))
        return
    }
    document.title = `${u.name} · WarRaft`
    const rights = await rightsSection(u)
    rights.id = 'rights'
    rights.hidden = location.hash !== '#rights'
    main.append(await profileHeader(u, rights.hidden ? null : 'rights', rights))
    main.append(rights)
    main.append(h('h2', {}, t('Посты')))
    await posts(main, u)
}

/**
 * A user's header: picture, name, since when, and their buttons, each
 * only its icon (its name its tooltip); the one of the page shown
 * (`active`: notifications, files, admin, rights) pressed. `rights`: the
 * section the rights button opens on this page (else it goes to the
 * user's page, opened there).
 */
export async function profileHeader(u, active = null, rights = null) {
    const who = await me()
    const own = who?.id === u.id
    const page = `/u/${encodeURIComponent(u.username || u.id)}`
    const button = (name, label, attrs, current) => h(attrs.href ? 'a.button.icon-only' : 'button.button.icon-only',
        {...(attrs.href ? {} : {type: 'button'}), ...attrs, 'data-tip': t(label), 'aria-label': t(label), ...(current ? (attrs.href ? {'aria-current': 'page'} : {'aria-pressed': 'true'}) : {})},
        icon(name))
    const rightsButton = rights
        ? button('key', 'Права', {'aria-expanded': String(!rights.hidden), onclick: () => {
            rights.hidden = !rights.hidden
            rightsButton.setAttribute('aria-expanded', String(!rights.hidden))
            rightsButton.setAttribute('aria-pressed', String(!rights.hidden))
            history.replaceState(history.state, '', rights.hidden ? location.pathname + location.search : '#rights')
            if (!rights.hidden) rights.scrollIntoView({behavior: 'smooth', block: 'nearest'})
        }}, active === 'rights')
        : button('key', 'Права', {href: `${page}#rights`}, false)
    if (rights && active !== 'rights') rightsButton.setAttribute('aria-pressed', 'false')
    const actions = [
        u.discord ? button('discord', 'Профиль в Discord', {href: u.discord, target: '_blank', rel: 'noopener noreferrer'}, false) : null,
        own ? button('bell', 'Уведомления', {href: '/notifications'}, active === 'notifications') : null,
        own ? proposalsButton(button, active === 'proposals') : null,
        own ? button('folder', 'Мои файлы', {href: '/files'}, active === 'files') : null,
        // (No management without rights: what's not there left out.)
        own && (who.rights?.length || who.superadmin) ? button('shield', 'Управление', {href: '/admin'}, active === 'admin') : null,
        rightsButton,
        own ? button('logout', 'Выйти', {onclick: logout}, false) : null,
    ].filter(Boolean)
    return h('section.profile.block', {},
        h('a', {href: page}, h('img.profile-avatar', {src: moving(u.avatar, 128), alt: '', width: 96, height: 96})),
        h('div', {},
            h(rights ? 'h1' : 'p.profile-name', {}, rights ? u.name : h('a', {href: page}, u.name), u.bot ? h('span.bot-badge', {}, t('бот')) : null),
            h('p.text-muted', {}, u.username ? `@${u.username}` : '', u.joined ? ` · ${t('на сайте с {date}', {date: new Date(u.joined).toLocaleDateString(locale(), {dateStyle: 'long'})})}` : ''),
            h('div.profile-actions', {}, ...actions)))
}

/** The changes proposed, how many wait for the user on it (counted after). */
function proposalsButton(button, current) {
    const el = button('edit', 'Правки', {href: '/proposals'}, current)
    el.classList.add('proposals-button')
    api('proposals/count').then(n => proposalsWaiting(n, el)).catch(() => {})
    return el
}

/** How many wait (`proposals/count`'s answer), shown on the header's button. */
export function proposalsWaiting(n, el = document.querySelector('.proposals-button')) {
    if (!el) return
    const waiting = n.to_me + n.by_right
    const said = waiting ? t('Правки: {n} ждут решения', {n: waiting}) : t('Правки')
    el.querySelector('.badge')?.remove()
    if (waiting) el.append(h('span.badge', {}, waiting > 99 ? '99+' : String(waiting)))
    el.setAttribute('data-tip', said)
    el.setAttribute('aria-label', said)
}

/** The signed-in user's header atop one of their pages (`active`). */
export async function ownHeader(main, active) {
    const who = await me()
    if (!who) return
    const u = await api(`users/${encodeURIComponent(who.id)}`).catch(() => null)
    if (u) main.append(await profileHeader(u, active))
}

/** The user's posts, narrowed by tags (posts.mjs `tagFilter`). */
async function posts(main, u) {
    const list = h('div')
    await tagFilter(main, {scope: {author: u.id}, show: async ({on, off}) => {
        list.replaceChildren()
        await postList(list, {author: u.id, tags: on.map(x => x.id), not: off.map(x => x.id)})
    }})
    main.append(list)
}
