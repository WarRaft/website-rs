// Posts: lists by tags, a post with what it answers and its answers, a
// new post, every tag.
import {inMaps, insideOf} from './found.mjs'
import {platformBar} from '../platforms.mjs'
import {icon} from '../icons.mjs'
import {listHead, chips} from '../list-head.mjs'
import {chatMap} from '../chat.mjs'
import {confirmUnder} from '../confirm.mjs'
import {h, api, me, moreButton, pageSignal} from '../dom.mjs'
import {size} from './files.mjs'
import {t as tr, locale} from '../i18n.mjs'
import {render, editor} from '../md-dom.mjs'
import {source} from '../code.mjs'
import {parse, plain} from '../md.mjs'
import {diffView} from './history.mjs'
import {bookShown, bookHidden} from '../book.mjs'
import {isWardrobe, modelCard} from '../model-card.mjs'
import {packPanel, isPacked, saidIn} from '../pack.mjs'
import {uploader, dropped} from '../uploader.mjs'
import {elementsPanel, withElement} from '../elements.mjs'

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})

/** The menu's page of a kind's posts. */
const KIND_PAGES = {map: '/maps', model: '/models', texture: '/textures'}

/** A post's tags, each a link to the posts with it: of `kind` (its page in the menu), else all (/t/). */
const tagsRow = (tags, kind) => tags.length ? h('div.tags', {}, ...tags.map(t => {
    const id = encodeURIComponent(t.id)
    return h('a.tag', {href: KIND_PAGES[kind] ? `${KIND_PAGES[kind]}?tags=${id}` : `/t/${id}`}, `#${t.name}`)
})) : null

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
export const tagsOf = ids => Promise.all(ids.map(id => api(`tags/${encodeURIComponent(id)}`).catch(() => null).then(t => t ?? {id, name: id})))

/** A file's kind by its extension, as its card's icon. */
const fileIcon = name => {
    const ext = name.split('.').pop().toLowerCase()
    return ['mdx', 'mdl'].includes(ext) ? 'model'
        : ['blp', 'tga', 'dds', 'png', 'jpg', 'jpeg'].includes(ext) ? 'image'
        : ['w3x', 'w3m', 'w3n'].includes(ext) ? 'map'
        : 'folder'
}

/**
 * One file as a card: its kind's icon, its name, what's said of it under
 * it (`notes`, the empty left out); with `url` the whole card downloads
 * it, else (the game's own file) it's only shown.
 */
export function fileCard(name, notes, url) {
    const body = [
        h('span.file-icon', {}, icon(fileIcon(name))),
        h('span.file-text', {}, h('span.file-name', {}, name), h('span.file-meta', {}, notes.filter(Boolean).join(' · '))),
    ]
    return url
        ? h('a.file-card', {href: url, 'data-tip': tr('Скачать')}, ...body, h('span.file-get', {}, icon('download')))
        : h('div.file-card.shown', {}, ...body)
}

/** A post's files: images shown, the rest as downloads. */
function filesOf(p) {
    // A map's newest version first, if its own files don't lead to it.
    const newest = p.latest && !(p.files ?? []).some(f => (f.latest ?? f).id === p.latest.id) ? p.latest : null
    if (!p.files?.length && !newest) return null
    // A closed file (src/closed.rs) a row, an image too: there's nothing to show.
    const images = (p.files ?? []).filter(f => f.image && !f.closed)
    const other = (p.files ?? []).filter(f => !f.image || f.closed)
    const row = f => f.closed
            // Access closed (a complaint): seen, never given.
            ? fileCard(f.name, [size(f.size), tr('доступ закрыт')])
            : f.game
            // The game's: no download (everyone has it in their own game).
            ? fileCard(f.name, [size(f.size), tr('файл игры — только просмотр')])
            : f.latest
            // A replaced version: its link leads to the newest.
            ? fileCard(f.latest.name, [size(f.latest.size), tr('версия {v}', {v: f.latest.version}), tr('заменила {v}', {v: f.version})], f.latest.url)
            : fileCard(f.name, [size(f.size), f.version && tr('версия {v}', {v: f.version})], f.url)
    return h('div.files', {},
        newest ? fileCard(newest.name, [size(newest.size), tr('последняя версия {v}', {v: newest.version})], newest.url) : null,
        images.length ? h('div.images', {}, ...images.map(f => h('a', {href: f.url, target: '_blank'}, h('img', {src: f.url, alt: f.name, loading: 'lazy'})))) : null,
        ...(other.length > 10 ? [h('details', {}, h('summary.text-muted', {}, tr('Файлы ({n})', {n: other.length})), ...other.map(row))] : other.map(row)))
}

/**
 * Its files' access closed, or opened again, last (src/closed.rs): who,
 * when, why; nothing if never.
 */
function accessOf(p) {
    const a = p.access
    if (!a) return null
    const said = a.closed ? 'Доступ к файлам закрыт {when}, {name}: {why}' : 'Доступ к файлам открыт снова {when}, {name}: {why}'
    return h('div.md', {}, h(`div.callout.${a.closed ? 'callout-warning' : 'callout-tip'}`, {}, tr(said, {when: when(a.at), name: a.by?.name ?? '?', why: a.why})))
}

