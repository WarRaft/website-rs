// The site's pages in the browser (an SPA): a path a page, links followed
// without reloading, the back button as usual. The server gives this
// same index.html for every path that isn't a file or /api/.
import {t, onLang, translateStatic} from './i18n.mjs'
import './theme-switch.mjs'
import './theme-sync.mjs'
import './lang-switch.mjs'
import {icon} from './icons.mjs'
import {account} from './account.mjs'
import './avatars.mjs'
import {games, gamesLeft} from './pages/games.mjs'
import {settings} from './pages/settings.mjs'
import {contact} from './pages/contact.mjs'
import {complaintsPage} from './pages/complaints.mjs'
import {notFound} from './pages/stub.mjs'
import {kindTiles, byTags, post, newPost, allTags, newList} from './pages/posts.mjs'
import {h, pageLeft} from './dom.mjs'
import {recall} from './list-head.mjs'
import {bookHidden} from './book.mjs'
import {admin} from './pages/admin.mjs'
import {files, link, authorize} from './pages/files.mjs'
import {postHistory} from './pages/history.mjs'
import {user} from './pages/user.mjs'
import {authorsPage, author} from './pages/authors.mjs'
import {texture} from './pages/texture.mjs'
import {found, model} from './pages/found.mjs'
import {previewsPage} from './pages/previews.mjs'
import {usersPage} from './pages/users.mjs'
import {notificationsPage} from './pages/notifications.mjs'
import {proposalsPage} from './pages/proposals.mjs'
import {declarationsPage} from './pages/declarations.mjs'
import {chat, chatMap, chatSeen, chatStart} from './chat.mjs'

/** @type {Record<string, (main: HTMLElement) => void>} */
const routes = {
    '/': async main => {
        await newList(main)
        document.title = 'WarRaft'
    },
    '/games': games,
    '/maps': main => kindTiles(main, t('Карты'), 'map', {tiles: false}),
    '/models': main => kindTiles(main, t('Модели'), 'model'),
    '/textures': main => kindTiles(main, t('Текстуры'), 'texture'),
    '/tags': allTags,
    '/authors': authorsPage,
    '/users': usersPage,
    '/declarations': declarationsPage,
    '/new': newPost,
    '/settings': settings,
    '/contact': contact,
    '/complaints': complaintsPage,
    '/admin': admin,
    '/files': files,
    '/notifications': notificationsPage,
    '/proposals': proposalsPage,
    '/found': found,
    '/previews': previewsPage,
    '/link': link,
    '/oauth/authorize': authorize,
}

/** Paths with a part: /t/<tags>, /post/<id>, /u/<user>, /texture/<key>, /model/<key>. */
const prefixed = {
    '/t/': byTags,
    '/post/': (main, rest) => rest.endsWith('/history') ? postHistory(main, rest.slice(0, -'/history'.length)) : post(main, rest),
    '/u/': user,
    '/authors/': author,
    '/texture/': texture,
    '/model/': model,
}

/** The page shown: its element its own (`show`). */
let main = document.getElementById('page')

function show() {
    // A page of the menu opened bare: as it was left (list-head.mjs).
    recall()
    const path = location.pathname.replace(/\/+$/, '') || '/'
    for (const a of document.querySelectorAll('.nav a')) {
        a.toggleAttribute('aria-current', a.getAttribute('href') === path)
    }
    // What the last page was asking dropped, and its element with it:
    // whatever of it still comes is drawn nowhere.
    pageLeft()
    const next = main.cloneNode(false)
    main.replaceWith(next)
    main = next
    // The games' page's: its watching stopped, its width given back.
    gamesLeft()
    main.className = ''
    // A page followed: the drawers closed; a map's room only on its post.
    drawer(null)
    chatMap(null)
    // A book's tree: a post's page says (posts.mjs), kept till then (from
    // a post to the next, the page doesn't move).
    if (!path.startsWith('/post/') || path.endsWith('/history')) bookHidden()
    // A list's page gives it its tags (posts.mjs tagged).
    document.querySelector('.new-post').href = '/new'
    // Kept long by folding (posts.mjs keepInPlace): a new page its own length.
    main.style.minHeight = ''
    const prefix = Object.keys(prefixed).find(p => path.startsWith(p))
    if (prefix) prefixed[prefix](main, path.slice(prefix.length))
    else (routes[path] ?? notFound)(main)
}

