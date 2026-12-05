// /admin: what the signed-in user's rights allow — users' rights (a
// superadmin's always, `rights`) and their log, tags' names, spellings and
// merging (`tags`), the upload limits (`limits`).
import {icon} from '../icons.mjs'
import {h, api, me} from '../dom.mjs'
import {t as tr, locale} from '../i18n.mjs'
import {meter} from './files.mjs'

export async function admin(main) {
    document.title = `${tr('Управление')} · WarRaft`
    main.append(h('h1', {}, tr('Управление')))
    const user = await me()
    const rights = user?.rights ?? []
    if (!rights.length && !user?.superadmin) {
        main.append(h('p.text-muted', {}, tr('Здесь ничего нет для вас.')))
        return
    }
    if (rights.includes('limits')) await limits(main)
    if (user.superadmin || rights.includes('rights')) {
        await users(main)
        await bots(main)
        await rightsLog(main)
    }
    if (rights.includes('tags') || rights.includes('authors')) await changesLog(main)
    if (rights.includes('tags')) await tags(main)
}

/** What each right lets do, as the page says it. */
export const RIGHT_NAMES = {
    delete_posts: 'Удалять чужие посты',
    tags: 'Теги и предложения тегов',
    authors: 'Авторы и предложения авторов',
    translations: 'Переводы чужих постов',
    edits: 'Правки чужих постов',
    files: 'Чужие файлы',
    limits: 'Лимиты загрузки',
    rights: 'Выдавать права',
}

/** Users and their rights: a box each (those the user may set). */
async function users(main) {
    const box = h('section', {}, h('h2', {}, tr('Пользователи')),
        h('p.text-muted', {}, tr('Права — по действиям, каждое отдельно. Суперадмин выдаёт их любому и в любой момент, себе тоже; с правом «Выдавать права» — тем, у кого этого права нет. Каждая выдача и снятие записываются в журнал.')))
    main.append(box)
    const {users, rights} = await api('users')
    for (const u of users) {
        const row = h('div.row.block.rights-row', {},
            h('img.avatar', {src: u.avatar, alt: '', width: 28, height: 28}),
            h('span.grow', {}, u.name, ' ', h('span.text-muted', {}, u.id)),
            u.superadmin ? h('span.text-muted', {}, tr('суперадмин')) : null)
        const boxes = h('div.rights-boxes')
        row.append(boxes)
        for (const right of rights) {
            const check = h('input', {type: 'checkbox', checked: u.rights.includes(right), disabled: !u.settable})
            check.addEventListener('change', async () => {
                const want = rights.filter(r => r === right ? check.checked : u.rights.includes(r))
                try {
                    u.rights = await api(`users/${u.id}/rights`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(want)})
                    // One's own rights changed, or who gives them: the page shown again.
                    if (u.id === (await me())?.id || right === 'rights') location.reload()
                } catch (e) {
                    check.checked = !check.checked
                    row.append(h('span.text-muted', {}, e.message))
                }
            })
            boxes.append(h('label', {}, check, ' ', tr(RIGHT_NAMES[right] ?? right)))
        }
        box.append(row)
    }
}

/** The site's bots: users without Discord signing in by a token (an
 *  assistant, a script); made here, their token shown once. */
async function bots(main) {
    const list = h('div')
    const name = h('input', {type: 'text', placeholder: tr('Имя бота'), maxlength: 32})
    const make = h('button.button', {type: 'submit'}, icon('plus'), h('span.label', {}, tr('Создать')))
    const said = h('div')
    const box = h('section', {}, h('h2', {}, tr('Боты')),
        h('p.text-muted', {}, tr('Пользователи без Discord: входят только токеном (ассистент, скрипт). Права — как у всех, сначала никаких. Токен показывается один раз; новый отзывает старый.')),
        h('form.row', {}, name, make), said, list)
    main.append(box)
    // A token, once: shown with a button to copy it.
    const show = (who, token) => {
        const field = h('input.grow', {type: 'text', readonly: true, value: token})
        const copy = h('button.button', {type: 'button'}, icon('copy'), h('span.label', {}, tr('Копировать')))
        copy.addEventListener('click', () => navigator.clipboard.writeText(token))
        said.replaceChildren(h('div.block.panel', {}, h('p', {}, tr('Токен бота {name} — показывается один раз:', {name: who})), h('div.row', {}, field, copy)))
    }
    const load = async () => {
        list.replaceChildren(...(await api('bots')).map(b => {
            const renew = h('button.button', {type: 'button'}, tr('Новый токен'))
            const revoke = h('button.button', {type: 'button', disabled: !b.token}, tr('Отозвать'))
            renew.addEventListener('click', async () => {
                show(b.name, (await api(`bots/${b.id}/token`, {method: 'POST'})).token)
                await load()
            })
            revoke.addEventListener('click', async () => {
                await api(`bots/${b.id}/token`, {method: 'DELETE'})
                said.replaceChildren()
                await load()
            })
            const when = b.token ? tr('токен с {from}, последний раз {last}', {from: new Date(b.token.created).toLocaleString(locale()), last: new Date(b.token.used ?? b.token.created).toLocaleString(locale())}) : tr('токен отозван')
            return h('div.row.block', {},
                h('a.grow', {href: `/u/${encodeURIComponent(b.username)}`}, b.name, ' ', h('span.text-muted', {}, `@${b.username} · ${when}`)),
                renew, revoke)
        }))
    }
    box.querySelector('form').addEventListener('submit', async e => {
        e.preventDefault()
        if (!name.value.trim()) return
        try {
            const r = await api('bots', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({name: name.value})})
            show(name.value.trim(), r.token)
            name.value = ''
            await load()
        } catch (err) {
            said.replaceChildren(h('p.text-muted', {}, err.message))
        }
    })
    await load()
}

