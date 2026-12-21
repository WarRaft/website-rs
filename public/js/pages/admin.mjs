// /admin: what the signed-in user's rights allow — the bots (a
// superadmin's; rights are given by tokens on each user's page,
// rights.mjs), tags' names, spellings and merging (`tags`), the upload
// limits (`limits`).
import {ownHeader} from './user.mjs'
import {icon} from '../icons.mjs'
import {h, api, me, loading} from '../dom.mjs'
import {t as tr, locale} from '../i18n.mjs'
import {meter, size} from './files.mjs'
import {proposalSays} from './posts.mjs'

export async function admin(main) {
    document.title = `${tr('Управление')} · WarRaft`
    await ownHeader(main, 'admin')
    main.append(h('h1', {}, tr('Управление')))
    const user = await me()
    const rights = user?.rights ?? []
    if (!rights.length && !user?.superadmin) {
        main.append(h('p.text-muted', {}, tr('Здесь ничего нет для вас.')))
        return
    }
    if (rights.includes('reports')) await reports(main)
    if (rights.includes('limits')) await limits(main)
    if (user.superadmin) await bots(main)
    if (rights.includes('post_tags') || rights.includes('authors')) await changesLog(main)
    if (rights.includes('tags')) await tags(main)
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
            // Its avatar: a picture uploaded here (it has no Discord one).
            const file = h('input', {type: 'file', accept: 'image/png,image/jpeg,image/gif,image/webp', hidden: true})
            const pic = h('button.button', {type: 'button'}, icon('image'), h('span.label', {}, tr('Аватар')))
            pic.addEventListener('click', () => file.click())
            file.addEventListener('change', async () => {
                const f = file.files[0]
                if (!f) return
                try {
                    const r = await loading(fetch('/api/files', {method: 'POST', headers: {'X-Name': encodeURIComponent(f.name), 'X-As': 'pixels', 'Content-Type': f.type || 'application/octet-stream'}, body: f}))
                    const up = await r.json()
                    if (!r.ok) throw new Error(up.error || r.statusText)
                    await api(`bots/${b.id}/picture`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({file: up.id})})
                    await load()
                } catch (err) {
                    said.replaceChildren(h('p.text-muted', {}, err.message))
                }
            })
            const when = b.token ? tr('токен с {from}, последний раз {last}', {from: new Date(b.token.created).toLocaleString(locale()), last: new Date(b.token.used ?? b.token.created).toLocaleString(locale())}) : tr('токен отозван')
            return h('div.row.block', {},
                h('img.avatar', {src: b.avatar, alt: '', width: 24, height: 24}),
                h('a.grow', {href: `/u/${encodeURIComponent(b.username)}`}, b.name, ' ', h('span.text-muted', {}, `@${b.username} · ${when}`)),
                pic, file, renew, revoke)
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

/** Proposals decided: what, to which post, who proposed, who decided. */
/** Complaints of posts (src/reports.rs): the open ones closed saying
 *  what was done; the closed ones beside. */
async function reports(main) {
    const list = h('div')
    let state = 'open'
    const tab = (s, label) => h('button.small', {type: 'button', 'aria-pressed': String(s === state), onclick: e => {
        state = s
        for (const b of e.target.parentElement.children) b.setAttribute('aria-pressed', String(b === e.target))
        load()
    }}, tr(label))
    const box = h('section', {}, h('h2', {}, tr('Жалобы')), h('div.row', {}, tab('open', 'Открытые'), tab('closed', 'Закрытые')), list)
    main.append(box)
    const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})
    const load = async () => {
        const got = await api(`reports?state=${state}`)
        list.replaceChildren()
        if (!got.length) return list.append(h('p.text-muted', {}, tr('Пока пусто.')))
        for (const r of got) {
            const post = r.of ? h('a', {href: `/post/${r.post}`}, r.of.title || r.post, r.of.deleted ? h('span.text-muted', {}, ` (${tr('удалён')})`) : '') : h('span.text-muted', {}, tr('удалён навсегда'))
            const row = h('div.report.block', {},
                h('div.text-muted', {}, when(r.at), ' · ', h('b', {}, r.by?.name ?? '?'), ' → ', post),
                h('p', {}, r.why))
            if (r.state === 'open') {
                const answer = h('input', {type: 'text', placeholder: tr('Что сделано'), maxlength: 2000})
                const status = h('span.text-muted')
                // The post's files closed (src/closed.rs), the complaint its why.
                const shut = r.of && !r.of.deleted ? h('button', {type: 'button', onclick: async () => {
                    try {
                        const got = await api(`posts/${r.post}/close`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({why: r.why})})
                        status.textContent = tr('Закрыто файлов: {n}', {n: got.closed})
                        if (!answer.value) answer.value = tr('Доступ к файлам закрыт')
                    } catch (err) {
                        status.textContent = err.message
                    }
                }}, icon('key'), h('span.label', {}, tr('Закрыть доступ к файлам'))) : null
                const form = h('form.row', {}, answer, h('button', {type: 'submit'}, icon('check'), h('span.label', {}, tr('Закрыть'))), shut, status)
                form.addEventListener('submit', async e => {
                    e.preventDefault()
                    try {
                        await api(`reports/${r.id}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({answer: answer.value})})
                        row.remove()
                    } catch (err) {
                        status.textContent = err.message
                    }
                })
                row.append(form)
            } else {
                row.append(h('p.text-muted', {}, tr('закрыл {name}', {name: r.decided_by?.name ?? '?'}), ` · ${when(r.decided)}`, r.answer ? `: ${r.answer}` : ''))
            }
            list.append(row)
        }
    }
    await load()
}

async function changesLog(main) {
    const box = h('section', {}, h('h2', {}, tr('Журнал правок')))
    main.append(box)
    const list = await api('proposals/log')
    if (!list.length) return box.append(h('p.text-muted', {}, tr('Пока пусто.')))
    for (const pr of list) box.append(h('div.row.block', {},
        h('span.text-muted', {}, new Date(pr.decided).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})),
        h('span.grow', {},
            h('b', {}, pr.decided_by?.name ?? '?'), ' ', tr(pr.state === 'accepted' ? 'применил' : 'отверг'), ': ',
            ...proposalSays(pr),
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
        h('div.actions', {}, h('button', {type: 'submit'}, icon('save'), h('span.label', {}, tr('Сохранить'))),
            // Only one no post has (the server says why not).
            t.count ? null : h('button', {type: 'button', onclick: async () => {
                try {
                    await api(`tags/${encodeURIComponent(t.id)}`, {method: 'DELETE'})
                    form.replaceWith(h('p.text-muted', {}, tr('#{a} удалён', {a: t.id})))
                } catch (err) {
                    status.textContent = err.message
                }
            }}, icon('trash'), h('span.label', {}, tr('Удалить'))),
            status))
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
    // The files by what they are: content, and what the site or a tool made (technical).
    const kind = k => k.technical === null ? tr('Контент') : tr('Технические: {what}', {what: k.technical})
    const kinds = (l.kinds ?? []).map(k => h('li', {}, kind(k), ' — ', tr('{n} файлов, {size}', {n: k.files, size: size(k.bytes)})))
    const box = h('section', {}, h('h2', {}, tr('Лимиты загрузки')), h('p.text-muted', {}, tr('Сервер занят:')), meter(l.total_used ?? 0, l.total),
        kinds.length ? h('ul.text-muted', {}, ...kinds) : null)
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
