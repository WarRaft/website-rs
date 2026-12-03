// /admin: what the signed-in user's rights allow — users' roles (the
// right `roles`), tags' names, spellings and merging (`tags`).
import {icon} from '../icons.mjs'
import {h, api, me} from '../dom.mjs'
import {t as tr} from '../i18n.mjs'
import {meter} from './files.mjs'

export async function admin(main) {
    document.title = `${tr('Управление')} · WarRaft`
    main.append(h('h1', {}, tr('Управление')))
    const user = await me()
    const rights = user?.rights ?? []
    if (!rights.length) {
        main.append(h('p.text-muted', {}, tr('Здесь ничего нет для вас.')))
        return
    }
    if (rights.includes('limits')) await limits(main)
    if (rights.includes('roles')) await users(main)
    if (rights.includes('tags')) await tags(main)
}

async function users(main) {
    const box = h('section', {}, h('h2', {}, tr('Пользователи')))
    main.append(box)
    const {users, given} = await api('users')
    for (const u of users) {
        const row = h('div.row.block', {},
            h('img.avatar', {src: u.avatar, alt: '', width: 28, height: 28}),
            h('span.grow', {}, u.name, ' ', h('span.text-muted', {}, u.id)),
            u.roles.includes('superadmin') ? h('span.text-muted', {}, 'superadmin') : null)
        for (const role of given) {
            const box = h('input', {type: 'checkbox', checked: u.roles.includes(role)})
            box.addEventListener('change', async () => {
                const want = given.filter(r => r === role ? box.checked : u.roles.includes(r))
                try {
                    u.roles = await api(`users/${u.id}/roles`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(want)})
                } catch (e) {
                    box.checked = !box.checked
                    alert(e.message)
                }
            })
            row.append(h('label', {}, box, ' ', role))
        }
        box.append(row)
    }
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
