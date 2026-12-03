// Authors (`<author>` in posts: who made a thing, not who posted it):
// /authors finds them by any of their names, /authors/<id> is one, with
// their profiles (Hive Workshop, XGM, this site, an e-mail to write to)
// and what they made.
import {h, api} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {postList} from './posts.mjs'
import {t} from '../i18n.mjs'

/** An author's profiles as links. */
function profiles(a) {
    const link = (href, label, ico = 'external') => h('a.button', {href, target: href.startsWith('/') ? null : '_blank', rel: 'noopener noreferrer'}, icon(ico), h('span.label', {}, label))
    return [
        a.user ? link(`/u/${a.user}`, t('На этом сайте'), 'user') : null,
        a.hive ? link(a.hive, 'Hive Workshop') : null,
        a.xgm ? link(a.xgm, 'XGM') : null,
        a.email ? link(`mailto:${a.email}`, t('Написать: {email}', {email: a.email}), 'send') : null,
    ].filter(Boolean)
}

/** /authors: a search, its answers as they're typed. */
export async function authorsPage(main) {
    document.title = `${t('Авторы')} · WarRaft`
    const q = h('input', {type: 'search', placeholder: t('Имя автора'), 'aria-label': t('Имя автора')})
    const list = h('div.cards')
    main.append(h('h1', {}, t('Авторы')),
        h('p.text-muted', {}, t('Кто сделал то, что выложено (не обязательно тот, кто выложил). В посте: <author>, первая строка — имя, дальше по строке — профили: ссылка на Hive Workshop, XGM, @имя на этом сайте или e-mail.')),
        q, list)
    let asked = 0
    const find = async () => {
        const n = ++asked
        let items
        try {
            items = await api(`authors?${new URLSearchParams(q.value.trim() ? {q: q.value.trim()} : {})}`)
        } catch (e) {
            list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
            return
        }
        if (n !== asked) return
        list.replaceChildren(...(items.length ? items.map(a => h('article.card.block', {},
            h('div.card-head', {}, h('a.card-title', {href: `/authors/${a.id}`}, a.name)),
            h('div.meta.text-muted', {},
                t('постов: {n}', {n: a.posts}),
                a.names.length > 1 ? ` · ${t('ещё: {names}', {names: a.names.filter(n => n !== a.name).join(', ')})}` : '',
                [a.user && t('этот сайт'), a.hive && 'Hive', a.xgm && 'XGM', a.email && 'e-mail'].filter(Boolean).map(s => ` · ${s}`).join('')))) : [h('p.text-muted', {}, t('Никого не нашлось.'))]))
    }
    let timer
    q.addEventListener('input', () => {
        clearTimeout(timer)
        timer = setTimeout(find, 250)
    })
    await find()
}

/** /authors/<id>: one author and what they made. */
export async function author(main, id) {
    let a
    try {
        a = await api(`authors/${encodeURIComponent(id)}`)
    } catch (_) {
        document.title = `${t('Не найдено')} · WarRaft`
        main.append(h('h1', {}, t('Нет такого автора')), h('p', {}, h('a', {href: '/authors'}, t('Все авторы'))))
        return
    }
    document.title = `${a.name} · WarRaft`
    const others = a.names.filter(n => n !== a.name)
    main.append(h('section.block.author', {},
        h('h1', {}, a.name),
        others.length ? h('p.text-muted', {}, t('Также: {names}', {names: others.join(', ')})) : null,
        h('div.actions.profiles', {}, ...profiles(a))))
    main.append(h('h2', {}, t('Работы')))
    await postList(main, {by: a.id})
}
