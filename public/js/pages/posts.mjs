// Posts: lists by tags, a post with what it answers and its answers, a
// new post, every tag.
import {icon} from '../icons.mjs'
import {chatMap} from '../chat.mjs'
import {confirmUnder} from '../confirm.mjs'
import {h, api, me, moreButton} from '../dom.mjs'
import {size} from './files.mjs'
import {t as tr, locale} from '../i18n.mjs'
import {render, editor} from '../md-dom.mjs'
import {parse, plain} from '../md.mjs'
import {diffView} from './history.mjs'
import {bookShown, bookHidden} from '../book.mjs'

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})

/** Tags' link (several: posts with all of them); tags are {id, name}. */
const tagLink = tags => h('a.tag', {href: `/t/${tags.map(t => encodeURIComponent(t.id)).join('+')}`}, '#' + tags.map(t => t.name).join(' #'))

/** A user's page's address: /u/<Discord name> (or id). */
export const userHref = u => `/u/${encodeURIComponent(u.username || u.id)}`

/** Who wrote it: the avatar and the name, a link to their page. */
export const byline = u => h('a.byline', {href: userHref(u)}, h('img.avatar', {src: u.avatar, alt: '', width: 20, height: 20}), ' ', u.name, u.bot ? h('span.bot-badge', {}, tr('бот')) : null)

/**
 * A post's version badge: a map's its newest; a version's its own, and a
 * replaced one's "1.0.3 → 1.0.4" (dimmed: its download is the newest).
 */
function versionBadge(p) {
    if (p.latest?.version) return h('span.version', {}, p.latest.version)
    const f = (p.files ?? []).filter(f => f.version).at(-1)
    if (!f) return null
    if (!f.latest) return h('span.version', {}, f.version)
    return h('span.version.old', {'data-tip': tr('заменена версией {v}', {v: f.latest.version})}, `${f.version} → ${f.latest.version}`)
}

/** Tags by their ids (any spelling works too), named in the page's language. */
const tagsOf = ids => Promise.all(ids.map(id => api(`tags/${encodeURIComponent(id)}`).catch(() => null).then(t => t ?? {id, name: id})))

/** A post's files: images shown, the rest as downloads. */
function filesOf(p) {
    // A map's newest version first, if its own files don't lead to it.
    const newest = p.latest && !(p.files ?? []).some(f => (f.latest ?? f).id === p.latest.id) ? p.latest : null
    if (!p.files?.length && !newest) return null
    const images = (p.files ?? []).filter(f => f.image)
    const other = (p.files ?? []).filter(f => !f.image)
    return h('div.files', {},
        newest ? h('div.download', {}, h('a', {href: newest.url}, icon('download'), ' ', newest.name), h('span.text-muted', {}, ` ${size(newest.size)} · ${tr('последняя версия {v}', {v: newest.version})}`)) : null,
        images.length ? h('div.images', {}, ...images.map(f => h('a', {href: f.url, target: '_blank'}, h('img', {src: f.url, alt: f.name, loading: 'lazy'})))) : null,
        ...other.map(f => f.game
            // The game's: no download (everyone has it in their own game).
            ? h('div.download', {}, icon('model'), ' ', f.name, h('span.text-muted', {}, ` ${size(f.size)} · ${tr('файл игры — только просмотр')}`))
            : f.latest
            // A replaced version: its link leads to the newest.
            ? h('div.download', {}, h('a', {href: f.latest.url}, icon('download'), ' ', f.latest.name), h('span.text-muted', {}, ` ${size(f.latest.size)} · ${tr('версия {v}', {v: f.latest.version})} · ${tr('заменила {v}', {v: f.version})}`))
            : h('div.download', {}, h('a', {href: f.url}, icon('download'), ' ', f.name), h('span.text-muted', {}, ` ${size(f.size)}`, f.version ? ` · ${tr('версия {v}', {v: f.version})}` : ''))))
}

/**
 * The posts with assets like its own (src/assets.rs `alike`: models by
 * the parts they share, textures by what they show), each with how much:
 * filled in when they come; nothing if none.
 */
function alikeOf(p) {
    const keys = [...new Set((p.files ?? []).map(f => f.asset).filter(Boolean))]
    if (!keys.length) return null
    const box = h('section.alike')
    Promise.all(keys.map(k => api(`assets/${k}/alike`).catch(() => []))).then(lists => {
        const seen = new Map()
        for (const a of lists.flat())
            for (const q of a.posts)
                if (q.id !== p.id && !(seen.get(q.id)?.score >= a.score)) seen.set(q.id, {...q, score: a.score})
        if (!seen.size) return
        box.append(h('h3.text-muted', {}, tr('Похожие')), h('ul', {},
            ...[...seen.values()].sort((a, b) => b.score - a.score).map(q =>
                h('li', {}, h('a', {href: `/post/${q.id}`}, q.title ?? q.id), h('span.text-muted', {}, ` · ${Math.round(q.score * 100)}%`)))))
    })
    return box
}

/**
 * A map's pictures in its post: the preview (a map may have none) and
 * the minimap side by side, above the text.
 */
function pictures(p) {
    // A model's: its preview going round (previews.rs), else its still.
    if (p.animation || (p.preview && p.tags.some(t => t.id === 'model'))) {
        const f = p.animation ?? p.preview
        return h('div.map-pictures', {}, h('figure.map-picture', {}, h('img', {src: f.url, alt: tr('Превью'), width: 256, height: 256, loading: 'lazy'})))
    }
    if (!p.preview && !p.minimap) return null
    const one = (f, caption) => f && h('figure.map-picture', {},
        h('a', {href: f.url, target: '_blank'}, h('img', {src: f.url, alt: caption, width: 256, height: 256, loading: 'lazy'})),
        h('figcaption.text-muted', {}, caption))
    return h('div.map-pictures', {}, one(p.preview, tr('Превью')), one(p.minimap, tr('Миникарта')))
}

/** A post in a list: its title or the start of its text, who, when, tags
 *  (a map's preview, else its minimap, beside them). */
export function card(p) {
    const text = plain(p.text)
    const head = p.title ?? (text.length > 140 ? text.slice(0, 140) + '…' : text)
    const thumb = p.preview ?? p.minimap
    // A model's goes round while hovered (its animation, previews.rs).
    const img = thumb ? h('img', {src: thumb.url, alt: '', width: 64, height: 64, loading: 'lazy'}) : null
    const moving = p.animation && img ? {
        onpointerenter: () => { img.src = p.animation.url },
        onpointerleave: () => { img.src = thumb.url },
    } : {}
    return h(`article.card.block${thumb ? '.with-thumb' : ''}`, moving,
        thumb ? h('a.card-thumb', {href: `/post/${p.id}`, tabindex: -1}, img) : null,
        h('div.card-head', {}, h('a.card-title', {href: `/post/${p.id}`}, head), versionBadge(p)),
        h('div.meta.text-muted', {},
            byline(p.author), ' · ', when(p.created),
            p.credits?.length ? h('span', {}, ' · ', ...credits(p)) : '',
            p.answers.length ? ` · ${tr('ответ на {n}', {n: p.answers.length})}` : '',
            p.files?.length ? ` · ${tr('файлов: {n}', {n: p.files.length})}` : ''),
        p.tags.length ? h('div.tags', {}, ...p.tags.map(t => tagLink([t]))) : null)
}