// Links within the site followed here (not a new load); others as usual.
addEventListener('click', e => {
    const a = e.target.closest('a')
    if (!a || a.target || a.origin !== location.origin || e.button !== 0) return
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
    // The server's (the sign-in, a file's download): a real visit.
    if (a.pathname.startsWith('/api/') || a.pathname.startsWith('/files/') || a.hasAttribute('download')) return
    e.preventDefault()
    const same = a.pathname + a.search === location.pathname + location.search
    if (!same || a.hash !== location.hash) history.pushState(null, '', a.pathname + a.search + a.hash)
    // A heading of the page shown: scrolled to, not drawn again.
    if (!(same && a.hash)) show()
    toHash()
})
addEventListener('popstate', () => {
    show()
    toHash()
})

/** The page scrolled to the `#…` of its address (a heading), once it's drawn (its posts come later). */
function toHash() {
    const id = decodeURIComponent(location.hash.slice(1))
    if (!id) return
    const go = () => {
        const el = document.getElementById(id)
        el?.scrollIntoView({block: 'start'})
        return el
    }
    if (go()) return
    const watch = new MutationObserver(() => go() && watch.disconnect())
    watch.observe(main, {childList: true, subtree: true})
    setTimeout(() => watch.disconnect(), 5000)
}
// A post's page: the heading read put in the address as it's scrolled
// (replaced, not a step back), so the address bar's is that place's link
// (to send, or for an <include>).
let reading = 0
addEventListener('scroll', () => {
    if (reading || !location.pathname.startsWith('/post/')) return
    reading = requestAnimationFrame(() => {
        reading = 0
        const body = main.querySelector('article.post .md')
        if (!body) return
        const line = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop) + 8
        let at = ''
        for (const h of body.querySelectorAll(':is(h3, h4, h5)[id]')) {
            if (h.getBoundingClientRect().top > line) break
            at = h.id
        }
        if (decodeURIComponent(location.hash.slice(1)) !== at) history.replaceState(history.state, '', location.pathname + location.search + (at ? `#${at}` : ''))
    })
}, {passive: true})
/**
 * The drawers (narrower windows): the menu's (`side`), the chat's
 * (`chat`), a book's tree (`book`), none; one at a time, the page
 * shaded under it.
 */
function drawer(which) {
    document.body.classList.toggle('side-open', which === 'side')
    document.body.classList.toggle('chat-open', which === 'chat')
    document.body.classList.toggle('book-open', which === 'book')
    for (const b of document.querySelectorAll('.open-book')) b.setAttribute('aria-expanded', String(which === 'book'))
    for (const b of document.querySelectorAll('.open-side')) b.setAttribute('aria-expanded', String(which === 'side'))
    for (const b of document.querySelectorAll('.open-chat')) b.setAttribute('aria-expanded', String(which === 'chat'))
    if (which === 'chat') chatSeen()
}
addEventListener('click', e => {
    if (e.target.closest('.open-side')) drawer(document.body.classList.contains('side-open') ? null : 'side')
    else if (e.target.closest('.open-chat')) drawer(document.body.classList.contains('chat-open') ? null : 'chat')
    else if (e.target.closest('.open-book')) drawer(document.body.classList.contains('book-open') ? null : 'book')
    else if (e.target.closest('.shade, .close-chat, .close-book')) drawer(null)
})
addEventListener('keydown', e => { if (e.key === 'Escape') drawer(null) })

// The page as wide as its room, between the menu and the chat: kept here
// (theme.js puts it on before the page is drawn).
const wide = document.querySelector('.page-wide')
const wideShown = () => wide.setAttribute('aria-pressed', String(document.documentElement.classList.contains('wide-page')))
wide.addEventListener('click', () => {
    if (document.documentElement.classList.toggle('wide-page')) localStorage.setItem('page-wide', '1')
    else localStorage.removeItem('page-wide')
    wideShown()
})
wideShown()

// The menu's icons (named in its HTML).
for (const el of document.querySelectorAll('[data-icon]')) el.prepend(icon(el.dataset.icon))
translateStatic()
chat(document.querySelector('.chat'))
chatStart()
show()
toHash()
account(document.querySelector('.account'))
// Another language: the top, the account and the page drawn in it.
onLang(() => {
    translateStatic()
    chat(document.querySelector('.chat'))
    show()
    account(document.querySelector('.account'))
})
