// The site's rights (src/roles.rs): each an action, given and taken one
// by one. Their names and what each lets do, as the pages say them (the
// profile's toggles, /users' tags, a token's boxes at /files).
import {h, api, me} from './dom.mjs'
import {t} from './i18n.mjs'

/** Each right's name. */
export const RIGHT_NAMES = {
    delete_posts: 'Удалять чужие посты',
    tags: 'Теги и предложения тегов',
    authors: 'Авторы и предложения авторов',
    translations: 'Переводы чужих постов',
    edits: 'Правки чужих постов',
    files: 'Чужие файлы',
    limits: 'Лимиты загрузки',
    rights: 'Выдавать права',
    game_files: 'Файлы игры',
    reports: 'Жалобы',
}

/** What each right lets do, in full. */
export const RIGHT_ABOUT = {
    delete_posts: 'Удалять любой пост на сайте, не только свои. Удалённый пост 30 дней можно восстановить.',
    tags: 'Менять названия тегов на разных языках и их другие написания, сливать один тег в другой (его посты переходят к тому), принимать и отклонять теги, предложенные к чужим постам.',
    authors: 'Вести таблицу авторов: связывать имена одного автора, его профили (Hive Workshop, XGM, этот сайт, e-mail); принимать и отклонять авторов, предложенных к чужим постам.',
    translations: 'Принимать и отклонять переводы любых постов, как их автор.',
    edits: 'Править любой пост и принимать в него предложенные правки, как его автор.',
    files: 'Удалять чужие файлы и отмечать файлы, которые не считаются в лимит загрузки их владельца.',
    limits: 'Менять лимиты загрузки файлов на странице «Управление».',
    game_files: 'Отмечать файлы как файлы игры: их показывают, но не дают скачать (у каждого они в своей игре).',
    reports: 'Видеть жалобы на посты и закрывать их на странице «Управление», написав, что сделано.',
    rights: 'Выдавать и снимать права тем, у кого этого права нет, и только те права, которые есть у вас самих; себе и другим, кто выдаёт права, — нет. Если право потом снимут с вас, у тех, кому вы его выдали, оно останется. Каждая выдача и снятие записываются в журнал на странице «Управление».',
}

/** /users' tags beside the rights. */
export const TAG_NAMES = {...RIGHT_NAMES, superadmin: 'Суперадмин', bot: 'Бот'}

/**
 * A user's rights as toggles, each with what it lets do (their profile):
 * the server gives them only to the user (locked, unless a superadmin's
 * own) and to whoever gives rights (switchable: `u.settable`, a
 * superadmin's own every one, a giver's those they have themselves).
 */
export async function rightsSection(u) {
    const who = await me()
    if (!who || !u.rights) return null
    const said = h('p.text-muted')
    const all = Object.keys(RIGHT_NAMES)
    const about = who.id === u.id && u.settable.length
        ? t('Ваши права: как суперадмин, вы меняете их себе в любой момент, любые. Другим — как все, по праву «Выдавать права».')
        : u.settable.length
            ? t('Вы выдаёте и снимаете только те права, которые есть у вас самих; остальные заблокированы. Если право потом снимут с вас, у этого пользователя оно останется. Всё записывается в журнал прав.')
            : who.id === u.id
            ? t('Ваши права. Менять их может суперадмин или тот, у кого есть право «Выдавать права».')
            : t('Права того, кто сам выдаёт права, меняет только суперадмин.')
    const box = h('section.rights.block', {}, h('h2', {}, t('Права')),
        u.superadmin ? h('p', {}, h('span.bot-badge', {}, t('Суперадмин')), ' ', t('Меняет себе любые права в любой момент; другим — как все, по праву «Выдавать права».')) : null,
        h('p.text-muted', {}, about), said)
    for (const right of all) {
        const input = h('input', {type: 'checkbox', role: 'switch', checked: u.rights.includes(right), disabled: !u.settable.includes(right)})
        input.addEventListener('change', async () => {
            const want = all.filter(r => r === right ? input.checked : u.rights.includes(r))
            input.disabled = true
            try {
                u.rights = await api(`users/${u.id}/rights`, {method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(want)})
                said.textContent = ''
                // One's own rights changed: the site shown with them.
                if (u.id === who.id) location.reload()
            } catch (e) {
                input.checked = !input.checked
                said.textContent = t('Не сохранено: {e}', {e: e.message})
            }
            input.disabled = !u.settable.includes(right)
        })
        box.append(h('label.toggle', {}, input, h('span.switch', {'aria-hidden': 'true'}),
            h('span.toggle-text', {}, h('strong', {}, t(RIGHT_NAMES[right])), h('span.text-muted', {}, t(RIGHT_ABOUT[right])))))
    }
    return box
}
