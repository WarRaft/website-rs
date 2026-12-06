// /u/<Discord name or id>: a user's page: who, since when, their Discord
// profile (outside); on one's own, what's theirs: notifications, files,
// management (with rights), signing out; their rights behind a button
// (to them and to whoever gives rights: rights.mjs); their posts,
// narrowed by tags one after another as /t/ narrows (the chain kept in
// the address: ?tags=a,b).
import {h, api, me} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {postList} from './posts.mjs'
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
    const who = await me()
    const own = who?.id === u.id
    const rights = await rightsSection(u)
    if (rights) rights.hidden = true
    const rightsButton = rights ? h('button.button', {type: 'button', 'aria-expanded': 'false', onclick: () => {
        rights.hidden = !rights.hidden
        rightsButton.setAttribute('aria-expanded', String(!rights.hidden))
        if (!rights.hidden) rights.scrollIntoView({behavior: 'smooth', block: 'nearest'})
    }}, icon('key'), h('span.label', {}, t('Права'))) : null
    const actions = [
        u.discord ? h('a.button', {href: u.discord, target: '_blank', rel: 'noopener noreferrer'}, icon('external'), h('span.label', {}, t('Профиль в Discord'))) : null,
        own ? h('a.button', {href: '/notifications'}, icon('bell'), h('span.label', {}, t('Уведомления'))) : null,
        own ? h('a.button', {href: '/files'}, icon('folder'), h('span.label', {}, t('Мои файлы'))) : null,
        // (No management without rights: what's not there left out.)
        own && who.rights?.length ? h('a.button', {href: '/admin'}, icon('shield'), h('span.label', {}, t('Управление'))) : null,
        rightsButton,
        own ? h('button.button', {type: 'button', onclick: logout}, icon('logout'), h('span.label', {}, t('Выйти'))) : null,
    ].filter(Boolean)
    main.append(h('section.profile.block', {},
        h('img.profile-avatar', {src: u.avatar.replace('size=64', 'size=128'), alt: '', width: 96, height: 96}),
        h('div', {},
            h('h1', {}, u.name, u.bot ? h('span.bot-badge', {}, t('бот')) : null),
            h('p.text-muted', {}, u.username ? `@${u.username}` : '', u.joined ? ` · ${t('на сайте с {date}', {date: new Date(u.joined).toLocaleDateString(locale(), {dateStyle: 'long'})})}` : ''),
            actions.length ? h('div.profile-actions', {}, ...actions) : null)))
    if (rights) main.append(rights)
    main.append(h('h2', {}, t('Посты')))
    await posts(main, u)
}

/** The user's posts, narrowed by a chain of tags (each taken away by its ×). */
async function posts(main, u) {
    const params = new URLSearchParams(location.search)
    let chosen = []
    const ids = (params.get('tags') ?? '').split(',').filter(Boolean)
    if (ids.length) {
        const known = await api(`tags?author=${encodeURIComponent(u.id)}`).catch(() => [])
        chosen = ids.map(id => known.find(k => k.id === id)).filter(Boolean)
    }
    const chain = h('div.tags.narrow.users-chain')
    const offer = h('div')
    const list = h('div')
    main.append(chain, offer, list)
    let asked = 0
    const draw = async () => {
        const n = ++asked
        const s = new URLSearchParams(location.search)
        if (chosen.length) s.set('tags', chosen.map(x => x.id).join(','))
        else s.delete('tags')
        history.replaceState(history.state, '', s.size ? `${location.pathname}?${s}` : location.pathname)
        chain.replaceChildren(...chosen.map(tag => h('span.hidden-set', {}, '#' + tag.name,
            h('button.icon-button.small', {type: 'button', 'aria-label': t('Убрать'), onclick: () => {
                chosen = chosen.filter(x => x.id !== tag.id)
                draw()
            }}, icon('close')))))
        const q = new URLSearchParams({author: u.id})
        if (chosen.length) q.set('with', chosen.map(x => x.id).join(','))
        const more = await api(`tags?${q}`).catch(() => [])
        if (n !== asked) return
        offer.replaceChildren(...(more.length ? [
            h('p.text-muted.narrow-hint', {}, t('Сузить поиск: добавьте тег.')),
            h('div.tags.narrow', {}, ...more.map(tag => h('button.tag', {type: 'button', onclick: () => {
                chosen = [...chosen, tag]
                draw()
            }}, '#' + tag.name, h('span.tag-count', {}, String(tag.count))))),
        ] : []))
        list.replaceChildren()
        await postList(list, {author: u.id, tags: chosen.map(x => x.id)})
    }
    await draw()
}