/** How many alike are shown before "More". */
const ALIKE_FIRST = 6

/**
 * The posts with assets like its own (src/assets.rs `alike`: models by
 * the parts they share, textures by what they show) as tiles, the
 * likest first, a model's with how much: filled in when they come;
 * nothing if none.
 */
function alikeOf(p) {
    if (!p.files?.some(f => f.asset)) return null
    const box = h('section.alike')
    api(`posts/${p.id}/alike`).catch(() => []).then(list => {
        if (!list.length) return
        const tiles = h('div.tiles')
        const add = some => tiles.append(...some.map(q => tile(q, q.kind === 'model' ? h('span.tile-note', {'data-tip': tr('Насколько совпадают части модели, больше всего — геометрия')}, `${Math.round(q.score * 100)}%`) : null)))
        add(list.slice(0, ALIKE_FIRST))
        const rest = list.slice(ALIKE_FIRST)
        const more = rest.length ? h('button.more', {type: 'button', onclick: () => {
            add(rest)
            more.remove()
        }}, icon('more'), h('span.label', {}, `${tr('Ещё')} ${rest.length}`)) : null
        box.append(h('h3.text-muted', {}, tr('Похожие')), tiles, ...more ? [more] : [])
    })
    return box
}

/**
 * A map's pictures in its post: the preview (a map may have none) and
 * the minimap side by side, above the text.
 */