/**
 * A model or a texture in a list: a square tile, its picture (a model's
 * preview, going round while hovered; a texture's own) over its title.
 */
export function tile(p) {
    const pic = p.preview ?? p.minimap
    const img = pic ? h('img', {src: pic.url, alt: '', loading: 'lazy'}) : null
    const moving = p.animation && img ? {
        onpointerenter: () => { img.src = p.animation.url },
        onpointerleave: () => { img.src = pic.url },
    } : {}
    return h('a.tile', {href: `/post/${p.id}`, ...moving},
        h('span.tile-pic', {}, img ?? icon(p.tags.some(t => t.id === 'texture') ? 'image' : 'model')),
        h('span.tile-title', {}, p.title ?? '…'))
}

/** Posts with all `tags` (none: all; by `author` if given), newest first, more on asking. */
/**
 * Posts as cards, 50 at a time: `tags` all of them, `author` posted by
 * that user, `credit` made by that author (`<author>`: any of their names),
 * `hidden` without the user's hidden sets of tags (the New list's).
 * @param {{tags?: string[], author?: string, credit?: string, hidden?: boolean}} o
 */
export async function postList(box, {tags = [], not = [], author, credit, hidden, kind, tiles} = {}) {
    const list = h(tiles ? 'div.tiles' : 'div.cards')
    box.append(list)
    let last = null
    /** The next page; whether there may be more. */
    const load = async () => {
        const q = new URLSearchParams()
        if (tags.length) q.set('tags', tags.join(','))
        if (not.length) q.set('not', not.join(','))
        if (kind) q.set('kind', kind)
        if (author) q.set('author', author)
        if (credit) q.set('credit', credit)
        if (hidden) q.set('hidden', '1')
        if (last) q.set('before', last)
        let items
        try {
            items = await api(`posts?${q}`)
        } catch (e) {
            list.append(h('p.text-muted', {}, tr('Не удалось загрузить: {e}', {e: e.message})))
            return false
        }
        if (!items.length && !last) list.append(h('p.text-muted', {}, tr('Постов пока нет.')))
        list.append(...items.map(tiles ? tile : card))
        last = items.at(-1)?.id
        return items.length === 50
    }
    if (await load()) box.append(moreButton([icon('more'), h('span.label', {}, tr('Ещё'))], load))
}

/**
 * Tags narrowing a list, the same everywhere (Models, Textures, Maps,
 * /t/, a user's posts, an author's works): the chosen ones chips with ×
 * (those in filled, those left out struck through), then the tags the
 * posts left have, each with how many it'd leave: clicked, it's in; its
 * − leaves its posts out. Kept in the address (`?tags=a,b&not=c`; a page
 * whose tags are its path, /t/a+b: `path(in)`), drawn again in place.
 * `scope` what's counted (`{kind, author, credit}`, as /api/tags has
 * them); `show({on, off})` the list drawn again (the tags chosen).
 */
export async function tagFilter(box, {scope = {}, tags: start, path, show}) {
    const q = new URLSearchParams(location.search)
    const ids = k => (q.get(k) ?? '').split(',').filter(Boolean)
    let on = await tagsOf(start ?? ids('tags'))
    let off = await tagsOf(ids('not'))
    const chips = h('div.chips')
    box.append(chips)
    let asked = 0
    const draw = async () => {
        const n = ++asked
        const s = new URLSearchParams(location.search)
        const set = (k, list) => list.length ? s.set(k, list.map(t => t.id).join(',')) : s.delete(k)
        if (!path) set('tags', on)
        set('not', off)
        const base = path ? path(on) : location.pathname
        history.replaceState(history.state, '', s.size ? `${base}?${s}` : base)
        const ask = new URLSearchParams(Object.entries(scope).filter(([, v]) => v))
        if (on.length) ask.set('with', on.map(t => t.id).join(','))
        if (off.length) ask.set('not', off.map(t => t.id).join(','))
        const shown = show({on, off})
        const more = await api(`tags?${ask}`).catch(() => [])
        if (n !== asked) return
        const offered = more.filter(t => t.count && !on.some(x => x.id === t.id) && !off.some(x => x.id === t.id))
        const go = f => () => { f(); draw() }
        chips.replaceChildren(
            ...on.map(t => h('button.chip.chosen', {type: 'button', 'data-tip': tr('Убрать'), onclick: go(() => { on = on.filter(x => x !== t) })}, t.name, icon('close'))),
            ...off.map(t => h('button.chip.excluded', {type: 'button', 'data-tip': tr('Показывать снова'), onclick: go(() => { off = off.filter(x => x !== t) })}, h('s', {}, t.name), icon('close'))),
            ...offered.map(t => h('span.chip.offered', {},
                h('button.chip-in', {type: 'button', onclick: go(() => { on = [...on, t] })}, t.name, h('span.chip-count', {}, String(t.count))),
                h('button.chip-out', {type: 'button', 'data-tip': tr('Исключить'), 'aria-label': tr('Исключить {tag}', {tag: t.name}), onclick: go(() => { off = [...off, t] })}, '−'))))
        await shown
    }
    await draw()
}

/**
 * A kind's page (Models, Textures: tiles; Maps: cards): its posts (not
 * every one tagged so: an article about models isn't a model), narrowed
 * by tags (`tagFilter`).
 */
export async function kindTiles(main, title, kind, {tiles = true} = {}) {
    document.title = `${title} · WarRaft`
    main.append(h('h1', {}, title))
    document.querySelector('.new-post').href = `/new?kind=${kind}`
    const list = h('div')
    await tagFilter(main, {scope: {kind}, show: async ({on, off}) => {
        list.replaceChildren()
        await postList(list, {kind, tiles, tags: on.map(t => t.id), not: off.map(t => t.id)})
    }})
    main.append(list)
}

/** /t/a+b: the posts with all those tags (`tagFilter`, its path the tags). */
export async function tagged(main, ids) {
    const head = h('h1')
    main.append(head)
    const list = h('div')
    await tagFilter(main, {tags: ids, path: on => `/t/${on.map(t => encodeURIComponent(t.id)).join('+')}`, show: async ({on, off}) => {
        const title = on.length ? '#' + on.map(t => t.name).join(' #') : tr('Посты')
        head.textContent = title
        document.title = `${title} · WarRaft`
        // The top's "new post" starts one with these tags.
        document.querySelector('.new-post').href = `/new?tags=${on.map(t => encodeURIComponent(t.name)).join(',')}`
        list.replaceChildren()
        await postList(list, {tags: on.map(t => t.id), not: off.map(t => t.id)})
    }})
    main.append(list)
}

/**
 * The New list: the posts, but those with all the tags of a set the user
 * hid (kept on their profile, src/hidden.rs). The sets are shown above
 * it, each taken away there; "Hide tags" makes one: tags picked (as
 * they're typed, the known ones offered), OK.
 */
