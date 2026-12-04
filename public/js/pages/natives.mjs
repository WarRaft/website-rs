// /natives: the game's natives (functions, types) a post describes
// (`<native>`: src/natives.rs), found by any part of the name as it's typed.
import {h, api, moreButton} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {t} from '../i18n.mjs'
import {render} from '../md-dom.mjs'

export async function nativesPage(main) {
    document.title = `${t('Нативы')} · WarRaft`
    const q = h('input', {type: 'search', placeholder: t('Имя: CreateUnit, Group…'), 'aria-label': t('Имя натива')})
    const list = h('div.natives-list')
    main.append(h('h1', {}, t('Нативы')),
        h('p.text-muted', {}, t('Функции, типы и нативки JASS: у каждой свой пост, который можно дополнить, перевести или обсудить. Имена в коде на сайте ведут сюда.')),
        q, list)
    const box = h('div')
    main.append(box)
    let asked = 0
    const find = async () => {
        const n = ++asked
        const query = q.value.trim()
        let from = 0
        list.replaceChildren()
        box.replaceChildren()
        /** The next 50; whether there may be more. */
        const page = async () => {
            let items
            try {
                items = await api(`natives?${new URLSearchParams({q: query, from})}`)
            } catch (e) {
                list.append(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
                return false
            }
            if (n !== asked) return false
            if (!items.length && !from) list.append(h('p.text-muted', {}, t('Ничего не нашлось.')))
            list.append(...items.map(f => h('a.native-row.block', {href: `/post/${f.post}`}, render(`\`\`\`jass\n${f.declaration}\n\`\`\``))))
            from += items.length
            return items.length === 50
        }
        if (await page() && n === asked) box.append(moreButton([icon('more'), h('span.label', {}, t('Ещё'))], page))
    }
    let timer
    q.addEventListener('input', () => {
        clearTimeout(timer)
        timer = setTimeout(find, 250)
    })
    q.focus()
    await find()
}
