// The site's pages in the browser (an SPA): a path a page, links followed
// without reloading, the back button as usual. The server gives this
// same index.html for every path that isn't a file or /api/.
import './day-night.mjs'
import {account} from './account.mjs'
import {games} from './pages/games.mjs'
import {settings} from './pages/settings.mjs'
import {stub, notFound} from './pages/stub.mjs'

/** @type {Record<string, (main: HTMLElement) => void>} */
const routes = {
    '/': games,
    '/maps': main => stub(main, 'Карты', 'Карты для Warcraft III: скачать, обсудить, найти по тегам.'),
    '/models': main => stub(main, 'Модели', 'Модели (.mdx) с просмотром прямо на странице.'),
    '/textures': main => stub(main, 'Текстуры', 'Текстуры (.blp) и иконки.'),
    '/tags': main => stub(main, 'Теги', 'Всё на сайте находится по тегам: раса, автор, тип, карта...'),
    '/settings': settings,
}

const main = document.getElementById('page')

function show() {
    const path = location.pathname.replace(/\/+$/, '') || '/'
    for (const a of document.querySelectorAll('.nav a')) {
        a.toggleAttribute('aria-current', a.getAttribute('href') === path)
    }
    main.replaceChildren()
    ;(routes[path] ?? notFound)(main)
}

// Links within the site followed here (not a new load); others as usual.
addEventListener('click', e => {
    const a = e.target.closest('a')
    if (!a || a.target || a.origin !== location.origin || e.button !== 0) return
    // The server's (the sign-in): a real visit.
    if (a.pathname.startsWith('/api/')) return
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
    e.preventDefault()
    if (a.pathname !== location.pathname) history.pushState(null, '', a.pathname)
    show()
})
addEventListener('popstate', show)
show()
account(document.querySelector('.account'))