export async function newList(main) {
    const bar = h('div.hidden-bar')
    const list = h('div')
    main.append(bar, list)
    const user = await me()
    let sets = user ? await api('me/hidden').catch(() => []) : []
    const reload = async () => {
        list.replaceChildren()
        await postList(list, {hidden: true})
    }
    const save = async next => {
        try {
            sets = await api('me/hidden', {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({sets: next.map(s => s.map(t => t.id))})})
        } catch (e) {
            return e.message
        }
        draw()
        await reload()
        return null
    }
    const draw = () => {
        const button = user
            ? h('button.hide-tags', {type: 'button', onclick: () => pick()}, icon('hide'), ' ', tr('Скрыть теги'))
            : h('a.hide-tags', {href: `/api/auth/login?back=${encodeURIComponent(location.pathname)}`, 'data-tip': tr('Войдите, чтобы скрывать теги')}, icon('hide'), ' ', tr('Скрыть теги'))
        bar.replaceChildren(h('div.hidden-row', {}, button,
            sets.length ? h('span.text-muted', {}, tr('Не показываются посты со всеми тегами набора:')) : null,
            ...sets.map((s, i) => h('span.hidden-set', {}, '#' + s.map(t => t.name).join(' #'),
                h('button.icon-button.small', {type: 'button', 'data-tip': tr('Показывать снова'), 'aria-label': tr('Показывать снова'), onclick: () => save(sets.filter((_, j) => j !== i))}, icon('close'))))))
    }
    /** A set picked: its tags as chips, the known ones offered as typed. */
    const pick = () => {
        const chosen = []
        const chips = h('span.hidden-chips')
        const input = h('input.hidden-input', {type: 'text', placeholder: tr('Тег…'), 'aria-label': tr('Тег…')})
        const offer = h('div.hidden-offer')
        const error = h('p.text-muted.hidden-error')
        const drawChips = () => chips.replaceChildren(...chosen.map((t, i) => h('span.hidden-set', {}, '#' + t.name,
            h('button.icon-button.small', {type: 'button', 'aria-label': tr('Убрать'), onclick: () => { chosen.splice(i, 1); drawChips(); input.focus() }}, icon('close')))))
        const add = t => {
            if (!chosen.some(c => c.id === t.id)) chosen.push(t)
            input.value = ''
            offer.replaceChildren()
            drawChips()
            input.focus()
        }
        let asked = 0
        input.addEventListener('input', async () => {
            const q = input.value.trim().replace(/^#/, '')
            const n = ++asked
            const found = q ? await api(`tags/search?q=${encodeURIComponent(q)}`).catch(() => []) : []
            if (n !== asked) return
            offer.replaceChildren(...found.slice(0, 10).map(t => h('button.tag', {type: 'button', onclick: () => add(t)}, '#' + t.name, t.count ? h('span.tag-count', {}, String(t.count)) : null)))
        })
        input.addEventListener('keydown', e => {
            if (e.key === 'Enter') {
                e.preventDefault()
                const first = offer.querySelector('button')
                if (first) first.click()
                else if (!input.value.trim() && chosen.length) ok()
            } else if (e.key === 'Backspace' && !input.value && chosen.length) {
                chosen.pop()
                drawChips()
            } else if (e.key === 'Escape') {
                draw()
            }
        })
        const ok = async () => {
            if (!chosen.length) return input.focus()
            error.textContent = (await save([...sets, chosen])) ?? ''
        }
        bar.replaceChildren(h('div.hidden-pick.block', {},
            h('p.text-muted', {}, tr('Посты, у которых есть все теги набора, не будут показываться в «Новом». Наборов может быть несколько.')),
            h('div.hidden-row', {}, chips, input),
            offer,
            h('div.hidden-row', {}, h('button', {type: 'button', onclick: ok}, tr('OK')), h('button', {type: 'button', onclick: draw}, tr('Отмена'))),
            error))
        input.focus()
    }
    draw()
    await postList(list, {hidden: true})
}

/** /t/a+b: posts with all those tags. */
export function byTags(main, rest) {
    return tagged(main, rest.split('+').map(decodeURIComponent).filter(Boolean))
}

/**
 * Drafts: what's typed in a post's form, kept in the tab (sessionStorage)
 * as it's typed, till it's sent or its form closed; a form drawn again
 * (the language switched, the page reloaded or come back to) starts from
 * it, and a thread's reply forms with one are opened again.
 */
const draftKey = o => `draft:${o.edit ? `edit:${o.edit.id}` : o.propose ? `propose:${o.propose}` : o.translate ? `translate:${o.reply}:${o.translate}` : o.reply ? `reply:${o.reply}` : `new:${(o.answers ?? []).join(',')}|${(o.tags ?? []).join(',')}`}`
const hasDraft = reply => sessionStorage.getItem(draftKey({reply})) !== null

/** How deep a thread nests on its page; deeper: "continue" to its own. */
const NEST = 8

/** A post's actions: reply (a form under it), edit (its author's), delete (its author's, or by the right). */
function actions(p, user, {onReply, onEdit, onPropose, onDeleted}) {
    const button = (name, tip, onclick) => h('button.icon-button.small', {type: 'button', 'aria-label': tip, 'data-tip': tip, onclick}, icon(name))
    const del = button('trash', tr('Удалить'), () => {
        // What goes: its title, else its text's start.
        const words = (p.title ?? p.text.replace(/<[^>]*>[^<]*<\/[^>]*>/g, '').replace(/\s+/g, ' ').trim())
        const what = words.length > 120 ? `${words.slice(0, 120)}…` : words
        confirmUnder(del.closest('.reply-body, article.post'), {
            question: tr('Удалить пост?'),
            details: [what && `«${what}»`, tr('Ответы на него останутся. Его можно восстановить 30 дней: «Мои файлы» → «Удалённые посты».')].filter(Boolean),
            action: async () => {
                await api(`posts/${p.id}`, {method: 'DELETE'})
                onDeleted()
            },
        })
    })
    const report = button('flag', tr('Пожаловаться'), () => confirmUnder(report.closest('.reply-body, article.post'), {
        question: tr('Пожаловаться на пост?'),
        details: [tr('Что не так: нарушены права, правила сайта, другое. Жалобу увидят те, у кого есть право «Жалобы».')],
        text: tr('Что не так'),
        button: {icon: 'flag', label: tr('Отправить')},
        action: async why => {
            await api(`posts/${p.id}/report`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({why})})
            report.dataset.tip = tr('Жалоба отправлена.')
            report.classList.add('done')
        },
    }))
    return h('div.actions', {},
        user ? button('reply', tr('Ответить'), onReply) : null,
        p.writers?.includes(user?.id) ? button('edit', tr('Изменить'), onEdit) : user ? button('edit', tr('Предложить правку'), onPropose) : null,
        user?.id === p.author.id || user?.rights?.includes('delete_posts') ? del : null,
        user ? report : null)
}

/** A long post's reply button again at its end (no scrolling up to answer). */
const replyFoot = (user, onReply) => user && h('div.post-foot', {}, h('button.small', {type: 'button', onclick: onReply}, icon('reply'), tr('Ответить')))

/** A text long enough for a reply button at its end too. */
const LONG = 1500

/**
 * `el` back where it was (`top`, its top on screen before a change):
 * the page scrolled by what moved it; the page kept long enough for
 * that (what's gone under it would otherwise pull it down).
 */
function keepInPlace(el, top) {
    const page = document.getElementById('page')
    const need = scrollY + el.getBoundingClientRect().top - top + innerHeight
    if (document.documentElement.scrollHeight < need) page.style.minHeight = `${need - page.getBoundingClientRect().top - scrollY}px`
    scrollBy({top: el.getBoundingClientRect().top - top, behavior: 'instant'})
}

