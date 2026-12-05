// /users: everyone on the site, the newest first: found by name (as it's
// typed) and narrowed by tags (bot; to whoever gives rights also each
// right and superadmin: the server says them only to them) one after
// another, as /t/ narrows posts: the chain shown (each taken away), the
// tags the found have besides with how many each would leave. Kept in
// the address (?q=…&has=a,b).
import {h, api, moreButton} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {t, locale} from '../i18n.mjs'
import {TAG_NAMES} from '../rights.mjs'

export async function usersPage(main) {
    document.title = `${t('Пользователи')} · WarRaft`
    const params = new URLSearchParams(location.search)
    let has = (params.get('has') ?? '').split(',').filter(x => x in TAG_NAMES)
    const q = h('input', {type: 'search', placeholder: t('Имя пользователя'), 'aria-label': t('Имя пользователя'), value: params.get('q') ?? ''})
    const chain = h('div.tags.narrow.users-chain')
    const offer = h('div')
    const list = h('div')
    main.append(h('h1', {}, t('Пользователи')),
        h('p.text-muted', {}, t('Все, кто заходил на сайт. Поиск по имени; теги сужают список, один за другим.')),
        q, chain, offer, list)
    const name = tag => t(TAG_NAMES[tag] ?? tag)
    let asked = 0
    const find = async () => {
        const n = ++asked
        const s = new URLSearchParams()
        if (q.value.trim()) s.set('q', q.value.trim())
        if (has.length) s.set('has', has.join(','))
        history.replaceState(history.state, '', s.size ? `/users?${s}` : '/users')
        let skip = 0
        const page = async () => {
            let r
            try {
                r = await api(`users?${new URLSearchParams({...Object.fromEntries(s), skip})}`)
            } catch (e) {
                list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
                return false
            }
            if (n !== asked) return false
            if (!skip) {
                list.replaceChildren(r.users.length ? '' : h('p.text-muted', {}, t('Никого не нашлось.')))
                offer.replaceChildren(...(r.tags.length ? [
                    h('p.text-muted.narrow-hint', {}, t('Сузить поиск: добавьте тег.')),
                    h('div.tags.narrow', {}, ...r.tags.map(tag => h('button.tag', {type: 'button', onclick: () => add(tag.id)}, '#' + name(tag.id), h('span.tag-count', {}, String(tag.count))))),
                ] : []))
            }
            list.append(...r.users.map(row))
            skip += r.users.length
            return r.more
        }
        if (await page() && n === asked) list.append(moreButton([icon('more'), h('span.label', {}, t('Ещё'))], page))
    }
    // The chain: each tag taken away by its ×.
    const drawChain = () => chain.replaceChildren(...has.map(tag => h('span.hidden-set', {}, '#' + name(tag),
        h('button.icon-button.small', {type: 'button', 'aria-label': t('Убрать'), onclick: () => {
            has = has.filter(x => x !== tag)
            drawChain()
            find()
        }}, icon('close')))))
    const add = tag => {
        if (has.includes(tag)) return
        has = [...has, tag]
        drawChain()
        find()
    }
    /** A user: avatar, name, since when, their tags (each narrows by it). */
    const row = u => h('div.row.block.user-row', {},
        h('img.avatar', {src: u.avatar, alt: '', width: 32, height: 32}),
        h('div.grow', {},
            h('a', {href: `/u/${encodeURIComponent(u.username || u.id)}`}, u.name),
            h('span.text-muted', {}, u.username ? ` @${u.username}` : '', u.joined ? ` · ${t('на сайте с {date}', {date: new Date(u.joined).toLocaleDateString(locale(), {dateStyle: 'long'})})}` : ''),
            h('div.tags', {}, ...[...(u.superadmin ? ['superadmin'] : []), ...(u.bot ? ['bot'] : []), ...(u.rights ?? [])].map(tag =>
                h('button.tag', {type: 'button', onclick: () => add(tag)}, '#' + name(tag))))))
    let timer
    q.addEventListener('input', () => {
        clearTimeout(timer)
        timer = setTimeout(find, 250)
    })
    drawChain()
    await find()
}
