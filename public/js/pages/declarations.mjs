// /declarations: the game's natives, functions, types and globals a post
// describes (`<declaration>`: src/declarations.rs), found by any part of
// the name as it's typed and by their posts' tags (the menu's head, list-head.mjs).
import {h, api, moreButton} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {t} from '../i18n.mjs'
import {render} from '../md-dom.mjs'
import {listHead} from '../list-head.mjs'
import {tagsOf, tagsBeside} from './posts.mjs'

export async function declarationsPage(main) {
    document.title = `${t('Объявления')} · WarRaft`
    const list = h('div.declarations-list')
    const box = h('div')
    let asked = 0
    await listHead(main, {
        title: t('Объявления'), placeholder: t('Имя: CreateUnit, Group…'),
        about: t('Нативы, функции, типы и глобальные переменные JASS: у каждого свой пост, который можно дополнить, перевести или обсудить. Имена в коде на сайте ведут сюда.'),
        names: tagsOf, offer: s => tagsBeside(s, {kind: 'declaration'}),
        show: async ({q, on, off}) => {
            const n = ++asked
            const query = q.trim()
            let from = 0
            list.replaceChildren()
            box.replaceChildren()
            /** The next 50; whether there may be more. */
            const page = async () => {
                let items
                try {
                    items = await api(`declarations?${new URLSearchParams({q: query, from, tags: on.map(x => x.id).join(','), not: off.map(x => x.id).join(',')})}`)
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
        },
    })
    main.append(list, box)
    main.querySelector('.list-search')?.focus()
}
