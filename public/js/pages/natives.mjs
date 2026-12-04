// /natives: the game's natives (functions, types) a post describes
// (`<native>`: src/natives.rs), found by any part of the name as it's typed.
import {h, api} from '../dom.mjs'
import {t} from '../i18n.mjs'
import {render} from '../md-dom.mjs'

export async function nativesPage(main) {
    document.title = `${t('Нативы')} · WarRaft`
    const q = h('input', {type: 'search', placeholder: t('Имя: CreateUnit, Group…'), 'aria-label': t('Имя натива')})
    const list = h('div.natives-list')
    main.append(h('h1', {}, t('Нативы')),
        h('p.text-muted', {}, t('Функции, типы и нативки JASS: у каждой свой пост, который можно дополнить, перевести или обсудить. Имена в коде на сайте ведут сюда.')),
        q, list)
    let asked = 0
    const find = async () => {
        const n = ++asked
        let items
        try {
            items = await api(`natives?${new URLSearchParams({q: q.value.trim()})}`)
        } catch (e) {
            list.replaceChildren(h('p.text-muted', {}, t('Не удалось загрузить: {e}', {e: e.message})))
            return
        }
        if (n !== asked) return
        list.replaceChildren(...(items.length
            ? items.map(f => h('a.native-row.block', {href: `/post/${f.post}`}, render(`\`\`\`jass\n${f.declaration}\n\`\`\``)))
            : [h('p.text-muted', {}, t('Ничего не нашлось.'))]))
    }
    let timer
    q.addEventListener('input', () => {
        clearTimeout(timer)
        timer = setTimeout(find, 250)
    })
    q.focus()
    await find()
}
