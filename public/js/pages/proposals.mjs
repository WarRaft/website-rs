// /proposals: changes proposed (tags, authors, translations, edits of a
// text): to the user's posts, to others' posts where a right of theirs
// decides, and those they made; open or decided, each with how many are
// open; accepted or rejected here. What's shown is kept in the address
// (?box=, ?state=).
import {ownHeader, proposalsWaiting} from './user.mjs'
import {h, me, api, moreButton} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {byline, proposalRow} from './posts.mjs'
import {t, locale} from '../i18n.mjs'

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})

const BOXES = {to_me: 'К моим постам', by_right: 'К чужим постам', sent: 'От меня'}
const ABOUT = {
    to_me: 'Что предложили изменить в ваших постах: решаете вы.',
    by_right: 'Что предложили изменить в чужих постах: ваши права позволяют решать.',
    sent: 'Что предложили вы: решают авторы постов и те, у кого есть на это права.',
}
const STATES = {open: 'Открытые', decided: 'Решённые'}

/** A translation's units: what each was, what it's made. */
const translated = units => h('details.translated', {}, h('summary.text-muted', {}, t('Текст перевода')),
    h('div.translated-units', {}, ...units.flatMap(u => [h('div.text-muted', {}, u.src ?? h('i', {}, t('этот кусок поста с тех пор изменился'))), h('div', {}, u.text)])))

export async function proposalsPage(main) {
    document.title = `${t('Правки')} · WarRaft`
    await ownHeader(main, 'proposals')
    const user = await me()
    if (!user) {
        main.append(h('h1', {}, t('Правки')), h('p.text-muted', {}, t('Войдите, чтобы видеть правки.')))
        return
    }
    const asked = new URLSearchParams(location.search)
    let box = asked.get('box') in BOXES ? asked.get('box') : 'to_me'
    let state = asked.get('state') in STATES ? asked.get('state') : 'open'
    const boxes = h('div.row.proposal-tabs', {role: 'group'})
    const states = h('div.row.proposal-tabs', {role: 'group'})
    const about = h('p.text-muted')
    const list = h('div.proposals-list')
    main.append(h('section', {}, h('h1', {}, t('Правки')), boxes, states, about, list))

    const pick = next => {
        ({box, state} = {box, state, ...next})
        const s = new URLSearchParams()
        if (box !== 'to_me') s.set('box', box)
        if (state !== 'open') s.set('state', state)
        history.replaceState(history.state, '', s.size ? `/proposals?${s}` : '/proposals')
        draw()
    }
    const tabs = counts => {
        boxes.replaceChildren(...Object.entries(BOXES).map(([k, name]) => h('button.small', {type: 'button', 'aria-pressed': String(k === box), onclick: () => pick({box: k})}, t(name), h('span.chip-count', {}, String(counts?.[k] ?? '…')))))
        states.replaceChildren(...Object.entries(STATES).map(([k, name]) => h('button.small', {type: 'button', 'aria-pressed': String(k === state), onclick: () => pick({state: k})}, t(name))))
        about.textContent = t(ABOUT[box])
    }
    const item = pr => {
        const row = proposalRow(pr, user, () => draw())
        // An edit's what there's to read here: open, if it waits.
        if (pr.state === 'open') row.querySelector('details.edit-diff')?.setAttribute('open', '')
        return h('article.proposal-item.block', {},
            h('div.meta.text-muted', {}, byline(pr.by), ' · ', h('a', {href: `/post/${pr.from}`}, when(pr.at)), ' · ', h('a.of', {href: `/post/${pr.post}`}, pr.of?.title || t('пост'))),
            row,
            pr.why ? h('p.why', {}, pr.why) : null,
            pr.translated?.length ? translated(pr.translated) : null)
    }

    let drawn = 0
    let counts = null
    async function draw() {
        const n = ++drawn
        tabs(counts)
        let skip = 0
        const load = async () => {
            const v = await api(`proposals?box=${box}&state=${state}&skip=${skip}`)
            if (n !== drawn) return false
            if (!skip) {
                tabs(counts = v.counts)
                proposalsWaiting(counts)
                list.replaceChildren()
                if (!v.items.length) list.append(h('p.text-muted', {}, t('Пока пусто.')))
            }
            skip += v.items.length
            const rows = v.items.map(item)
            const more = list.querySelector(':scope > .more')
            more ? more.before(...rows) : list.append(...rows)
            return skip < v.total && v.items.length > 0
        }
        try {
            if (await load()) list.append(moreButton([icon('more'), h('span.label', {}, t('Ещё'))], load))
        } catch (e) {
            if (n === drawn) list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
        }
    }
    await draw()
}