function pictures(p) {
    // A model's (the store's by its elements, src/elements.rs): its card.
    if (p.elements?.some(b => b.model) || p.others?.length || p.tags.some(t => t.id === 'model')) {
        const card = modelCard(p)
        if (card) return card
    }
    // Else its preview going round (previews.rs), else its still.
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
 *  (a map's preview, else its minimap, beside them). `kind`: the list is
 *  that kind's page, its tags stay on it. */
export function card(p, kind) {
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
        tagsRow(p.tags, kind))
}

/**
 * A model or a texture in a list: a square tile, its picture (a model's
 * preview, going round while hovered; a texture's own) over its title;
 * `note` over the picture's corner.
 */
export function tile(p, note = null) {
    const pic = p.preview ?? p.minimap
    const img = pic ? h('img', {src: pic.url, alt: '', loading: 'lazy'}) : null
    const moving = p.animation && img ? {
        onpointerenter: () => { img.src = p.animation.url },
        onpointerleave: () => { img.src = pic.url },
    } : {}
    return h('a.tile', {href: `/post/${p.id}`, ...moving},
        h('span.tile-pic', {}, img ?? icon(p.tags.some(t => t.id === 'texture') ? 'image' : 'model'), note),
        h('span.tile-title', {}, p.title ?? '…'))
}

/** Posts with all `tags` (none: all; by `author` if given), newest first, more on asking. */
/**
 * Posts as cards, 50 at a time: `tags` all of them, `author` posted by
 * that user, `credit` made by that author (`<author>`: any of their names),
 * `q` words (the best first), `not` tags left out, `kind` a kind's.
 * @param {{q?: string, tags?: string[], not?: string[], author?: string, credit?: string, kind?: string, tiles?: boolean}} o
 */
export async function postList(box, {q, tags = [], not = [], author, credit, kind, tiles} = {}) {
    const list = h(tiles ? 'div.tiles' : 'div.cards')
    box.append(list)
    let last = null
    let seen = 0
    /** The next page; whether there may be more. */
    const load = async () => {
        const a = new URLSearchParams()
        // Words: the best first, paged by how many are seen.
        if (q?.trim()) a.set('q', q.trim())
        if (tags.length) a.set('tags', tags.join(','))
        if (not.length) a.set('not', not.join(','))
        if (kind) a.set('kind', kind)
        if (author) a.set('author', author)
        if (credit) a.set('credit', credit)
        if (q?.trim() && seen) a.set('skip', String(seen))
        else if (last) a.set('before', last)
        let items
        try {
            items = await api(`posts?${a}`)
        } catch (e) {
            list.append(h('p.text-muted', {}, tr('Не удалось загрузить: {e}', {e: e.message})))
            return false
        }
        if (!items.length && !last) list.append(h('p.text-muted', {}, q?.trim() ? tr('Ничего не нашлось.') : tr('Постов пока нет.')))
        list.append(...items.map(p => tiles ? tile(p) : card(p, kind)))
        last = items.at(-1)?.id
        seen += items.length
        return items.length === 50
    }
    // (A list drawn over it meanwhile, the words changed: not its button.)
    if (await load() && list.parentNode === box) box.append(moreButton([icon('more'), h('span.label', {}, tr('Ещё'))], load))
}

/** The tags the posts of `scope` have (`{kind, author, credit}`) beside `on`, without `off`'s, of those `q` finds: each with how many. */
export const tagsBeside = ({q, on, off}, scope = {}) => {
    const ask = new URLSearchParams(Object.entries(scope).filter(([, v]) => v))
    if (q?.trim()) ask.set('q', q.trim())
    if (on.length) ask.set('with', on.map(t => t.id).join(','))
    if (off.length) ask.set('not', off.map(t => t.id).join(','))
    return api(`tags?${ask}`).then(l => l.filter(t => t.count)).catch(() => [])
}

/**
 * Posts narrowed by tags inside a page (a user's posts, an author's
 * works): the chips alone (list-head.mjs `chips`), kept in the address.
 */
export async function tagFilter(box, {scope = {}, show}) {
    const a = new URLSearchParams(location.search)
    const ids = k => (a.get(k) ?? '').split(',').filter(Boolean)
    let state = {on: await tagsOf(ids('tags')), off: await tagsOf(ids('not'))}
    const place = h('div')
    box.append(place)
    let asked = 0
    const draw = async () => {
        const n = ++asked
        const s = new URLSearchParams(location.search)
        const set = (k, l) => l.length ? s.set(k, l.map(t => t.id).join(',')) : s.delete(k)
        set('tags', state.on)
        set('not', state.off)
        history.replaceState(history.state, '', s.size ? `${location.pathname}?${s}` : location.pathname)
        const shown = show(state)
        const offered = await tagsBeside(state, scope)
        if (n !== asked) return
        place.replaceChildren(chips({...state, offered}, next => {
            state = next
            draw()
        }))
        await shown
    }
    await draw()
}

/**
 * A list of posts with the menu's head (list-head.mjs): words, tags in
 * and out. `kind` a kind's page (Models, Textures: tiles; Maps: cards):
 * its posts only (an article about models isn't a model).
 */
export async function postsPage(main, {title, kind, tiles = false, placeholder}) {
    document.title = `${title} · WarRaft`
    if (kind) document.querySelector('.new-post').href = `/new?kind=${kind}`
    const list = h('div')
    await listHead(main, {
        title, placeholder: placeholder ?? tr('Поиск…'), names: tagsOf,
        offer: s => tagsBeside(s, {kind}),
        show: async s => {
            list.replaceChildren()
            await postList(list, {q: s.q, kind, tiles, tags: s.on.map(t => t.id), not: s.off.map(t => t.id)})
        },
    })
    main.append(list)
}

export const kindTiles = (main, title, kind, {tiles = true} = {}) => postsPage(main, {title, kind, tiles})

/** The New list: every post, the newest first (the menu's head narrows it). */
export const newList = main => postsPage(main, {title: tr('Новое')})

/** /t/a+b: the posts with all those tags (its path the tags). */
export async function tagged(main, ids) {
    const list = h('div')
    await listHead(main, {
        title: '', placeholder: tr('Поиск…'), names: tagsOf, start: ids,
        path: on => `/t/${on.map(t => encodeURIComponent(t.id)).join('+')}`,
        offer: s => tagsBeside(s),
        show: async (s, head) => {
            const title = s.on.length ? '#' + s.on.map(t => t.name).join(' #') : tr('Посты')
            head.textContent = title
            document.title = `${title} · WarRaft`
            // The top's "new post" starts one with these tags.
            document.querySelector('.new-post').href = `/new?tags=${s.on.map(t => encodeURIComponent(t.name)).join(',')}`
            list.replaceChildren()
            await postList(list, {q: s.q, tags: s.on.map(t => t.id), not: s.off.map(t => t.id)})
        },
    })
    main.append(list)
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
const draftKey = o => `draft:${o.edit ? `edit:${o.edit.id}` : o.propose ? `propose:${o.propose}` : o.translate ? `translate:${o.reply}:${o.translate}` : o.reply ? `reply:${o.reply}` : `new:${(o.answers ?? []).join(',')}|${(o.tags ?? []).join(',')}${o.look ? `|${o.look}` : ''}`}`
const hasDraft = reply => sessionStorage.getItem(draftKey({reply})) !== null

/** How deep a thread nests on its page; deeper: "continue" to its own. */
const NEST = 8

/** A post's actions: reply (a form under it), edit (its author's; others see its markup, an edit proposed from there), delete (its author's, or by the right). */
function actions(p, user, {onReply, onEdit, onPropose, onDeleted, onAccess}) {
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
    // Its files closed (a complaint) or opened again (its author allowed
    // it), by the right `reports` (src/closed.rs).
    const shut = p.access?.closed === true
    const access = button('key', shut ? tr('Открыть доступ к файлам') : tr('Закрыть доступ к файлам'), () => confirmUnder(access.closest('.reply-body, article.post'), {
        question: shut ? tr('Открыть доступ к файлам?') : tr('Закрыть доступ к файлам?'),
        details: [shut
            ? tr('Файлы снова можно скачать и смотреть. Напишите, кто разрешил.')
            : tr('Пост и названия файлов останутся на виду, файлы — на сайте, но скачать и смотреть их нельзя никому. Те же файлы в других постах тоже закроются.')],
        text: shut ? tr('Кто разрешил') : tr('Почему'),
        button: {icon: 'key', label: shut ? tr('Открыть') : tr('Закрыть')},
        action: async why => {
            await api(`posts/${p.id}/${shut ? 'open' : 'close'}`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({why})})
            onAccess?.()
        },
    }))
    const files = (p.files ?? []).some(f => !f.game)
    return h('div.actions', {},
        user ? button('reply', tr('Ответить'), onReply) : null,
        p.writers?.includes(user?.id) ? button('edit', tr('Изменить'), onEdit) : button('markup', tr('Показать разметку'), () => source(p.text, tr('Разметка поста'), ...user ? [{icon: 'edit', tip: tr('Предложить правку'), act: onPropose}] : [])),
        user?.id === p.author.id || user?.rights?.includes('delete_posts') ? del : null,
        user?.rights?.includes('reports') && files ? access : null,
        user ? report : h('a.icon-button', {href: `/contact?post=${p.id}`, 'data-tip': tr('Пожаловаться'), 'aria-label': tr('Пожаловаться')}, icon('flag')))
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
    // A model the viewer draws: its textures are its (with their variants).
    if (!p.textures?.length || p.elements?.some(b => b.model) || p.files?.some(f => f.asset && /\.(mdx|mdl)$/i.test(f.name))) return null
    return h('section.asset-links', {}, h('h3.text-muted', {}, tr('Текстуры')),
        h('div.tiles.small', {}, ...p.textures.map(x => {
            const body = [h('span.tile-pic', {}, x.picture ? h('img', {src: x.picture, alt: '', loading: 'lazy'}) : icon('image')), h('span.tile-title', {}, x.post?.title ?? x.path ?? '…')]
            return x.post ? h('a.tile', {href: `/post/${x.post.id}`, 'data-tip': x.path ?? ''}, ...body) : h('span.tile.missing', {'data-tip': tr('Этой текстуры на сайте нет')}, ...body)
        })))
}

/** A texture's models (assets.rs): where it's used, each a small tile. */
export function usedBy(p) {
    if (!p.used_by) return null
    return h('section.asset-links', {}, h('h3.text-muted', {}, tr('Где используется')),
        p.used_by.length
            ? h('div.tiles.small', {}, ...p.used_by.map(m => h('a.tile', {href: `/post/${m.id}${m.skin ? `?skin=${m.skin}` : ''}`},
                h('span.tile-pic', {}, m.preview ? h('img', {src: m.preview, alt: '', loading: 'lazy'}) : icon('model')),
                h('span.tile-title', {}, m.title ?? '…'),
                // One it's used in by `<replaces>`: in whose place.
                m.instead ? h('span.tile-title.text-muted', {}, tr('вместо {t}', {t: m.instead.title})) : null)))
            : h('p.text-muted', {}, tr('Ни одна модель на сайте её не использует.')))
}

/** Textures' posts as small tiles (`{id, title, picture}`). */
const textureTiles = list => h('div.tiles.small', {}, ...list.map(x => h('a.tile', {href: `/post/${x.id}`},
    h('span.tile-pic', {}, x.picture ? h('img', {src: x.picture, alt: '', loading: 'lazy'}) : icon('image')),
    h('span.tile-title', {}, x.title || '…'))))

/**
 * A texture's `<replaces>` both ways: the textures it can stand for, and
 * those that can stand for it (wherever a model uses it).
 */
export function replacing(p) {
    return [
        p.replaces?.length ? h('section.asset-links', {}, h('h3.text-muted', {}, tr('Может заменить')), textureTiles(p.replaces)) : null,
        p.replaced_by?.length ? h('section.asset-links', {}, h('h3.text-muted', {}, tr('Чем можно заменить')), textureTiles(p.replaced_by)) : null,
    ]
}

/**
 * Opened in VS Code (the WarRaft extension's `vscode://` link): a model
 * or a texture in its viewer, the game's from the user's own game; or
 * put in a project's map as it's shown here (its look in the address:
 * src/for_map.rs).
 */
function openInCode(p) {
    if (!p.others?.length && !p.tags.some(t => t.id === 'model' || t.id === 'texture')) return null
    // Things worn together: one of them is taken, by its row's buttons (model-card.mjs).
    if (isWardrobe(p)) return null
    // Its assets closed (src/closed.rs): nothing to open or put in a map.
    if ((p.files ?? []).some(f => f.asset && f.closed)) return null
    const q = new URLSearchParams({site: location.origin, post: p.id})
    // Another post's model shown here (`<elements>`): that post is opened;
    // in the look and the textures picked.
    const open = e => {
        const at = new URLSearchParams(location.search)
        const post = at.get('look')?.split('.')[0]
        const its = p.others?.some(o => o.post === post) ? post : p.elements?.some(b => b.model) || !p.others?.length ? p.id : p.others[0].post
        const look = new URLSearchParams({site: location.origin, post: its})
        for (const k of ['look', 'skin']) if (at.get(k)) look.set(k, at.get(k))
        e.currentTarget.href = `vscode://WarRaft.wc3/open?${look}`
    }
    return h('div.open-code', {}, h('a.button', {href: `vscode://WarRaft.wc3/open?${q}`, onclick: open}, icon('code'), h('span.label', {}, tr('Открыть в VS Code'))),
        h('a.button', {href: `vscode://WarRaft.wc3/add?${q}`, 'data-tip': tr('Выбранный здесь образ: в assets.bni проекта'), onclick: e => {
            const look = new URLSearchParams(q)
            for (const k of ['look', 'skin']) {
                const v = new URLSearchParams(location.search).get(k)
                if (v) look.set(k, v)
            }
            // Nothing of its own: the first of the others', as it's shown.
            if (!look.has('look') && p.others?.length && !p.files?.some(f => f.asset)) look.set('look', `${p.others[0].post}.${p.others[0].n}`)
            e.currentTarget.href = `vscode://WarRaft.wc3/add?${look}`
        }}, icon('download'), h('span.label', {}, tr('В карту'))))
}

/** The posts that show its models with their own (`<elements>`). */
function shownIn(p) {
    if (!p.shown_in?.length) return null
    return h('section.used-in', {}, h('h3.text-muted', {}, tr('Показана и здесь')),
        h('ul', {}, ...p.shown_in.map(u => h('li', {}, h('a', {href: `/post/${u.id}`}, u.title ?? u.id)))))
}

function usedIn(p) {
    if (!p.used_in?.length) return null
    return h('section.used-in', {}, h('h3.text-muted', {}, tr('Где используется')),
        h('ul', {}, ...p.used_in.map(u => h('li', {}, u.title
            ? h('a', {href: `/post/${u.id}`}, u.title)
            : [tr('ответ в '), h('a', {href: `/post/${u.of?.id ?? u.id}#p-${u.id}`}, u.of?.title ?? tr('обсуждении'))]))))
}

/** Who made it (`<author>`, as written): to the author's page. */
export const credits = p => [tr(p.credits.length > 1 ? 'Авторы: ' : 'Автор: '), ...p.credits.flatMap((c, i) => [i ? ', ' : '', h('a.credit', {href: `/authors/${encodeURIComponent(c)}`}, c)])]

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
    const may = user && target && openEdit && (target.writers?.includes(user.id) || user.rights?.includes('edits'))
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

/** What a proposal asks, said; `target`, `openEdit`: an edit's, to take its changes in pieces (a post's page). */
export const proposalSays = (pr, user, target = null, openEdit = null) => pr.what === 'tags'
    ? [pr.op === 'add' ? '+ ' : '− ', h('a.tag', {href: `/t/${encodeURIComponent(pr.value)}`}, `#${pr.name}`)]
    : pr.what === 'translation'
        ? [tr('перевод {from} → {into}, блоков: {n}', {from: pr.source, into: pr.value, n: pr.units})]
        : pr.what === 'edit'
            ? [editProposed(pr, target, user, openEdit)]
            : [pr.op === 'add' ? tr('автор: ') : tr('убрать автора: '), h('b', {}, pr.name)]

/** The right that decides each kind (roles.rs). */
const DECIDES = {tags: 'post_tags', author: 'authors', translation: 'translations', edit: 'edits'}

/**
 * A proposal and its votes; anyone signed in votes, the vote of who
 * decides it (the post's writers, its poster alone its authors, the
 * right to) applies or rejects it; a decided one says who decided it.
 */
export function proposalRow(pr, user, onDecided, target = null, openEdit = null) {
    const decides = pr.decides ?? (user && ((pr.what === 'author' ? pr.post_writers?.[0] === user.id : pr.post_writers?.includes(user.id)) || user.rights?.includes(DECIDES[pr.what])))
    const mine = user && (pr.for.includes(user.id) ? true : pr.against.includes(user.id) ? false : null)
    const failed = h('span.failed.text-muted')
    const vote = accept => async () => {
        try {
            await api(`proposals/${pr.id}`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({accept})})
            onDecided()
        } catch (e) {
            failed.textContent = e.status === 409 && pr.what === 'edit' && e.message !== 'decided already' ? tr('Пост с тех пор изменился там же: возьмите остальное по частям на странице поста.') : e.message
        }
    }
    const button = (name, n, accept) => {
        const tip = decides ? (accept ? tr('Применить') : tr('Отвергнуть')) : (accept ? tr('Голос за') : tr('Голос против'))
        return h(`button.vote${mine === accept ? '.mine' : ''}`, {type: 'button', 'aria-label': tip, 'data-tip': tip, disabled: !user, onclick: vote(accept)}, icon(name), h('span', {}, String(n)))
    }
    const when = pr.decided ? new Date(pr.decided).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'}) : ''
    return h(`div.proposal.${pr.state}`, {},
        h('span.what', {}, ...proposalSays(pr, user, target, openEdit)), failed,
        pr.state === 'open'
            ? h('span.votes', {}, button('check', pr.for.length, true), button('close', pr.against.length, false))
            : h('span.text-muted', {'data-tip': when}, tr(pr.state === 'accepted' ? 'применил {name}' : 'отверг {name}', {name: pr.decided_by?.name ?? '?'})))
}

