// Authors: a post's `<author>` is who made it, as written. Who that is
// lives in the authors' table: /authors finds them by any of their names,
// /authors/<name> is one, with their profiles (Hive Workshop, XGM, this
// site, their own, an e-mail to write to) and works; whoever may (an admin, the
// author themselves) links the names and profiles there.
import {h, api} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {postList, tagFilter} from './posts.mjs'
import {listHead} from '../list-head.mjs'
import {t} from '../i18n.mjs'

const href = name => `/authors/${encodeURIComponent(name)}`

/** An author's profiles as links. */
function profiles(a) {
    const link = (to, label, ico = 'external') => h('a.button', {href: to, target: to.startsWith('/') ? null : '_blank', rel: 'noopener noreferrer'}, icon(ico), h('span.label', {}, label))
    return [
        a.user ? link(`/u/${a.user}`, t('На этом сайте'), 'user') : null,
        a.hive ? link(a.hive, 'Hive Workshop') : null,
        a.xgm ? link(a.xgm, 'XGM') : null,
        a.site ? link(a.site, a.site.replace(/^https?:\/\/(www\.)?|\/$/g, '')) : null,
        a.email ? link(`mailto:${a.email}`, t('Написать: {email}', {email: a.email}), 'send') : null,
    ].filter(Boolean)
}

/** /authors: a search, its answers as they're typed. */
export async function authorsPage(main) {
    document.title = `${t('Авторы')} · WarRaft`
    const list = h('div.cards')
    let asked = 0
    await listHead(main, {
        title: t('Авторы'), placeholder: t('Имя автора'),
        about: t('Кто сделал то, что выложено (не обязательно тот, кто выложил): в посте <author>Имя</author>. Кто это и где его найти (Hive Workshop, XGM, этот сайт, e-mail), указывается на странице автора.'),
        show: async ({q}) => {
            const n = ++asked
            let items
            try {
                items = await api(`authors?${new URLSearchParams(q.trim() ? {q: q.trim()} : {})}`)
            } catch (e) {
                list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
                return
            }
            if (n !== asked) return
            list.replaceChildren(...(items.length ? items.map(a => h('article.card.block', {},
                h('div.card-head', {}, h('a.card-title', {href: href(a.name)}, a.name)),
                h('div.meta.text-muted', {},
                    t('постов: {n}', {n: a.posts}),
                    a.names.length > 1 ? ` · ${t('ещё: {names}', {names: a.names.filter(n => n !== a.name).join(', ')})}` : '',
                    [a.user && t('этот сайт'), a.hive && 'Hive', a.xgm && 'XGM', a.site && t('свой сайт'), a.email && 'e-mail'].filter(Boolean).map(s => ` · ${s}`).join('')))) : [h('p.text-muted', {}, t('Никого не нашлось.'))]))
        },
    })
    main.append(list)
}

/** Who may: the author's names and profiles, as links or as themselves. */
function editor(a, onSaved) {
    const field = (label, value, placeholder, area) => {
        const input = area ? h('textarea', {rows: 3, placeholder}, value) : h('input', {type: 'text', value: value ?? '', placeholder})
        return [h('label', {}, h('span', {}, label), input), input]
    }
    const [nameRow, name] = field(t('Имя'), a.name, '')
    const [namesRow, names] = field(t('Другие имена (по одному в строке): как его пишут в постах'), a.names.filter(n => n !== a.name).join('\n'), '', true)
    const [hiveRow, hive] = field('Hive Workshop', a.hive ?? '', 'https://www.hiveworkshop.com/members/264426/')
    const [xgmRow, xgm] = field('XGM', a.xgm ?? '', 'https://xgm.guru/user/…')
    const [siteRow, site] = field(t('Свой сайт'), a.site ?? '', 'https://www.blizzard.com/')
    const [emailRow, email] = field(t('E-mail для связи'), a.email ?? '', 'name@example.com')
    const [userRow, user] = field(t('Пользователь сайта (только администратор)'), a.user ? `<@${a.user}>` : '', '@name')
    const status = h('p.text-muted')
    const form = h('form.author-edit.block', {},
        h('h3', {}, t('Кто это')), nameRow, namesRow, hiveRow, xgmRow, siteRow, emailRow, userRow,
        h('button', {type: 'submit'}, icon('save'), h('span.label', {}, t('Сохранить'))), status)
    form.addEventListener('submit', async e => {
        e.preventDefault()
        status.textContent = ''
        try {
            await api(`authors/${encodeURIComponent(a.name)}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({
                name: name.value, names: names.value.split('\n'), hive: hive.value, xgm: xgm.value, site: site.value, email: email.value, user: user.value,
            })})
            onSaved(name.value.trim())
        } catch (err) {
            status.textContent = err.message
        }
    })
    return form
}

/** /authors/<name>: one author (by any of their names) and their works. */
export async function author(main, key) {
    const asked = decodeURIComponent(key)
    let a
    try {
        a = await api(`authors/${encodeURIComponent(asked)}`)
    } catch (_) {
        document.title = `${t('Не найдено')} · WarRaft`
        main.append(h('h1', {}, t('Нет такого автора')), h('p', {}, h('a', {href: '/authors'}, t('Все авторы'))))
        return
    }
    document.title = `${a.name} · WarRaft`
    const others = a.names.filter(n => n !== a.name)
    const edit = a.can_edit ? h('button', {type: 'button'}, icon('palette'), h('span.label', {}, a.linked ? t('Изменить') : t('Указать, кто это'))) : null
    const head = h('section.block.author', {},
        h('h1', {}, a.name),
        others.length ? h('p.text-muted', {}, t('Также: {names}', {names: others.join(', ')})) : null,
        h('div.actions.profiles', {}, ...profiles(a), edit))
    main.append(head)
    edit?.addEventListener('click', () => {
        const open = head.nextElementSibling?.classList.contains('author-edit')
        if (open) return head.nextElementSibling.remove()
        head.after(editor(a, saved => {
            if (!main.isConnected) return
            history.replaceState(null, '', href(saved))
            dispatchEvent(new PopStateEvent('popstate'))
        }))
    })
    main.append(h('h2', {}, t('Работы')))
    const list = h('div')
    await tagFilter(main, {scope: {credit: asked}, show: async ({on, off}) => {
        list.replaceChildren()
        await postList(list, {credit: asked, tags: on.map(x => x.id), not: off.map(x => x.id)})
    }})
    main.append(list)
}
