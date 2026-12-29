// /complaints (the right `reports`; in the menu, with how many are open:
// account.mjs): complaints of posts and letters from /contact
// (src/reports.rs): the open ones closed saying what was done; the closed
// ones beside.
import {icon} from '../icons.mjs'
import {h, api, me} from '../dom.mjs'
import {t as tr, locale} from '../i18n.mjs'

export async function complaintsPage(main) {
    document.title = `${tr('Жалобы')} · WarRaft`
    main.append(h('h1', {}, tr('Жалобы')))
    const user = await me()
    if (!user?.rights?.includes('reports')) return main.append(h('p.text-muted', {}, tr('Здесь ничего нет для вас.')))
    const list = h('div')
    let state = 'open'
    const tab = (s, label) => h('button.small', {type: 'button', 'aria-pressed': String(s === state), onclick: e => {
        state = s
        for (const b of e.target.parentElement.children) b.setAttribute('aria-pressed', String(b === e.target))
        load()
    }}, tr(label))
    main.append(h('div.row', {}, tab('open', 'Открытые'), tab('closed', 'Закрытые')), list)
    const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})
    const load = async () => {
        const got = await api(`reports?state=${state}`)
        list.replaceChildren()
        if (!got.length) return list.append(h('p.text-muted', {}, tr('Пока пусто.')))
        for (const r of got) {
            const post = r.of ? h('a', {href: `/post/${r.post}`}, r.of.title || r.post, r.of.deleted ? h('span.text-muted', {}, ` (${tr('удалён')})`) : '') : h('span.text-muted', {}, tr('удалён навсегда'))
            const row = h('div.report.block', {},
                h('div.text-muted', {}, when(r.at), ' · ', h('b', {}, r.by?.name ?? tr('гость')), r.post ? ' → ' : null, r.post ? post : null),
                h('p', {}, r.why),
                r.contact ? h('p.text-muted', {}, tr('Ответить: {contact}', {contact: r.contact})) : null)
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