/** A declaration's post: the posts whose code has its name (src/declarations.rs `used_in`). */
/** A model's textures (assets.rs): each a small tile (its post's, else its path). */
function texturesOf(p) {
    if (!p.textures?.length) return null
    return h('section.asset-links', {}, h('h3.text-muted', {}, tr('Текстуры')),
        h('div.tiles.small', {}, ...p.textures.map(x => {
            const body = [h('span.tile-pic', {}, x.picture ? h('img', {src: x.picture, alt: '', loading: 'lazy'}) : icon('image')), h('span.tile-title', {}, x.post?.title ?? x.path ?? '…')]
            return x.post ? h('a.tile', {href: `/post/${x.post.id}`, 'data-tip': x.path ?? ''}, ...body) : h('span.tile.missing', {'data-tip': tr('Этой текстуры на сайте нет')}, ...body)
        })))
}

/** A texture's models (assets.rs): where it's used, each a small tile. */
function usedBy(p) {
    if (!p.used_by) return null
    return h('section.asset-links', {}, h('h3.text-muted', {}, tr('Где используется')),
        p.used_by.length
            ? h('div.tiles.small', {}, ...p.used_by.map(m => h('a.tile', {href: `/post/${m.id}`},
                h('span.tile-pic', {}, m.preview ? h('img', {src: m.preview, alt: '', loading: 'lazy'}) : icon('model')),
                h('span.tile-title', {}, m.title ?? '…'))))
            : h('p.text-muted', {}, tr('Ни одна модель на сайте её не использует.')))
}

/**
 * Opened in VS Code (the WarRaft extension's `vscode://` link): a model
 * or a texture in its viewer, the game's from the user's own game.
 */
function openInCode(p) {
    if (!p.tags.some(t => t.id === 'model' || t.id === 'texture')) return null
    const q = new URLSearchParams({site: location.origin, post: p.id})
    return h('div.open-code', {}, h('a.button', {href: `vscode://WarRaft.wc3/open?${q}`}, icon('code'), h('span.label', {}, tr('Открыть в VS Code'))))
}

function usedIn(p) {
    if (!p.used_in?.length) return null
    return h('section.used-in', {}, h('h3.text-muted', {}, tr('Где используется')),
        h('ul', {}, ...p.used_in.map(u => h('li', {}, u.title
            ? h('a', {href: `/post/${u.id}`}, u.title)
            : [tr('ответ в '), h('a', {href: `/post/${u.of?.id ?? u.id}#p-${u.id}`}, u.of?.title ?? tr('обсуждении'))]))))
}

/** Who made it (`<author>`, as written): to the author's page. */
const credits = p => [tr(p.credits.length > 1 ? 'Авторы: ' : 'Автор: '), ...p.credits.flatMap((c, i) => [i ? ', ' : '', h('a.credit', {href: `/authors/${encodeURIComponent(c)}`}, c)])]

/**
 * An edit proposed (edits.rs): what it changes, as a diff, kept for
 * good. Its post's writers (or the right `edits`) pick its changes
 * (a click on one) and take them, or all: into the post's edit form
 * (opened if it isn't; pieces of several put together there), saved
 * as their edit. Each change says whether it's taken already, in the
 * post already, or can't go (the post changed there).
 */
function editProposed(pr, target, user, openEdit) {
    const taken = new Set((pr.taken ?? []).flatMap(t => t.changes))
    const diff = diffView(pr.diff ?? [])
    const said = h('span.text-muted')
    const may = user && target && (target.writers?.includes(user.id) || user.rights?.includes('edits'))
    const picked = new Set()
    const lines = c => diff.querySelectorAll(`[data-c="${c}"]`)
    for (const c of taken) lines(c).forEach(l => l.classList.add('taken'))
    const take = async all => {
        const form = openEdit?.(pr.post)
        if (!form?.editor) return
        const want = all ? null : [...picked]
        try {
            const r = await api(`proposals/${pr.id}/merge`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({onto: form.editor.value, take: want})})
            const put = r.states.map((s, c) => s === 'ok' && (!want || want.includes(c)) ? c : null).filter(c => c !== null)
            const stuck = (want ?? r.states.map((_, c) => c)).filter(c => r.states[c] === 'conflict')
            if (put.length) {
                form.editor.value = r.text
                form.took.push({proposal: pr.id, changes: put})
            }
            said.textContent = tr('Взято в форму правки: {n}', {n: put.length}) + (stuck.length ? ` · ${tr('не легло (там уже изменено): {n}', {n: stuck.length})}` : '')
            picked.clear()
            diff.querySelectorAll('.picked').forEach(l => l.classList.remove('picked'))
            form.scrollIntoView({block: 'nearest'})
        } catch (e) {
            said.textContent = e.message
        }
    }
    const box = h('details.edit-diff', {},
        h('summary', {}, tr('правка текста (версия {n})', {n: pr.base}), taken.size ? h('span.text-muted', {}, ' · ', tr('взято изменений: {n}', {n: taken.size})) : ''),
        may ? h('p.text-muted', {}, tr('Щёлкните изменения, чтобы выбрать, и возьмите их в правку поста: можно собрать текст из нескольких предложений.')) : null,
        diff,
        may ? h('div.buttons', {},
            h('button', {type: 'button', onclick: () => take(false)}, icon('check'), h('span.label', {}, tr('Взять выбранное'))),
            h('button', {type: 'button', onclick: () => take(true)}, icon('check'), h('span.label', {}, tr('Взять всё'))),
            said) : null)
    if (may) {
        diff.classList.add('pickable')
        diff.addEventListener('click', e => {
            const c = e.target.closest('[data-c]')?.dataset.c
            if (c === undefined) return
            const on = !picked.has(+c)
            on ? picked.add(+c) : picked.delete(+c)
            lines(c).forEach(l => l.classList.toggle('picked', on))
        })
        // Against the post as it is: there already, or can't go.
        box.addEventListener('toggle', async () => {
            if (!box.open || box.dataset.checked) return
            box.dataset.checked = '1'
            const r = await api(`proposals/${pr.id}/merge`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({onto: target.text, take: []})}).catch(() => null)
            r?.states.forEach((s, c) => s !== 'ok' && lines(c).forEach(l => l.classList.add(s)))
        })
    }
    return box
}

/**
 * What an answer proposes to the post it answers (`<tags add>` …, kept
 * apart from its text), above it: each with its votes; anyone signed in
 * votes, the vote of who decides it (the post's author, the right to)
 * applies or rejects it; a decided one says who decided it.
 */
