// /u/<Discord name or id>: a user's page: who, since when, their Discord
// profile (outside), their rights (to them and to whoever gives rights:
// rights.mjs), their posts.
import {h, api} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {postList} from './posts.mjs'
import {t, locale} from '../i18n.mjs'
import {rightsSection} from '../rights.mjs'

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
    main.append(h('section.profile.block', {},
        h('img.profile-avatar', {src: u.avatar.replace('size=64', 'size=128'), alt: '', width: 96, height: 96}),
        h('div', {},
            h('h1', {}, u.name, u.bot ? h('span.bot-badge', {}, t('бот')) : null),
            h('p.text-muted', {}, u.username ? `@${u.username}` : '', u.joined ? ` · ${t('на сайте с {date}', {date: new Date(u.joined).toLocaleDateString(locale(), {dateStyle: 'long'})})}` : ''),
            u.discord ? h('a.button', {href: u.discord, target: '_blank', rel: 'noopener noreferrer'}, icon('external'), h('span.label', {}, t('Профиль в Discord'))) : null)))
    const rights = await rightsSection(u)
    if (rights) main.append(rights)
    main.append(h('h2', {}, t('Посты')))
    await postList(main, {author: u.id})
}
