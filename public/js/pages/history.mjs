// A post's history (/post/<id>/history): its versions, newest first, and
// what the one picked changed (`?rev=`): lines, a changed line's words
// marked. Its author puts an older version back (a new version: nothing
// in the history is rewritten); a deleted post's (kept 30 days) restored.
import {icon} from '../icons.mjs'
import {h, api, me} from '../dom.mjs'
import {t as tr, locale} from '../i18n.mjs'
import {byline} from './posts.mjs'

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})

/** How a version came, as said in its row. */
function how(r) {
    switch (r.how) {
        case 'post': return tr('создан')
        case 'proposal': return tr('принято предложение')
        case 'revert': return tr('возврат к версии {n}', {n: r.of})
        case 'start': return tr('с этой версии ведётся история')
        case 'site': return tr('сайт: добавлен <map></map>')
        default: return tr('правка')
    }
}

/** Lines added and removed: +3 −1. */
const counts = r => h('span.diff-counts', {},
    r.added ? h('span.added', {}, `+${r.added}`) : null,
    r.removed ? h('span.removed', {}, `−${r.removed}`) : null)

/** The hunks: line numbers, the line (its changed words marked); "⋯" between. */
export function diffView(hunks) {
    if (!hunks.length) return h('p.text-muted', {}, tr('Текст не изменился.'))
    const rows = []
    hunks.forEach((hk, i) => {
        if (i) rows.push(h('div.diff-gap', {}, '⋯'))
        for (const l of hk.lines) {
            const cls = l.t === '+' ? '.added' : l.t === '-' ? '.removed' : ''
            rows.push(h(`div.diff-line${cls}`, l.c == null ? {} : {'data-c': l.c},
                h('span.ln', {}, l.o ?? ''), h('span.ln', {}, l.n ?? ''), h('span.sign', {}, l.t),
                h('span.code', {}, ...l.parts.map(([changed, s]) => changed ? h('mark', {}, s) : s))))
        }
    })
    return h('div.diff', {}, ...rows)
}

export async function postHistory(main, id) {
    let v
    try {
        v = await api(`posts/${id}/history`)
    } catch {
        document.title = `${tr('Не найдено')} · WarRaft`
        main.append(h('h1', {}, tr('Нет такого поста')), h('p', {}, h('a', {href: '/'}, tr('На главную'))))
        return
    }
    const p = v.post
    const user = await me()
    const title = p.title ?? tr('Пост')
    document.title = `${tr('История')}: ${title} · WarRaft`
    main.append(h('h1', {}, tr('История'), ': ', p.deleted ? title : h('a', {href: `/post/${p.id}`}, title)))
    if (p.deleted) {
        const said = h('span.text-muted', {})
        main.append(h('div.block.panel', {},
            h('p', {}, tr('Пост удалён {when}. Он хранится до {until}, потом исчезнет вместе с историей.', {when: when(p.deleted), until: when(p.kept_until)})),
            h('div.buttons', {}, h('button', {type: 'button', onclick: async () => {
                try {
                    await api(`posts/${p.id}/restore`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: '{}'})
                    if (!main.isConnected) return
                    history.pushState(null, '', `/post/${p.id}`)
                    dispatchEvent(new PopStateEvent('popstate'))
                } catch (e) {
                    said.textContent = e.message
                }
            }}, icon('undo'), h('span.label', {}, tr('Восстановить'))), said)))
    }
    const list = h('div.revs')
    const shown = h('div')
    main.append(list, shown)
    const picked = Number(new URLSearchParams(location.search).get('rev') ?? v.revs[0]?.rev)
    const rows = new Map()

    const show = async rev => {
        for (const [n, row] of rows) row.toggleAttribute('aria-current', n === rev)
        history.replaceState(null, '', `/post/${p.id}/history${rev === p.rev ? '' : `?rev=${rev}`}`)
        let r
        try {
            r = await api(`posts/${p.id}/rev/${rev}`)
        } catch (e) {
            shown.replaceChildren(h('p', {}, e.message))
            return
        }
        const said = h('span.text-muted', {})
        // Its author's: an older text back (made from the version it is now).
        const back = !p.deleted && user?.id === p.author.id && rev !== p.rev
            ? h('button', {type: 'button', onclick: async () => {
                try {
                    await api(`posts/${p.id}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({text: r.text, rev: p.rev, revert: rev})})
                    history.replaceState(null, '', `/post/${p.id}/history`)
                    dispatchEvent(new PopStateEvent('popstate'))
                } catch (e) {
                    said.textContent = e.status === 409 ? tr('Пост изменился, пока вы смотрели: откройте историю заново.') : e.message
                }
            }}, icon('undo'), h('span.label', {}, tr('Вернуть эту версию')))
            : null
        let whole = false
        const body = h('div')
        const draw = () => body.replaceChildren(whole
            ? h('pre.diff-text', {}, r.text)
            : r.diff === null ? h('p.text-muted', {}, tr('Более ранние версии не сохранились: история ведётся с этой.')) : diffView(r.diff))
        const toggle = h('button', {type: 'button', onclick: () => {
            whole = !whole
            toggle.lastChild.textContent = whole ? tr('Изменения') : tr('Текст целиком')
            draw()
        }}, icon('code'), h('span.label', {}, tr('Текст целиком')))
        draw()
        shown.replaceChildren(
            h('h2', {}, tr('Версия {n}', {n: rev}), r.before != null ? h('span.text-muted', {}, ' ', tr('по сравнению с {n}', {n: r.before})) : null),
            h('div.buttons', {}, toggle, back, said),
            body)
    }

    /** An author come or gone with a version: a row of its own (shows that version). */
    const authorRow = (r, name, came) => h('div.rev-row.block.author-change', {},
        h('button.rev-pick', {type: 'button', onclick: () => show(r.rev)},
            h('span.version', {}, `v${r.rev}`), ' ',
            h('span.text-muted', {}, `${when(r.at)} · `),
            came ? tr('добавлен автор ') : tr('убран автор '),
            h('a.credit', {href: `/authors/${encodeURIComponent(name)}`, onclick: e => e.stopPropagation()}, name)),
        byline(r.by))
    for (const r of v.revs) {
        for (const name of r.authors_added ?? []) list.append(authorRow(r, name, true))
        for (const name of r.authors_removed ?? []) list.append(authorRow(r, name, false))
        const row = h('div.rev-row.block', {},
            h('button.rev-pick', {type: 'button', onclick: () => show(r.rev)},
                h('span.version', {}, `v${r.rev}`), ' ',
                h('span.text-muted', {}, `${when(r.at)} · ${how(r)}`, r.took?.length ? ` · ${tr('из предложений: {names}', {names: r.took.map(u => u.name).join(', ')})}` : ''),
                r.files_added || r.files_removed ? h('span.text-muted', {}, ` · ${tr('файлы: {n}', {n: [r.files_added ? `+${r.files_added}` : '', r.files_removed ? `−${r.files_removed}` : ''].filter(Boolean).join(' ')})}`) : null,
                r.rev === p.rev ? h('span.text-muted', {}, ` · ${tr('текущая')}`) : null),
            // The site's own (no one's): its name.
            r.how === 'site' ? h('span.meta', {}, h('img.avatar', {src: '/0/icon.svg', alt: '', width: 20, height: 20}), ' WarRaft') : byline(r.by),
            counts(r))
        rows.set(r.rev, row)
        list.append(row)
    }
    if (v.revs.length) await show(v.revs.some(r => r.rev === picked) ? picked : v.revs[0].rev)
}