function proposalsOf(p, user, onDecided, posts = {}, openEdit = null) {
    if (!p.proposals?.length) return null
    const says = pr => pr.what === 'tags'
        ? [pr.op === 'add' ? '+ ' : '− ', h('a.tag', {href: `/t/${encodeURIComponent(pr.value)}`}, `#${pr.name}`)]
        : pr.what === 'translation'
            ? [tr('перевод {from} → {into}, блоков: {n}', {from: pr.source, into: pr.value, n: pr.units})]
        : pr.what === 'edit'
            ? [editProposed(pr, posts[pr.post], user, openEdit)]
            : [pr.op === 'add' ? tr('автор: ') : tr('убрать автора: '), h('b', {}, pr.name)]
    const right = {tags: 'tags', translation: 'translations', edit: 'edits'}
    const row = pr => {
        // An edit isn't decided (its pieces are taken): voted on.
        const decides = pr.what !== 'edit' && user && ((pr.what === 'author' ? pr.post_writers?.[0] === user.id : pr.post_writers?.includes(user.id)) || user.rights?.includes(right[pr.what] ?? 'authors'))
        const mine = user && (pr.for.includes(user.id) ? true : pr.against.includes(user.id) ? false : null)
        const vote = accept => async () => {
            try {
                await api(`proposals/${pr.id}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({accept})})
                onDecided()
            } catch (e) {
                el.append(h('span.text-muted', {}, ` ${e.message}`))
            }
        }
        const button = (name, n, accept) => {
            const tip = decides ? (accept ? tr('Применить') : tr('Отвергнуть')) : (accept ? tr('Голос за') : tr('Голос против'))
            return h(`button.vote${mine === accept ? '.mine' : ''}`, {type: 'button', 'aria-label': tip, 'data-tip': tip, disabled: !user, onclick: vote(accept)}, icon(name), h('span', {}, String(n)))
        }
        const when = pr.decided ? new Date(pr.decided).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'}) : ''
        const el = h(`div.proposal.${pr.state}`, {},
            h('span.what', {}, ...says(pr)),
            pr.state === 'open'
                ? h('span.votes', {}, button('check', pr.for.length, true), button('close', pr.against.length, false))
                : h('span.text-muted', {'data-tip': when}, tr(pr.state === 'accepted' ? 'применил {name}' : 'отверг {name}', {name: pr.decided_by?.name ?? '?'})))
        return el
    }
    return h('div.proposals', {}, h('div.text-muted', {}, tr('Предлагает изменить пост:')), ...p.proposals.map(row))
}

/**
 * The reader's languages, in order (translations: each part of a post
 * in the first it's in): the ones set in Settings, else the browser's.
 */
export const readerLangs = () => localStorage.getItem('langs') || navigator.languages?.join(',') || navigator.language || ''

/** An answer translating its post: its text folded (it's the post again). */
const asTranslation = (t, el) => t.proposals?.some(pr => pr.what === 'translation')
    ? h('details.translation-text', {}, h('summary.text-muted', {}, tr('Текст перевода')), el)
    : el

/**
 * A post's languages (it says its own: `<lang>`): each one's share
 * translated; a note when some of it is in a language the reader reads
 * less (not translated yet); Translate: a form under the post, the text
 * to translate in it (the server's: the post in the language picked).
 */
function languagesOf(p, user, box) {
    if (!p.lang) return null
    const list = p.translations ?? []
    const first = readerLangs().split(',')[0]?.trim()
    const mixed = p.shown && new Set(p.shown.langs).size > 1
    const translate = async () => {
        const at = box()
        const open = at.querySelector(':scope > .translate-form')
        if (open) return open.remove()
        const from = h('select', {}, ...list.filter(l => l.percent > 0).map(l => h('option', {value: l.lang}, `${l.lang} (${l.percent}%)`)))
        const into = h('input', {placeholder: 'en, uk, zh…', size: 8, value: first && !list.some(l => l.lang === first) ? first.split('-')[0] : ''})
        const go = h('button.small', {type: 'submit'}, tr('Перевести'))
        const form = h('form.translate-form', {onsubmit: async e => {
            e.preventDefault()
            const pair = `${from.value} → ${into.value.trim()}`
            try {
                const s = await api(`posts/${p.id}/source?from=${encodeURIComponent(from.value)}`)
                form.replaceWith(composer({reply: p.id, translate: pair, start: `<translation>${pair}</translation>\n${s.text}`, compact: true, focus: true, onDone: () => location.reload()}))
            } catch (err) {
                form.append(h('span.text-muted', {}, ` ${err.message}`))
            }
        }}, tr('С '), from, tr(' на '), into, ' ', go,
            h('p.text-muted', {}, tr('Переведите блоки, которые знаете, остальные оставьте как есть. Код, ссылки, формулы и @слова не меняются.')))
        at.append(form)
    }
    return h('div.languages.text-muted', {},
        ...list.map((l, i) => h('span', {}, i ? ' · ' : '', h('b', {}, l.lang), l.lang === p.lang ? '' : ` ${l.percent}%`)),
        mixed ? h('span', {}, ' · ', tr('часть ещё не переведена')) : '',
        user ? h('span', {}, ' · ', h('button.link-button', {type: 'button', onclick: translate}, tr('Перевести'))) : '')
}

/** "edited", its time in the tip: its history's page. */
const edited = p => p.rev ? h('span', {}, ' · ', h('a.text-muted', {href: `/post/${p.id}/history`, 'data-tip': p.edited ? `${when(p.edited)} · ${tr('История правок')}` : tr('История правок')}, tr('изменено'))) : ''

/** The author's line, its actions (icons) at its right. */
const metaRow = (meta, acts) => h('div.meta-row', {}, meta, acts)

/**
 * /post/<id>: the post, what it answers, and its thread: answers of
 * answers to any depth, a tree (a post answering several in it under the
 * first), each answered in place; past [`NEST`] levels a branch goes on
 * on its own page.
 */
export async function post(main, id) {
    let v
    try {
        v = await api(`posts/${id}?langs=${encodeURIComponent(readerLangs())}`)
    } catch (e) {
        document.title = `${tr('Не найдено')} · WarRaft`
        bookHidden()
        main.append(h('h1', {}, tr('Нет такого поста')), h('p', {}, h('a', {href: '/'}, tr('На главную'))))
        return
    }
    const p = v.post
    const title = p.shown?.title ?? p.title
    document.title = `${title ?? tr('Пост')} · WarRaft`
    // A book's (its sidebar): its tree beside the page.
    bookShown(v.series, p.id)
    // A map's: its room in the chat.
    if (p.tags.some(t => t.id === 'map')) chatMap(p.id, title ?? '')
    const user = await me()
    // Shown again (a reply made, a post deleted), the place kept.
    const again = hash => {
        history.replaceState(null, '', `/post/${id}${hash ? `#${hash}` : ''}`)
        dispatchEvent(new PopStateEvent('popstate'))
    }
    /**
     * A reply's form put under `box` (once; a second click takes it
     * away); the reply shown where it is: here, or deeper than this page
     * nests, on its branch's page.
     */
    const replyUnder = (box, to, depth, focus = true) => {
        const open = box.querySelector(':scope > .post-form')
        // Closed: its draft dropped.
        if (open) {
            sessionStorage.removeItem(draftKey({reply: to}))
            return open.remove()
        }
        const form = composer({reply: to, compact: true, focus, onDone: newId => {
            if (depth < NEST) return again(`p-${newId}`)
            history.pushState(null, '', `/post/${to}#p-${newId}`)
            dispatchEvent(new PopStateEvent('popstate'))
        }})
        box.append(form)
    }
    /**
     * An edit of another's post proposed: its text in a form under it
     * (`<edit>` its id and version first); sent, its answer shown.
     */
    const proposeIn = (box, t) => {
        const open = box.querySelector(':scope > .post-form.proposing')
        if (open) {
            sessionStorage.removeItem(draftKey({propose: t.id}))
            return open.remove()
        }
        const form = composer({propose: t.id, start: `<edit>${t.id} ${t.rev}</edit>\n${t.text}`, compact: t.id !== p.id, onDone: () => {}})
        form.classList.add('proposing')
        box.append(form)
    }
    /** The post's text in a form under it (a second click takes it away); saved: shown again. */
    const editIn = (box, t) => {
        const open = box.querySelector(':scope > .post-form.editing')
        if (open) {
            sessionStorage.removeItem(draftKey({edit: t}))
            return open.remove()
        }
        const form = composer({edit: t, compact: t.id !== p.id, onDone: () => again(t.id === p.id ? '' : `p-${t.id}`)})
        box.append(form)
        return form
    }
    // The posts here by id; a post's edit form (opened if it isn't), by its id.
    const byId = Object.fromEntries([p, ...v.thread].map(x => [x.id, x]))
    const openers = new Map()
    const openEdit = id => document.querySelector(`form.editing[data-post="${id}"]`) ?? openers.get(id)?.()

    // A series' post (its place in the contents of the post it answers):
    // ← the one before · the contents · the one after →. Not on the
    // book's own page (`n` none).
    const series = () => v.series?.n && h('nav.series', {},
        v.series.prev ? h('a.prev', {href: `/post/${v.series.prev.id}`}, '← ', v.series.prev.title) : h('span'),
        h('a.of', {href: `/post/${v.series.of.id}`}, v.series.of.title, h('span.text-muted', {}, ` · ${v.series.n} / ${v.series.count}`)),
        v.series.next ? h('a.next', {href: `/post/${v.series.next.id}`}, v.series.next.title, ' →') : h('span'))
    // The contents (in the series' bar) not again as a card.
    const answered = v.answers.filter(a => a.id !== v.series?.of.id)
    if (answered.length) main.append(h('section.answers-to', {}, h('h3.text-muted', {}, tr('Ответ на')), h('div.cards', {}, ...answered.map(card))))
    const note = sessionStorage.getItem('note')
    sessionStorage.removeItem('note')
    if (note) main.append(h('div.callout.block', {}, note))
    openers.set(p.id, () => editIn(head, p))
    const head = h('article.post.block', {},
        title ? h('div.post-head', {}, h('h1', {}, title), versionBadge(p)) : null,
        p.declaration ? render(`\`\`\`jass\n${p.declaration}\n\`\`\``, {post: p.id}) : null,
        metaRow(h('div.meta.text-muted', {}, byline(p.author), ' · ', when(p.created), edited(p), p.credits?.length ? h('span', {}, ' · ', ...credits(p)) : ''),
            actions(p, user, {onReply: () => replyUnder(head, p.id, 0), onEdit: () => editIn(head, p), onPropose: () => proposeIn(head, p), onDeleted: () => history.back()})),
        proposalsOf(p, user, () => again(), byId, openEdit),
        languagesOf(p, user, () => head),
        pictures(p),
        p.text ? render(p.shown?.text ?? p.text, {post: p.id, by: p.author?.id}) : null,
        filesOf(p),
        openInCode(p),
        texturesOf(p),
        usedBy(p),
        alikeOf(p),
        p.tags.length ? h('div.tags', {}, ...p.tags.map(t => tagLink([t]))) : null,
        usedIn(p),
        (p.text?.length ?? 0) > LONG ? replyFoot(user, () => replyUnder(head, p.id, 0)) : null)
    if (user && hasDraft(p.id)) replyUnder(head, p.id, 0, false)
    if (v.series?.n) main.append(series())
    main.append(head)
    if (v.series?.n) main.append(series())

    // The tree: each post under the first post it answers that's here.
    const here = new Set([p.id, ...v.thread.map(t => t.id)])
    const children = new Map()
    for (const t of v.thread) {
        const parent = t.answers.find(a => here.has(a) && a !== t.id) ?? p.id
        if (!children.has(parent)) children.set(parent, [])
        children.get(parent).push(t)
    }
    const count = id => (children.get(id) ?? []).reduce((n, c) => n + 1 + count(c.id), 0)
    // The contents' posts (a series: each read on its own page) folded to their titles.
    const contents = new Set(v.contents ?? [])
    const node = (t, depth) => {
        const kids = children.get(t.id) ?? []
        const folded = contents.has(t.id)
        const content = h('div.reply-content', {hidden: folded},
            proposalsOf(t, user, () => again(`p-${t.id}`), byId, openEdit),
            pictures(t),
            t.text ? asTranslation(t, render(t.text, {post: t.id, by: t.author?.id})) : null,
            filesOf(t),
            t.tags.length ? h('div.tags', {}, ...t.tags.map(tag => tagLink([tag]))) : null,
            (t.text?.length ?? 0) > LONG ? replyFoot(user, () => replyUnder(body, t.id, depth)) : null)
        openers.set(t.id, () => editIn(body, t))
        const body = h('div.reply-body', {},
            metaRow(h('div.meta.text-muted', {},
                byline(t.author), ' · ',
                h('a.text-muted', {href: `/post/${t.id}`, 'data-tip': tr('Ссылка на этот ответ')}, when(t.created)), edited(t)),
                actions(t, user, {onReply: () => replyUnder(body, t.id, depth), onEdit: () => editIn(body, t), onPropose: () => proposeIn(body, t), onDeleted: () => again()})),
            t.title ? h('div.post-head', {}, h('h4', {}, folded ? h('a', {href: `/post/${t.id}`}, t.title) : t.title), versionBadge(t)) : null,
            content)
        if (folded) {
            const open = h('button.icon-button.small.reply-fold', {type: 'button', 'aria-expanded': 'false', 'aria-label': tr('Показать здесь'), 'data-tip': tr('Показать здесь')}, icon('more'))
            open.addEventListener('click', () => {
                const before = body.getBoundingClientRect().top
                const shut = content.hidden = !content.hidden
                const tip = shut ? tr('Показать здесь') : tr('Свернуть')
                open.dataset.tip = tip
                open.setAttribute('aria-label', tip)
                open.setAttribute('aria-expanded', String(!shut))
                keepInPlace(body, before)
            })
            body.querySelector('.meta-row > .actions').prepend(open)
        }
        if (user && hasDraft(t.id)) replyUnder(body, t.id, depth, false)
        const el = h('div.reply', {id: `p-${t.id}`}, body)
        if (kids.length && depth >= NEST) {
            el.append(h('a.reply-more', {href: `/post/${t.id}`}, tr('Продолжить ветку ({n}) →', {n: count(t.id)})))
        } else if (kids.length) {
            const replies = h('div.replies', {}, ...kids.map(k => node(k, depth + 1)))
            // Folded by the chevron beside its actions, how many beside it
            // (a contents' post's at first).
            const fold = h('button.icon-button.small.reply-fold', {type: 'button'}, h('span.reply-count', {}, String(count(t.id))), icon('more'))
            const shutAs = shut => {
                replies.hidden = shut
                const tip = shut ? tr('Развернуть ({n})', {n: count(t.id)}) : tr('Свернуть')
                fold.dataset.tip = tip
                fold.setAttribute('aria-label', tip)
                fold.setAttribute('aria-expanded', String(!shut))
            }
            shutAs(folded)
            fold.addEventListener('click', () => {
                // The post folded or unfolded stays where it is on screen.
                const before = body.getBoundingClientRect().top
                shutAs(!replies.hidden)
                keepInPlace(body, before)
            })
            body.querySelector('.meta-row > .actions').append(fold)
            el.append(replies)
        }
        return el
    }
    const top = children.get(p.id) ?? []
    main.append(h('section.thread', {},
        h('h3', {}, v.thread.length ? tr('Обсуждение ({n})', {n: `${v.thread.length}${v.more ? '+' : ''}`}) : tr('Ответов пока нет')),
        ...top.map(t => node(t, 1)),
        v.more ? h('p.text-muted', {}, tr('Показана только часть: дальше — по ссылкам на ответы.')) : null))
    // A reply just made (or a link to one): shown.
    const target = location.hash && document.getElementById(location.hash.slice(1))
    if (target) {
        target.classList.add('just')
        target.scrollIntoView({block: 'center'})
    }
}

