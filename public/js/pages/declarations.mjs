// /declarations: the game's natives, functions, types and globals a post
// describes (`<declaration>`: src/declarations.rs), found by any part of the name as it's typed.
import {h, api, moreButton} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {t} from '../i18n.mjs'
import {render} from '../md-dom.mjs'

export async function declarationsPage(main) {
    document.title = `${t('Объявления')} · WarRaft`
    const q = h('input', {type: 'search', placeholder: t('Имя: CreateUnit, Group…'), 'aria-label': t('Имя объявления')})
    const list = h('div.declarations-list')
    main.append(h('h1', {}, t('Объявления')),
        h('p.text-muted', {}, t('Нативы, функции, типы и глобальные переменные JASS: у каждого свой пост, который можно дополнить, перевести или обсудить. Имена в коде на сайте ведут сюда.')),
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
                items = await api(`declarations?${new URLSearchParams({q: query, from})}`)
            } catch (e) {
                list.append(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
                return false
            }
            if (n !== asked) return false
            if (!items.length && !from) list.append(h('p.text-muted', {}, t('Ничего не нашлось.')))
            list.append(...items.map(f => h('a.declaration-row.block', {href: `/post/${f.post}`}, render(`\`\`\`jass\n${f.declaration}\n\`\`\``))))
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
