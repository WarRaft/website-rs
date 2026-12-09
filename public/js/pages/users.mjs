// /users: everyone on the site, the newest first: found by name (as it's
// typed) and narrowed by tags (bot; to whoever gives rights also each
// right and superadmin: the server says them only to them) one after
// another, or left out (the menu's head, list-head.mjs). Kept in the
// address (?q=…&has=a,b&not=c) and in this browser.
import {h, api, moreButton} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {t, locale} from '../i18n.mjs'
import {TAG_NAMES} from '../rights.mjs'
import {listHead} from '../list-head.mjs'

export async function usersPage(main) {
    document.title = `${t('Пользователи')} · WarRaft`
    const name = tag => t(TAG_NAMES[tag] ?? tag)
    const list = h('div')
    let asked = 0
    let offered = []
    let shown
    await listHead(main, {
        title: t('Пользователи'), placeholder: t('Имя пользователя'),
        about: t('Все, кто заходил на сайт. Поиск по имени; теги сужают список, один за другим.'),
        keys: {tags: 'has', not: 'not'},
        names: async ids => ids.filter(x => x in TAG_NAMES).map(id => ({id, name: name(id)})),
        // The list's answer says them (drawn first: `show` before `offer`).
        offer: async () => {
            await shown
            return offered
        },
        show: s => (shown = find(s)),
    })
    /** The found (`{q, on, off}`), the tags they have with how many. */
    async function find({q, on, off}) {
        const n = ++asked
        const a = new URLSearchParams()
        if (q.trim()) a.set('q', q.trim())
        if (on.length) a.set('has', on.map(x => x.id).join(','))
        if (off.length) a.set('not', off.map(x => x.id).join(','))
        let skip = 0
        const page = async () => {
            let r
            try {
                r = await api(`users?${new URLSearchParams({...Object.fromEntries(a), skip})}`)
            } catch (e) {
                list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
                return false
            }
            if (n !== asked) return false
            if (!skip) {
                list.replaceChildren(r.users.length ? '' : h('p.text-muted', {}, t('Никого не нашлось.')))
                offered = r.tags.map(x => ({id: x.id, name: name(x.id), count: x.count}))
            }
            list.append(...r.users.map(row))
            skip += r.users.length
            return r.more
        }
        if (await page() && n === asked) list.append(moreButton([icon('more'), h('span.label', {}, t('Ещё'))], page))
    }
    /** A user: avatar, name, since when, their tags. */
    function row(u) {
        return h('div.row.block.user-row', {},
        h('img.avatar', {src: u.avatar, alt: '', width: 32, height: 32}),
        h('div.grow', {},
            h('a', {href: `/u/${encodeURIComponent(u.username || u.id)}`}, u.name),
            h('span.text-muted', {}, u.username ? ` @${u.username}` : '', u.joined ? ` · ${t('на сайте с {date}', {date: new Date(u.joined).toLocaleDateString(locale(), {dateStyle: 'long'})})}` : ''),
            h('div.tags', {}, ...[...(u.superadmin ? ['superadmin'] : []), ...(u.bot ? ['bot'] : []), ...(u.rights ?? [])].map(tag =>
                h('span.tag', {}, '#' + name(tag))))))
    }
    main.append(list)
}
