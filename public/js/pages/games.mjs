import {t} from '../i18n.mjs'

/** The main page: the games hosted now (/api/games), for wc3-launcher's lobby. */
export async function games(main) {
    document.title = 'WarRaft'
    main.innerHTML = `<h1>${t('Игры')}</h1><div class="games text-muted">${t('Загрузка…')}</div>`
    const list = main.querySelector('.games')
    let items
    try {
        const r = await fetch('/api/games')
        if (!r.ok) throw new Error(r.statusText)
        items = await r.json()
    } catch (_) {
        list.textContent = t('Не удалось получить список игр.')
        return
    }
    if (!items.length) {
        list.textContent = t('Сейчас никто не играет. Игры появятся здесь, когда их создадут в wc3-launcher.')
        return
    }
    list.classList.remove('text-muted')
    list.replaceChildren(...items.map(g => {
        const row = document.createElement('div')
        row.className = 'game block'
        const name = document.createElement('b')
        name.textContent = g.name
        const map = document.createElement('span')
        map.className = 'text-muted'
        map.textContent = `${g.map} · ${g.players}/${g.slots}`
        row.append(name, ' ', map)
        return row
    }))
}
