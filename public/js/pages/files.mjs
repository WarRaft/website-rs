// /files: the user's files (what they use of their limit), the tokens
// VS Code signs in by; /link: VS Code asking for a token.
import {icon} from '../icons.mjs'
import {confirmUnder} from '../confirm.mjs'
import {h, api, me} from '../dom.mjs'
import {t, locale} from '../i18n.mjs'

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
    await tokens(main)
}

/** The tokens VS Code signed in by: when, revoking. */
async function tokens(main) {
    const box = h('section', {}, h('h2', {}, 'VS Code'))
    main.append(box)
    const list = await api('tokens').catch(() => [])
    if (!list.length) {
        box.append(h('p.text-muted', {}, t('VS Code не подключён. В расширении WarRaft: «Войти на WarRaft».')))
        return
    }
    for (const tk of list) {
        const row = h('div.row.block', {},
            h('span.grow', {}, tk.name, ' ', h('span.text-muted', {}, t('с {from}, бессрочно; последний раз {last}', {from: when(tk.created), last: when(tk.used ?? tk.created)}))),
            h('button', {type: 'button', onclick: async () => {
                await api(`tokens/${tk.id}`, {method: 'DELETE'})
                row.remove()
            }}, icon('unlink'), h('span.label', {}, t('Отключить'))))
        box.append(row)
    }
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
