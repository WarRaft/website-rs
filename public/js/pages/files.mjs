// /files: the user's files (what they use of their limit), the tokens
// VS Code signs in by; /link: VS Code asking for a token.
import {ownHeader} from './user.mjs'
import {icon} from '../icons.mjs'
import {confirmUnder} from '../confirm.mjs'
import {h, api, me} from '../dom.mjs'
import {t, locale} from '../i18n.mjs'
import {RIGHT_NAMES} from '../rights.mjs'

const MB = 1024 * 1024

/** A size as people read it. */
export const size = n => n >= MB ? `${(n / MB).toFixed(1)} ${t('МБ')}` : `${Math.max(1, Math.round(n / 1024))} ${t('КБ')}`

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})

/** How much of a limit is used: a bar and words. */
export function meter(used, limit) {
    const part = limit ? Math.min(1, used / limit) : 0
    return h('div.meter', {},
        h('div.meter-bar', {}, h('div.meter-fill', {style: `width: ${(part * 100).toFixed(1)}%`})),
        h('span.text-muted', {}, t('{used} из {limit}', {used: size(used), limit: size(limit)})))
}

/** A file's line: its link, size, version; deleting; for admins the exemption. */
export function fileRow(f, user, onGone) {
    const row = h('div.row.block', {},
        f.image ? h('img.thumb', {src: f.url, alt: '', loading: 'lazy'}) : null,
        h('span.grow', {}, h('a', {href: f.url, target: '_blank'}, f.name), ' ',
            h('span.text-muted', {}, size(f.size), f.version ? ` · ${t('версия {v}', {v: f.version})}` : '', f.created ? ` · ${when(f.created)}` : '', f.exempt ? ` · ${t('не учитывается в лимите')}` : !f.charged && !f.replaced_by ? ` · ${t('уже был на сайте: не учитывается')}` : '',
                f.replaced_by ? ` · ${t('заменена новой версией: не учитывается в лимите, удалится {date}', {date: when(f.removes)})}` : '')))
    if (user?.rights?.includes('files')) {
        const box = h('input', {type: 'checkbox', checked: f.exempt})
        box.addEventListener('change', async () => {
            try {
                Object.assign(f, await api(`files/${f.id}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({exempt: box.checked})}))
                onGone?.()
            } catch (e) {
                box.checked = !box.checked
            }
        })
        row.append(h('label', {title: t('Не учитывать в лимите владельца')}, box, ' ', t('вне лимита')))
    }
    row.append(h('button', {type: 'button', onclick: () => confirmUnder(row, {
        question: t('Удалить {name}?', {name: f.name}),
        details: [[size(f.size), f.version && t('версия {v}', {v: f.version}), f.created && when(f.created)].filter(Boolean).join(' · '),
            t('Ссылки на него перестанут работать, посты его больше не покажут.')],
        action: async () => {
            await api(`files/${f.id}`, {method: 'DELETE'})
            row.remove()
            onGone?.()
        },
    })}, icon('trash'), h('span.label', {}, t('Удалить'))))
    return row
}

export async function files(main) {
    document.title = `${t('Мои файлы')} · WarRaft`
    await ownHeader(main, 'files')
    main.append(h('h1', {}, t('Мои файлы')))
    const user = await me()
    if (!user) {
        main.append(h('p', {}, h('a', {href: `/api/auth/login?back=${encodeURIComponent('/files')}`}, t('Войдите через Discord')), t(', чтобы видеть свои файлы.')))
        return
    }
    const box = h('div')
    main.append(box)
    const show = async () => {
        const v = await api('files')
        box.replaceChildren(
            meter(v.used, v.limits.user),
            h('p.text-muted', {}, t('Карты, модели и прочее загружаются из VS Code (расширение WarRaft: «Опубликовать на WarRaft»), картинки — в постах. Файл до {file}, картинка до {image}.', {file: size(v.limits.file), image: size(v.limits.image)})),
            v.files.length ? h('div', {}, ...v.files.map(f => fileRow(f, user, show))) : h('p.text-muted', {}, t('Файлов пока нет.')))
    }
    await show()
    await deletedPosts(main)
    await tokens(main)
}

/** The user's deleted posts and those they deleted (kept 30 days): restoring. */
async function deletedPosts(main) {
    const list = await api('deleted-posts').catch(() => [])
    if (!list.length) return
    const box = h('section', {}, h('h2', {}, t('Удалённые посты')))
    main.append(box)
    for (const p of list) {
        const said = h('span.text-muted', {})
        const row = h('div.row.block', {},
            h('span.grow', {},
                h('a', {href: `/post/${p.id}/history`}, p.title ?? (p.start || t('Пост'))), ' ',
                h('span.text-muted', {}, t('удалён {when}, исчезнет {until}', {when: when(p.deleted), until: when(p.kept_until)}),
                    p.deleted_by.id !== p.author.id ? ` · ${t('удалил {name}', {name: p.deleted_by.name})}` : ''), ' ', said),
            h('button', {type: 'button', onclick: async () => {
                try {
                    await api(`posts/${p.id}/restore`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: '{}'})
                    row.replaceChildren(h('span.grow', {}, t('Восстановлен: '), h('a', {href: `/post/${p.id}`}, p.title ?? t('Пост'))))
                } catch (e) {
                    said.textContent = e.message
                }
            }}, icon('undo'), h('span.label', {}, t('Восстановить'))))
        box.append(row)
    }
}

/** The rights an assistant's token may be given (roles.rs GRANTABLE). */
const GRANTABLE = ['tags', 'post_tags', 'authors', 'edits', 'translations', 'delete_posts', 'reports']

/** Boxes for the user's rights an assistant may be given, `given` ticked;
 *  `changed(rights)` on each tick. None if the user has none of them. */
function rightBoxes(user, given, changed) {
    const mine = GRANTABLE.filter(r => user?.rights?.includes(r))
    if (!mine.length) return null
    const chosen = new Set(given)
    return h('div.row', {}, h('span.text-muted', {}, t('Права через него:')), ...mine.map(r => {
        const box = h('input', {type: 'checkbox', checked: chosen.has(r)})
        box.addEventListener('change', async () => {
            box.checked ? chosen.add(r) : chosen.delete(r)
            try {
                await changed(GRANTABLE.filter(x => chosen.has(x)))
            } catch (e) {
                box.checked = !box.checked
                box.checked ? chosen.add(r) : chosen.delete(r)
            }
        })
        return h('label', {}, box, ' ', t(RIGHT_NAMES[r] ?? r))
    }))
}

/** What acts as the user by a token (VS Code, assistants): when, its
 *  rights (an assistant's: those ticked), revoking. */
async function tokens(main) {
    const box = h('section', {}, h('h2', {}, t('Подключения')))
    main.append(box)
    const list = await api('tokens').catch(() => [])
    if (!list.length) {
        box.append(h('p.text-muted', {}, t('Ничего не подключено. VS Code: в расширении WarRaft «Войти на WarRaft»; ассистент (Claude, Cursor …): MCP-сервер {url}.', {url: `${location.origin}/mcp/me`})))
        return
    }
    const user = await me()
    for (const tk of list) {
        const row = h('div.block', {},
            h('div.row', {},
                h('span.grow', {}, tk.name, ' ', h('span.text-muted', {}, t('с {from}, бессрочно; последний раз {last}', {from: when(tk.created), last: when(tk.used ?? tk.created)}))),
                h('button', {type: 'button', onclick: async () => {
                    await api(`tokens/${tk.id}`, {method: 'DELETE'})
                    row.remove()
                }}, icon('unlink'), h('span.label', {}, t('Отключить')))),
            tk.assistant ? rightBoxes(user, tk.rights, rights => api(`tokens/${tk.id}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({rights})})) : null)
        box.append(row)
    }
}

/** /oauth/authorize?…: an assistant (MCP's OAuth, oauth.rs) asks to act
 *  as the user; they see who (the name it gave itself, where it'll be sent
 *  back) and allow or not. */
export async function authorize(main) {
    document.title = `${t('Доступ к аккаунту')} · WarRaft`
    main.append(h('h1', {}, t('Доступ к аккаунту')))
    const q = new URLSearchParams(location.search)
    const ask = {
        client_id: q.get('client_id') ?? '', redirect_uri: q.get('redirect_uri') ?? '', state: q.get('state') ?? '',
        code_challenge: q.get('code_challenge') ?? '', code_challenge_method: q.get('code_challenge_method') ?? '', resource: q.get('resource') ?? '',
    }
    if (q.get('response_type') !== 'code' || !ask.client_id || !ask.redirect_uri) {
        main.append(h('p', {}, t('Ссылка неполная: начните подключение в ассистенте заново.')))
        return
    }
    let client
    try {
        client = await api(`oauth/client?${new URLSearchParams({client_id: ask.client_id, redirect_uri: ask.redirect_uri})}`)
    } catch (e) {
        main.append(h('p', {}, e.message))
        return
    }
    const user = await me()
    if (!user) {
        main.append(
            h('p', {}, t('«{name}» просит доступ к аккаунту WarRaft. Сначала войдите.', {name: client.name})),
            h('p', {}, h('a.button', {href: `/api/auth/login?back=${encodeURIComponent(location.pathname + location.search)}`}, icon('login'), h('span.label', {}, t('Войти через Discord')))))
        return
    }
    const status = h('p.text-muted')
    let rights = []
    const boxes = rightBoxes(user, rights, async chosen => { rights = chosen })
    const go = allow => async () => {
        try {
            const {redirect} = await api('oauth/approve', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({...ask, allow, rights})})
            status.textContent = allow ? t('Готово: вернитесь в ассистента.') : t('Отказано.')
            location.href = redirect
        } catch (e) {
            status.textContent = e.message
        }
    }
    main.append(
        h('div.block.panel', {},
            h('p', {}, t('«{name}» просит действовать от имени {user}: читать, писать, править и удалять ваши посты, загружать картинки.', {name: client.name, user: user.name})),
            h('p.text-muted', {}, t('Имя приложение указало само. После разрешения вы вернётесь на {to}. Из ваших прав через него работают только отмеченные ниже (их можно поменять или отключить его в «Моих файлах»); права на файлы, лимиты и выдачу прав — никогда.', {to: client.to})),
            boxes),
        h('div.buttons', {},
            h('button', {type: 'button', onclick: go(true)}, icon('check'), h('span.label', {}, t('Разрешить'))),
            h('button', {type: 'button', onclick: go(false)}, icon('close'), h('span.label', {}, t('Отказать')))),
        status)
}