/** Who gave and took which rights of whom, the newest first. */
async function rightsLog(main) {
    const box = h('section', {}, h('h2', {}, tr('Журнал прав')))
    main.append(box)
    const list = await api('rights/log')
    if (!list.length) return box.append(h('p.text-muted', {}, tr('Пока пусто.')))
    const names = rs => rs.map(r => tr(RIGHT_NAMES[r] ?? r)).join(', ')
    for (const e of list) box.append(h('div.row.block', {},
        h('span.text-muted', {}, new Date(e.at).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})),
        h('span.grow', {}, h('b', {}, e.by.name), ' → ', h('b', {}, e.user.name), ': ',
            e.given.length ? h('span', {}, `+ ${names(e.given)}`) : '',
            e.given.length && e.taken.length ? '; ' : '',
            e.taken.length ? h('span', {}, `− ${names(e.taken)}`) : '')))
}

/** Proposals decided: what, to which post, who proposed, who decided. */
async function changesLog(main) {
    const box = h('section', {}, h('h2', {}, tr('Журнал правок')))
    main.append(box)
    const list = await api('proposals/log')
    if (!list.length) return box.append(h('p.text-muted', {}, tr('Пока пусто.')))
    for (const pr of list) box.append(h('div.row.block', {},
        h('span.text-muted', {}, new Date(pr.decided).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})),
        h('span.grow', {},
            h('b', {}, pr.decided_by?.name ?? '?'), ' ', tr(pr.state === 'accepted' ? 'применил' : 'отверг'), ': ',
            pr.what === 'tags' ? `${pr.op === 'add' ? '+' : '−'} #${pr.name}` : `${pr.op === 'add' ? tr('автор: ') : tr('убрать автора: ')}${pr.name}`,
            ' → ', h('a', {href: `/post/${pr.post}`}, tr('пост')),
            h('span.text-muted', {}, ` (${tr('предложил {name}', {name: pr.by?.name ?? '?'})})`))))
}

async function tags(main) {
    const box = h('section', {}, h('h2', {}, tr('Теги')),
        h('p.text-muted', {}, tr('Названия по языкам (ru, en, uk ...), другие написания через запятую. Тег, который пишут иначе, объединяется с основным: его посты переходят к основному.')))
    main.append(box)
    const list = await api('tags')
    for (const t of list) box.append(await tagRow(t))
}

async function tagRow(t) {
    const full = await api(`tags/${encodeURIComponent(t.id)}/edit`)
    const names = Object.entries(full.names ?? {}).map(([l, n]) => `${l}: ${n}`).join(', ')
    const own = new Set([t.id, ...Object.values(full.names ?? {}).map(n => n.toLowerCase().replace(/\s+/g, '-'))])
    const also = (full.keys ?? []).filter(k => !own.has(k)).join(', ')
    const status = h('span.text-muted')
    const form = h('form.tag-edit.block', {},
        h('a.tag', {href: `/t/${encodeURIComponent(t.id)}`}, `#${t.id}`), h('span.text-muted', {}, ` ${t.count} · `, full.lang ? tr('создан постом ({lang})', {lang: full.lang}) : tr('тег сайта')),
        h('label', {}, tr('Названия'), h('input', {name: 'names', value: names})),
        h('label', {}, tr('Написания'), h('input', {name: 'also', value: also})),
        h('label', {}, tr('Объединить с'), h('input', {name: 'into', placeholder: tr('тег')})),
        h('div.actions', {}, h('button', {type: 'submit'}, icon('save'), h('span.label', {}, tr('Сохранить'))), status))
    form.addEventListener('submit', async e => {
        e.preventDefault()
        const f = form.elements
        const names = Object.fromEntries(f.names.value.split(',').map(x => x.split(':').map(y => y.trim())).filter(p => p.length === 2 && p[0] && p[1]))
        const also = f.also.value.split(',').map(x => x.trim()).filter(Boolean)
        try {
            const r = await api(`tags/${encodeURIComponent(t.id)}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({names, also, into: f.into.value})})
            if (r.id !== t.id) form.replaceWith(h('p.text-muted', {}, tr('#{a} объединён с #{b}', {a: t.id, b: r.id})))
            else status.textContent = tr('Сохранено')
        } catch (err) {
            status.textContent = err.message
        }
    })
    return form
}

/** The upload limits (in MB), the server's use. */
async function limits(main) {
    const MB = 1024 * 1024
    const l = await api('limits')
    const box = h('section', {}, h('h2', {}, tr('Лимиты загрузки')), h('p.text-muted', {}, tr('Сервер занят:')), meter(l.total_used ?? 0, l.total))
    const field = (key, label) => h('label', {}, label, h('input', {name: key, type: 'number', min: 0, step: 1, value: Math.round(l[key] / MB)}))
    const status = h('span.text-muted')
    const form = h('form.tag-edit.block', {},
        field('user', tr('На пользователя, МБ')),
        field('total', tr('Всего на сервере, МБ')),
        field('file', tr('Файл, МБ (до 100)')),
        field('image', tr('Картинка, МБ (до 100)')),
        h('div.actions', {}, h('button', {type: 'submit'}, icon('save'), h('span.label', {}, tr('Сохранить'))), status))
    form.addEventListener('submit', async e => {
        e.preventDefault()
        const f = form.elements
        const body = Object.fromEntries(['user', 'total', 'file', 'image'].map(k => [k, Math.round(Number(f[k].value) * MB)]))
        try {
            await api('limits', {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body)})
            status.textContent = tr('Сохранено')
        } catch (err) {
            status.textContent = err.message
        }
    })
    box.append(form)
    main.append(box)
}