/** /new?answers=a,b&tags=x: a new post (signed in). */
export async function newPost(main) {
    document.title = `${tr('Новый пост')} · WarRaft`
    main.append(h('h1', {}, tr('Новый пост')))
    if (!await me()) {
        main.append(h('p', {}, ...tr('Чтобы писать, {link}.').split(/(\{link\})/).map(s => s === '{link}' ? h('a', {href: '/api/auth/login'}, tr('войдите через Discord')) : s)))
        return
    }
    const q = new URLSearchParams(location.search)
    main.append(composer({
        answers: q.get('answers')?.split(',').filter(Boolean),
        tags: (q.get('tags') ?? '').split(',').filter(Boolean),
        kind: ['map', 'model', 'texture'].includes(q.get('kind')) ? q.get('kind') : null,
        onDone: id => {
            history.replaceState(null, '', `/post/${id}`)
            dispatchEvent(new PopStateEvent('popstate'))
        },
    }))
}

/**
 * A post's form: its text (the elements in it: src/meta.rs on the
 * server, md.mjs here), files picked, pasted or dropped into it.
 * `reply`: an answer written in a thread, compact, its <reply> added
 * when it's sent (not in the text); else `answers` or `tags` start it.
 * `edit`: a post written anew (its text in it, saved in place).
 * Its draft kept (`draftKey`); `focus: false` not focused (a form
 * opened again by its draft).
 * @param {{reply?: string, edit?: object, compact?: boolean, focus?: boolean, answers?: string[], tags?: string[], onDone: (id: string) => void}} o
 */