/** The editors whose URIs a token may go to. */
const SCHEMES = ['vscode', 'vscode-insiders', 'vscodium', 'cursor', 'windsurf']

/** /link?state=…&scheme=vscode: VS Code asks to sign in. */
export async function link(main) {
    document.title = `${t('Вход из VS Code')} · WarRaft`
    main.append(h('h1', {}, t('Вход из VS Code')))
    const q = new URLSearchParams(location.search)
    const state = q.get('state') ?? ''
    const scheme = q.get('scheme') ?? 'vscode'
    if (!/^[A-Za-z0-9_-]{8,128}$/.test(state) || !SCHEMES.includes(scheme)) {
        main.append(h('p', {}, t('Ссылка неполная: начните вход из VS Code заново.')))
        return
    }
    const user = await me()
    if (!user) {
        main.append(h('p', {}, h('a.button', {href: `/api/auth/login?back=${encodeURIComponent(location.pathname + location.search)}`}, icon('login'), h('span.label', {}, t('Войти через Discord')))))
        return
    }
    const status = h('p.text-muted')
    main.append(
        h('p', {}, t('Разрешить VS Code (расширение WarRaft) публиковать файлы и посты от имени {name}? Отключить можно в «Моих файлах».', {name: user.name})),
        h('div.actions', {}, h('button', {type: 'button', onclick: async () => {
            try {
                const {token} = await api('tokens', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({name: scheme === 'vscode' ? 'VS Code' : scheme})})
                location.href = `${scheme}://warraft.wc3/auth?${new URLSearchParams({token, state})}`
                status.textContent = t('Готово: вернитесь в VS Code.')
            } catch (e) {
                status.textContent = e.message
            }
        }}, icon('save'), h('span.label', {}, t('Разрешить')))),
        status)
}