/** What an answer proposes to the post it answers (`<tags add>` …, kept apart from its text), above it. */
function proposalsOf(p, user, onDecided, posts = {}, openEdit = null) {
    if (!p.proposals?.length) return null
    return h('div.proposals', {}, h('div.text-muted', {}, tr('Предлагает изменить пост:')), ...p.proposals.map(pr => proposalRow(pr, user, onDecided, posts[pr.post], openEdit)))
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
    // Put into another since (src/moved.rs): that one's address.
    if (p.id !== id) {
        history.replaceState(history.state, '', `/post/${p.id}${location.search}${location.hash}`)
        id = p.id
    }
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
     * One form under a post at a time (a reply, an edit proposed, its
     * edit), each in a block of its own with its heading. Its button
     * again: closed, its draft dropped; another's: that one closed (its
     * draft kept: opened again, it's there) and this one opened.
     * Returns whether to open it.
     */
    const swap = (box, kind, key) => {
        const open = box.querySelector(':scope > .post-form')
        if (open?.dataset.kind === kind) {
            sessionStorage.removeItem(draftKey(key))
            sessionStorage.removeItem(`${draftKey(key)}:files`)
            open.remove()
            return false
        }
        open?.remove()
        return true
    }
    /**
     * A reply's form put under `box` (a second click takes it away); the
     * reply shown where it is: here, or deeper than this page nests, on
     * its branch's page.
     */
    const replyUnder = (box, to, depth, focus = true) => {
        if (!swap(box, 'reply', {reply: to})) return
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
        if (!swap(box, 'propose', {propose: t.id})) return
        box.append(composer({propose: t.id, start: `<edit>${t.id} ${t.rev}</edit>\n${t.text}`, compact: t.id !== p.id, onDone: () => {}}))
    }
    /** The post's text in a form under it (a second click takes it away); saved: shown again. */
    const editIn = (box, t) => {
        if (!swap(box, 'edit', {edit: t})) return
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
    if (answered.length) main.append(h('section.answers-to', {}, h('h3.text-muted', {}, tr('Ответ на')), h('div.cards', {}, ...answered.map(a => card(a)))))
    const note = sessionStorage.getItem('note')
    sessionStorage.removeItem('note')
    if (note) main.append(h('div.callout.block', {}, note))
    openers.set(p.id, () => editIn(head, p))
    const body = p.text ? render(p.shown?.text ?? p.text, {post: p.id, by: p.author?.id}) : null
    const head = h('article.post.block', {},
        title ? h('div.post-head', {}, h('h1', {}, title), versionBadge(p)) : null,
        p.declaration ? render(`\`\`\`jass\n${p.declaration}\n\`\`\``, {post: p.id}) : null,
        metaRow(h('div.meta.text-muted', {}, byline(p.author), ' · ', when(p.created), edited(p), p.credits?.length ? h('span', {}, ' · ', ...credits(p)) : ''),
            actions(p, user, {onReply: () => replyUnder(head, p.id, 0), onEdit: () => editIn(head, p), onPropose: () => proposeIn(head, p), onDeleted: () => history.back(), onAccess: () => again()})),
        proposalsOf(p, user, () => again(), byId, openEdit),
        languagesOf(p, user, () => head),
        accessOf(p),
        pictures(p),
        body && platformBar(body),
        body,
        filesOf(p),
        openInCode(p),
        texturesOf(p),
        usedBy(p),
        ...replacing(p),
        alikeOf(p),
        tagsRow(p.tags, p.kind),
        inMaps(p.in_maps),
        insideOf(p),
        shownIn(p),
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
            tagsRow(t.tags, t.kind),
            (t.text?.length ?? 0) > LONG ? replyFoot(user, () => replyUnder(body, t.id, depth)) : null)
        openers.set(t.id, () => editIn(body, t))
        const body = h('div.reply-body', {},
            metaRow(h('div.meta.text-muted', {},
                byline(t.author), ' · ',
                h('a.text-muted', {href: `/post/${t.id}`, 'data-tip': tr('Ссылка на этот ответ')}, when(t.created)), edited(t)),
                actions(t, user, {onReply: () => replyUnder(body, t.id, depth), onEdit: () => editIn(body, t), onPropose: () => proposeIn(body, t), onDeleted: () => again(), onAccess: () => again()})),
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
    main.classList.add('writing')
    main.append(h('h1', {}, tr('Новый пост')))
    if (!await me()) {
        main.append(h('p', {}, ...tr('Чтобы писать, {link}.').split(/(\{link\})/).map(s => s === '{link}' ? h('a', {href: '/api/auth/login'}, tr('войдите через Discord')) : s)))
        return
    }
    const q = new URLSearchParams(location.search)
    // A look of a model put together on its page (model-card.mjs): a post with no files but what says it.
    let start = null
    if (q.get('look')) {
        const ask = new URLSearchParams([...q].filter(([k]) => ['post', 'n', 'file', 'skin'].includes(k)))
        try {
            const settings = (await api(`assets/${q.get('look')}/look?${ask}`)).settings
            start = `<title></title>\n<model>\n${settings.trim()}\n</model>\n<tags></tags>\n\n`
        } catch (e) {
            main.append(h('p.text-muted', {}, tr('Не загрузилось: {e}', {e: e.message})))
        }
    }
    // Files taken out of a map (found.mjs): a post of them begun.
    const taken = q.get('files')?.split(',').filter(f => /^[A-Za-z0-9]{11}$/.test(f))
    if (taken?.length) {
        const kind = q.get('kind') === 'texture' ? 'texture' : 'model'
        start = `<title>${(q.get('title') ?? '').replace(/[<>]/g, '')}</title>\n<${kind}></${kind}>\n<author></author>\n<tags></tags>\n\n`
    }
    main.append(composer({
        start,
        look: start && location.search,
        files: taken,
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
    // Its files' ids, in order (the first the post's picture's): beside the
    // text, kept with its draft.
    const filesKey = `${key}:files`
    const had = (o.edit?.files ?? []).map(f => f.id)
    let files = JSON.parse(sessionStorage.getItem(filesKey) ?? 'null') ?? (o.edit ? had : o.files ?? [])
    const keepFiles = () => {
        if (files.join() === (o.edit ? had : o.files ?? []).join()) return sessionStorage.removeItem(filesKey)
        sessionStorage.setItem(filesKey, JSON.stringify(files))
        if (o.edit) sessionStorage.setItem(baseKey, String(base)) // (what it was made from)
    }
    let base = o.edit ? Number(sessionStorage.getItem(baseKey) ?? o.edit.rev ?? 0) : null
    const start = o.start ?? (o.edit ? o.edit.text
        : o.reply ? ''
        : o.answers?.length ? `<reply>${o.answers.join(' ')}</reply>\n\n`
        : o.kind ? `<title></title>\n<${o.kind}></${o.kind}>\n<tags></tags>\n\n`
        : `<title></title>\n<tags>${(o.tags ?? []).join(' ')}</tags>\n\n`)
    /** `words` (one or several) added to the element `name` (made after the others if there's none). */
    const addTo = (name, words) => {
        const v = text.value
        const el = parse(v).parts.find(p => p.type === 'meta' && p.name === name)
        if (!el) {
            text.value = withElement(v, name, [words].flat().join(' '))[0]
            return
        }
        const close = el.parts.at(-1).mark[0]
        const inner = v.slice(el.parts[0].mark[1], close)
        const word = [words].flat().filter(w => !inner.split(/\s+/).includes(w)).join(' ')
        if (!word) return
        // A space before it unless it's the first or one is there.
        text.value = v.slice(0, close) + (inner.trim() && !/\s$/.test(inner) ? ' ' : '') + word + v.slice(close)
    }
    // Its files (uploader.mjs): come, the models and
    // textures of them taken apart (pack.mjs).
    const uploads = uploader({
        small: !!o.compact,
        onChange: ({added, removed}) => {
            if (added?.length) files = [...new Set([...files, ...added])]
            if (removed) files = files.filter(f => f !== removed)
            keepFiles()
            const all = uploads.files()
            if (removed || all.some(f => isPacked(f.path))) pack.refresh(all)
        },
        onBusy: busy => { submit.disabled = busy },
    })
    const tagItems = async q => (await api(`tags/search?q=${encodeURIComponent(q)}`)).map(t => ({
        label: `#${t.name}`,
        // Its name if it's one word, else its id.
        insert: /^[\p{L}\p{N}_-]+$/u.test(t.name) ? t.name : t.id,
        hint: t.count ? `${t.count}` : '',
    }))
    // Known authors (any of their names): the name written in.
    const authorItems = async q => (await api(`authors?${new URLSearchParams(q.trim() ? {q: q.trim()} : {})}`)).slice(0, 10).map(a => ({
        label: a.name,
        hint: [a.linked && [a.user && tr('этот сайт'), a.hive && 'Hive', a.xgm && 'XGM', a.site && tr('свой сайт'), a.email && 'e-mail'].filter(Boolean).join(', '), tr('постов: {n}', {n: a.posts})].filter(Boolean).join(' · '),
        insert: a.name,
        after: '',
    }))
    // What's typed shown as it will be; images pasted or dropped uploaded.
    const text = editor({
        value: draft ?? start,
        // Kept as it's typed; nothing new in it: none.
        onInput: v => {
            elements.marked()
            repack()
            if (v === start || !v.trim()) {
                sessionStorage.removeItem(key)
                sessionStorage.removeItem(baseKey)
            } else {
                sessionStorage.setItem(key, v)
                if (o.edit) sessionStorage.setItem(baseKey, String(base))
            }
        },
        placeholder: o.reply ? tr('Ваш ответ') : tr('Текст поста'),
        // (A picture pasted has no name of its own.)
        onPasteFiles: files => uploads.add(files.map(file => ({file, path: file.name || `image.${(file.type.split('/')[1] || 'png').replace('jpeg', 'jpg')}`}))),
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
    // Its models and textures taken apart: what's in them.
    const pack = packPanel(text, () => files)
    // What's said of them in the text, written by hand: they're shown so.
    let saidLast = saidIn(text.value), later = 0
    const repack = () => {
        const now = saidIn(text.value)
        if (now === saidLast) return
        saidLast = now
        clearTimeout(later)
        later = setTimeout(() => pack.refresh(uploads.files()), 600)
    }
    const elements = elementsPanel(text)
    // The files it has already: an edit's, else a draft's (the user's own).
    const kept = async () => {
        const given = new Map((o.edit?.files ?? []).map(f => [f.id, f]))
        if (!files.every(id => given.has(id))) for (const f of (await api('files').catch(() => ({files: []}))).files) given.set(f.id, f)
        const list = files.map(id => given.get(id)).filter(Boolean)
        uploads.kept(list)
        pack.refresh(list.some(f => f.asset || isPacked(f.name)) ? uploads.files() : [])
    }
    if (files.length) kept()
    else if (saidLast) queueMicrotask(() => pack.refresh([])) // (a look of a model that's elsewhere)
    // Known tags: a click adds one to <tags>.
    const suggest = o.compact ? null : h('div.tags.suggest')
    if (suggest) api('tags').then(list => suggest.append(...list.slice(0, 30).map(t => h('button.tag', {type: 'button', onclick: () => addTo('tags', /^[\p{L}\p{N}_-]+$/u.test(t.name) ? t.name : t.id)}, '#' + t.name)))).catch(() => {})
    // Under a post: what it is, its heading saying so (a reply, an edit
    // proposed, the post's edit); a new post's page has its own.
    const kind = o.edit ? 'edit' : o.propose ? 'propose' : o.translate ? 'translate' : o.reply ? 'reply' : 'new'
    const heading = {edit: [tr('Изменить'), 'edit'], propose: [tr('Предложить правку'), 'edit'], reply: [tr('Ответить'), 'reply']}[kind]
    const under = o.edit || o.propose || o.reply
    const submit = h('button', {type: 'submit'}, icon(o.edit ? 'save' : 'send'), h('span.label', {}, o.edit ? tr('Сохранить') : o.reply ? tr('Ответить') : tr('Опубликовать')))
    const body = [
        under && heading ? h('div.form-head', {}, icon(heading[1]), heading[0]) : null,
        text.element,
        suggest,
        // Beside the text where there's room for it, else folded under it.
        o.compact ? h('details.post-elements-fold', {}, h('summary.text-muted', {}, tr('Элементы поста')), elements.element) : null,
        uploads.element,
        pack.element,
        conflict,
        problemsBox,
        submit,
        status]
    const form = h(`form.post-form.block${o.compact ? '.compact' : '.with-side'}${under ? '.under' : ''}${o.edit ? '.editing' : ''}`, {'data-kind': kind, ...(o.edit ? {'data-post': o.edit.id} : {})},
        ...(o.compact ? body : [h('div.form-main', {}, ...body), h('aside.form-side', {}, elements.element)]))
    // Files and folders dropped on it: anywhere on the page for a form
    // that's the page's own (one that missed would open in the browser).
    const on = o.compact ? form : window
    // (One another form on the page took isn't this one's.)
    const carries = e => form.isConnected && !e.defaultPrevented && [...(e.dataTransfer?.types ?? [])].includes('Files')
    const heard = {signal: pageSignal()}
    on.addEventListener('dragover', e => {
        if (!carries(e)) return
        e.preventDefault()
        e.dataTransfer.dropEffect = 'copy'
        form.classList.add('dropping')
    }, heard)
    on.addEventListener('dragleave', e => {
        if (!e.relatedTarget || !(o.compact ? form : document.documentElement).contains(e.relatedTarget)) form.classList.remove('dropping')
    }, heard)
    on.addEventListener('drop', async e => {
        form.classList.remove('dropping')
        if (!carries(e)) return
        e.preventDefault()
        try {
            uploads.add(await dropped(e.dataTransfer))
        } catch (err) {
            status.textContent = tr('Не загружено: {e}', {e: err.message})
        }
    }, heard)
    // An edit whose post changed meanwhile: the post as it is now, and
    // the choice (take it, or put this text over it).
    const changed = now => {
        const take = h('button', {type: 'button'}, tr('Взять текущую'))
        const over = h('button', {type: 'button'}, tr('Сохранить мою поверх'))
        take.addEventListener('click', () => {
            text.value = now.text
            base = now.rev
            files = now.files ?? files
            sessionStorage.removeItem(key)
            sessionStorage.removeItem(baseKey)
            sessionStorage.removeItem(filesKey)
            kept()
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
            const r = await api(o.edit ? `posts/${o.edit.id}` : 'posts', {method: o.edit ? 'PUT' : 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(o.edit ? {text: value, files, rev: base, took: form.took} : {text: value, files})})
            sessionStorage.removeItem(key)
            sessionStorage.removeItem(baseKey)
            sessionStorage.removeItem(filesKey)
            // Sent; its page left meanwhile: the one shown stays.
            if (!form.isConnected) return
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
    let tags = []
    try {
        tags = await api('tags')
    } catch (_) {
        // Shown as none.
    }
    const list = h('div')
    await listHead(main, {
        title: tr('Теги'), placeholder: tr('Название тега'),
        about: tr('Всё на сайте находится по тегам. У тега есть названия на разных языках и другие написания, все они ведут к нему. Несколько тегов сразу: /t/model+asset.'),
        show: ({q}) => {
            const words = q.trim().toLowerCase()
            const found = tags.filter(t => !words || t.name.toLowerCase().includes(words) || t.id.includes(words))
            list.replaceChildren(found.length
                ? h('div.chips', {}, ...found.map(t => h('a.chip', {href: `/t/${encodeURIComponent(t.id)}`}, t.name, h('span.chip-count', {}, String(t.count)))))
                : h('p.text-muted', {}, tags.length ? tr('Ничего не нашлось.') : tr('Тегов пока нет.')))
        },
    })
    main.append(list)
}