function composer(o) {
    const status = h('p.text-muted')
    const attached = h('div.images')
    // An edit's conflict, if there's one (`changed`).
    const conflict = h('div.conflict')
    // Its ```jass blocks' problems (code.rs), told before it's sent; the
    // text sent all the same once it's asked for.
    const problemsBox = h('div.code-problems')
    let sendAnyway = null
    const key = draftKey(o)
    const draft = sessionStorage.getItem(key)
    // An edit: the post's version it's made from (its draft's, if one is kept).
    const baseKey = `${key}:rev`
    let base = o.edit ? Number(sessionStorage.getItem(baseKey) ?? o.edit.rev ?? 0) : null
    const start = o.start ?? (o.edit ? o.edit.text
        : o.reply ? ''
        : o.answers?.length ? `<reply>${o.answers.join(' ')}</reply>\n\n`
        : o.kind ? `<title></title>\n<${o.kind}></${o.kind}>\n<tags></tags>\n\n`
        : `<title></title>\n<tags>${(o.tags ?? []).join(' ')}</tags>\n\n`)
    /** `word` added to the element `name` (made at the start if there's none). */
    const addTo = (name, word) => {
        const v = text.value
        const el = parse(v).parts.find(p => p.type === 'meta' && p.name === name)
        if (!el) {
            text.value = `<${name}>${word}</${name}>\n${v}`
            return
        }
        const close = el.parts.at(-1).mark[0]
        const inner = v.slice(el.parts[0].mark[1], close)
        if (inner.split(/\s+/).includes(word)) return
        // A space before it unless it's the first or one is there.
        text.value = v.slice(0, close) + (inner.trim() && !/\s$/.test(inner) ? ' ' : '') + word + v.slice(close)
    }
    // A file (dropped or pasted into the text, or picked): its room
    // checked first (the limits, what's used), then uploaded, then named
    // in <files>.
    const upload = async file => {
        status.textContent = tr('Загрузка {name}…', {name: file.name || tr('картинки')})
        try {
            const name = file.name || `image.${(file.type.split('/')[1] || 'png').replace('jpeg', 'jpg')}`
            // The file's own limit here; what it takes of the user's the
            // server says (the site may have it already: then nothing).
            const room = await api('files')
            const image = /^image\/(png|jpeg|gif|webp)$/.test(file.type)
            const max = image ? room.limits.image : room.limits.file
            if (file.size > max) throw new Error(tr(image ? '{name}: {size}, а картинка — до {max}' : '{name}: {size}, а файл — до {max}', {name, size: size(file.size), max: size(max)}))
            // A post's picture is kept as pixels (what it shows).
            const r = await fetch('/api/files', {method: 'POST', headers: {'X-Name': encodeURIComponent(name), ...(image ? {'X-As': 'pixels'} : {}), 'Content-Type': file.type || 'application/octet-stream'}, body: file})
            const v = await r.json()
            if (!r.ok) throw new Error(v?.error ?? r.statusText)
            addTo('files', v.id)
            attached.append(v.image ? h('img', {src: v.url, alt: v.name}) : h('span.download', {}, icon('download'), ' ', v.name))
            status.textContent = ''
        } catch (e) {
            status.textContent = tr('Не загружено: {e}', {e: e.message})
        }
    }
    const tagItems = async q => (await api(`tags/search?q=${encodeURIComponent(q)}`)).map(t => ({
        label: `#${t.name}`,
        // Its name if it's one word, else its id.
        insert: /^[\p{L}\p{N}_-]+$/u.test(t.name) ? t.name : t.id,
        hint: t.count ? `${t.count}` : '',
    }))
    // Known authors (any of their names): the name written in.
    const authorItems = async q => (await api(`authors?${new URLSearchParams(q.trim() ? {q: q.trim()} : {})}`)).slice(0, 10).map(a => ({
        label: a.name,
        hint: [a.linked && [a.user && tr('этот сайт'), a.hive && 'Hive', a.xgm && 'XGM', a.email && 'e-mail'].filter(Boolean).join(', '), tr('постов: {n}', {n: a.posts})].filter(Boolean).join(' · '),
        insert: a.name,
        after: '',
    }))
    // What's typed shown as it will be; images pasted or dropped uploaded.
    const text = editor({
        value: draft ?? start,
        // Kept as it's typed; nothing new in it: none.
        onInput: v => {
            if (v === start || !v.trim()) {
                sessionStorage.removeItem(key)
                sessionStorage.removeItem(baseKey)
            } else {
                sessionStorage.setItem(key, v)
                if (o.edit) sessionStorage.setItem(baseKey, String(base))
            }
        },
        placeholder: o.reply ? tr('Ваш ответ') : tr('Текст поста'),
        onPasteFiles: async list => {
            for (const f of list) await upload(f)
        },
        complete: {
            '#': tagItems,
            '<tags>': tagItems,
            '<tags add>': tagItems,
            '<tags rm>': tagItems,
            '<author>': authorItems,
            '<author add>': authorItems,
            '<author rm>': authorItems,
            '@': async q => (await api(`users/search?q=${encodeURIComponent(q)}`)).filter(u => u.username).map(u => ({
                label: u.name,
                insert: u.username,
                hint: `@${u.username}`,
                image: u.avatar,
            })),
        },
    })
    const picker = h('input', {type: 'file', multiple: true})
    picker.addEventListener('change', async () => {
        for (const f of picker.files) await upload(f)
        picker.value = ''
    })
    // Known tags: a click adds one to <tags>.
    const suggest = o.compact ? null : h('div.tags.suggest')
    if (suggest) api('tags').then(list => suggest.append(...list.slice(0, 30).map(t => h('button.tag', {type: 'button', onclick: () => addTo('tags', /^[\p{L}\p{N}_-]+$/u.test(t.name) ? t.name : t.id)}, '#' + t.name)))).catch(() => {})
    const code = s => h('code', {}, s)
    const form = h(`form.post-form.block${o.compact ? '.compact' : ''}${o.edit ? '.editing' : ''}`, o.edit ? {'data-post': o.edit.id} : {},
        o.compact ? null : h('p.text-muted.post-help', {},
            tr('Пост — это текст (markdown как в Discord). Его поля — элементы в начале строки: '),
            code(`<title>${tr('Заголовок')}</title>`), tr(' (у комментария не нужен), '), code('<tags>map jass</tags>'), tr(' (через пробел, любое написание), '),
            code(`<reply>${tr('id поста')}</reply>`), ', ', code('<files>…</files>'), tr(' (файлы, перетащенные в текст, добавляются сюда сами), '),
            code(`<author>${tr('Имя')}</author>`), tr(' (кто сделал; известные авторы подсказываются). Ctrl+B, I, U; # и @ подсказывают. '),
            tr('В ответе можно предложить правку поста, на который отвечаете: '), code('<tags add>…</tags>'), ', ', code('<tags rm>…</tags>'), ', ', code(`<author add>${tr('Имя')}</author>`), ', ', code(`<author rm>${tr('Имя')}</author>`),
            tr(' — за них голосуют, решает автор поста или модератор.')),
        text.element,
        suggest,
        h('label', {}, o.compact ? tr('Файлы (или перетащите в текст)') : tr('Файлы и картинки (или перетащите и вставьте прямо в текст)'), picker),
        attached,
        conflict,
        problemsBox,
        h('button', {type: 'submit'}, icon(o.edit ? 'save' : 'send'), h('span.label', {}, o.edit ? tr('Сохранить') : o.reply ? tr('Ответить') : tr('Опубликовать'))),
        status)
    // An edit whose post changed meanwhile: the post as it is now, and
    // the choice (take it, or put this text over it).
    const changed = now => {
        const take = h('button', {type: 'button'}, tr('Взять текущую'))
        const over = h('button', {type: 'button'}, tr('Сохранить мою поверх'))
        take.addEventListener('click', () => {
            text.value = now.text
            base = now.rev
            sessionStorage.removeItem(key)
            sessionStorage.removeItem(baseKey)
            conflict.replaceChildren()
        })
        over.addEventListener('click', () => {
            base = now.rev
            sessionStorage.setItem(baseKey, String(base))
            conflict.replaceChildren()
            form.requestSubmit()
        })
        conflict.replaceChildren(
            h('p', {}, tr('Пост изменился, пока вы его правили (например, приняли предложение). Ваш текст не сохранён и остаётся в редакторе.')),
            h('details', {open: true}, h('summary', {}, tr('Текущая версия')), h('pre.current', {}, now.text)),
            h('div.actions', {}, take, over))
    }
    /** The problems shown: each a link to its line; then send it as it is. */
    const codeProblems = (found, value) => {
        const lines = text.value.split('\n')
        const at = line => lines.slice(0, line - 1).reduce((n, l) => n + l.length + 1, 0)
        const anyway = h('button', {type: 'button'}, tr(o.edit ? 'Сохранить как есть' : 'Опубликовать как есть'))
        anyway.addEventListener('click', () => {
            sendAnyway = value
            form.requestSubmit()
        })
        problemsBox.replaceChildren(
            h('p', {}, icon('warning'), tr('В коде JASS ошибки синтаксиса (так его читает плагин; имена не проверяются):')),
            h('ul', {}, ...found.map(p => h('li', {}, h('a', {href: '#', onclick: e => {
                e.preventDefault()
                text.caret(at(p.line) + p.col - 1)
            }}, tr('строка {n}', {n: p.line})), ': ', h('code', {}, p.message)))),
            h('div.actions', {}, anyway))
    }
    // For edits proposed taken into it (editProposed): its text, what it took.
    form.editor = text
    form.took = []
    form.addEventListener('submit', async e => {
        e.preventDefault()
        try {
            // A thread's answer: what it answers put first (unless written).
            const value = o.reply && !parse(text.value).parts.some(p => p.type === 'meta' && p.name === 'reply') ? `<reply>${o.reply}</reply>\n${text.value}` : text.value
            if (/```v?jass\b/.test(value) && sendAnyway !== value) {
                const found = await api('code/check', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({text: text.value})}).catch(() => [])
                if (found.length) return codeProblems(found, value)
            }
            problemsBox.replaceChildren()
            const r = await api(o.edit ? `posts/${o.edit.id}` : 'posts', {method: o.edit ? 'PUT' : 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(o.edit ? {text: value, rev: base, took: form.took} : {text: value})})
            sessionStorage.removeItem(key)
            sessionStorage.removeItem(baseKey)
            // An edit proposed (<edit>, a declaration described already): the
            // post it's of, at its answer.
            if (r.edit) {
                history.pushState(null, '', `/post/${r.edit}#p-${r.id}`)
                return dispatchEvent(new PopStateEvent('popstate'))
            }
            // Authors only its poster changes: what was put back, said on the page shown again.
            if (r.authors_restored?.length || r.authors_dropped?.length)
                sessionStorage.setItem('note', tr('Авторов меняет только опубликовавший: возвращены {back}; не добавлены {gone}.', {back: r.authors_restored.join(', ') || '—', gone: r.authors_dropped.join(', ') || '—'}))
            o.onDone(r.id)
        } catch (err) {
            if (o.edit && err.status === 409 && err.body?.text !== undefined) return changed(err.body)
            status.textContent = tr(o.edit ? 'Не сохранено: {e}' : 'Не опубликовано: {e}', {e: err.message})
        }
    })
    // Where to write first: the title, or the text after the <reply>.
    if (o.focus !== false) queueMicrotask(() => text.caret(draft || o.edit ? (draft ?? start).length : start.startsWith('<title>') ? '<title>'.length : start.length))
    return form
}

/** /tags: every tag, the most used first. */
export async function allTags(main) {
    document.title = `${tr('Теги')} · WarRaft`
    main.append(h('h1', {}, tr('Теги')), h('p.text-muted', {}, tr('Всё на сайте находится по тегам. У тега есть названия на разных языках и другие написания, все они ведут к нему. Несколько тегов сразу: /t/model+asset.')))
    let tags = []
    try {
        tags = await api('tags')
    } catch (_) {
        // Shown as none.
    }
    main.append(tags.length
        ? h('div.tags', {}, ...tags.map(t => h('span', {}, tagLink([t]), h('span.text-muted', {}, ` ${t.count}`))))
        : h('p.text-muted', {}, tr('Тегов пока нет.')))
}
