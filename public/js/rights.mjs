// The site's rights (src/roles.rs): each an action, given by tokens (one
// right each, never changed: taken back or run out, kept; given again, a
// new one). Their names and what each lets do, as the pages say them (the
// profile's toggles, /users' tags, an assistant's boxes at /files).
import {h, api, me} from './dom.mjs'
import {icon} from './icons.mjs'
import {t, locale} from './i18n.mjs'

/** Each right's name. */
export const RIGHT_NAMES = {
    delete_posts: 'Удалять чужие посты',
    tags: 'Теги сайта',
    post_tags: 'Теги постов',
    authors: 'Авторы и предложения авторов',
    translations: 'Переводы чужих постов',
    edits: 'Правки чужих постов',
    files: 'Чужие файлы',
    limits: 'Лимиты загрузки',
    game_files: 'Файлы игры',
    reports: 'Жалобы',
    previews: 'Превью моделей',
    map_files: 'Файлы из карт',
}

/** What each right lets do, in full. */
export const RIGHT_ABOUT = {
    delete_posts: 'Удалять любой пост на сайте, не только свои. Удалённый пост 30 дней можно восстановить.',
    tags: 'Вести теги сайта: менять их названия на разных языках и другие написания, сливать один тег в другой (его посты переходят к тому), удалять теги, которых нет ни у одного поста.',
    post_tags: 'Принимать и отклонять теги, предложенные к чужим постам.',
    authors: 'Вести таблицу авторов: связывать имена одного автора, его профили (Hive Workshop, XGM, этот сайт, e-mail); принимать и отклонять авторов, предложенных к чужим постам.',
    translations: 'Принимать и отклонять переводы любых постов, как их автор.',
    edits: 'Править любой пост и принимать в него предложенные правки, как его автор.',
    files: 'Удалять чужие файлы и отмечать файлы, которые не считаются в лимит загрузки их владельца.',
    limits: 'Менять лимиты загрузки файлов на странице «Управление».',
    game_files: 'Отмечать файлы как файлы игры: их показывают, но не дают скачать (у каждого они в своей игре).',
    reports: 'Видеть жалобы на посты и закрывать их на странице «Жалобы» (в меню слева), написав, что сделано.',
    previews: 'Делать превью моделей у себя: в VS Code командой «WarRaft: Make model previews» (модели игры рисуются из своей игры) — и отправлять их на сайт.',
    map_files: 'Видеть модели и текстуры, которые есть только в картах, на странице «Найдено в картах» и делать из них посты, когда найден автор.',
}

/** /users' tags beside the rights. */
export const TAG_NAMES = {...RIGHT_NAMES, superadmin: 'Суперадмин', bot: 'Бот'}

const when = ms => new Date(ms).toLocaleString(locale(), {dateStyle: 'medium', timeStyle: 'short'})

/**
 * A user's rights (public), each with what it lets do, and their tokens.
 * A right the asker gives or takes is a toggle; switched, it's a change
 * kept aside, applied with the others by a bar under them (or all
 * cancelled): on, a token each, until the one date chosen or for good;
 * off, the tokens of it the asker gave taken back, all of them by a
 * superadmin. One's own right, not a superadmin's, is
 * a button taking it off oneself, asked beside it first. Under them every
 * token, those taken back and run out too: the log of their rights.
 */
export async function rightsSection(u) {
    const who = await me()
    const box = h('section.rights.block')
    const draw = async (note = '') => {
        const [fresh, tokens] = await Promise.all([api(`users/${encodeURIComponent(u.id)}`), api(`users/${encodeURIComponent(u.id)}/grants`)])
        Object.assign(u, fresh)
        const own = who?.id === u.id
        const giveable = u.giveable ?? []
        const said = h('p.text-muted', {}, note)
        const until = h('input', {type: 'date', min: new Date(Date.now() + 864e5).toISOString().slice(0, 10)})
        const takes = right => !!who && (who.superadmin || own || tokens.some(k => k.right === right && k.in_force && k.revocable))
        const fail = e => {
            said.textContent = t('Не сохранено: {e}', {e: e.message})
        }
        // The changes kept aside (a right: given or taken), and the bar
        // applying them.
        const changes = new Map()
        const count = h('span')
        const when = h('span.row.rights-when', {}, h('span', {}, t('выдать до')), until, h('span.text-muted', {}, t('(пусто — бессрочно)')))
        const apply = h('button.button', {type: 'submit'}, icon('check'), h('span.label', {}, t('Применить')))
        const bar = h('form.row.rights-give', {hidden: true}, count, when, apply,
            h('button.button', {type: 'button', onclick: () => draw()}, icon('close'), h('span.label', {}, t('Отмена'))))
        const show = () => {
            const given = [...changes].filter(([, on]) => on).length
            bar.hidden = !changes.size
            when.hidden = !given
            count.textContent = t('Изменения: выдать {g}, снять {r}', {g: given, r: changes.size - given})
        }
        bar.addEventListener('submit', async e => {
            e.preventDefault()
            apply.disabled = true
            const give = [...changes].filter(([, on]) => on).map(([r]) => r)
            const take = [...changes].filter(([, on]) => !on).map(([r]) => r)
            const notes = []
            try {
                if (give.length) {
                    const expires = until.value ? new Date(`${until.value}T23:59:59`).getTime() : null
                    await api(`users/${encodeURIComponent(u.id)}/grants`, {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({rights: give, expires})})
                }
                for (const right of take) {
                    const r = await api(`users/${encodeURIComponent(u.id)}/grants/${right}`, {method: 'DELETE'})
                    if (r.still) notes.push(t(RIGHT_NAMES[right]))
                }
            } catch (err) {
                await draw(t('Не сохранено: {e}', {e: err.message}))
                return
            }
            if (own) return location.reload()
            await draw(notes.length ? t('Ваши токены сняты, но эти права у пользователя остались (их выдали и другие): {list}.', {list: notes.join(', ')}) : '')
        })
        const rows = Object.keys(RIGHT_NAMES).map(right => {
            const has = u.rights.includes(right)
            const text = h('span.toggle-text', {}, h('strong', {}, t(RIGHT_NAMES[right])), h('span.text-muted', {}, t(RIGHT_ABOUT[right])))
            if (own && has && !who.superadmin) {
                // Off oneself: asked beside it.
                const ask = h('span.rights-ask')
                const off = h('button.button.small', {type: 'button', onclick: () => {
                    off.hidden = true
                    ask.replaceChildren(h('span', {}, t('Снять с себя? Вернуть его сможет только тот, кто вправе его выдать.')),
                        h('button.button.small.danger', {type: 'button', onclick: async () => {
                            try {
                                await api(`users/${encodeURIComponent(u.id)}/grants/${right}`, {method: 'DELETE'})
                                location.reload()
                            } catch (e) {
                                fail(e)
                            }
                        }}, t('Снять')),
                        h('button.button.small', {type: 'button', onclick: () => {
                            ask.replaceChildren()
                            off.hidden = false
                        }}, t('Отмена')))
                }}, t('Снять с себя'))
                return h('div.toggle.own-right', {}, h('span.switch.on', {'aria-hidden': 'true'}), text, h('span.rights-off', {}, off, ask))
            }
            const input = h('input', {type: 'checkbox', role: 'switch', checked: has, disabled: has ? !takes(right) : !giveable.includes(right)})
            const row = h('label.toggle', {}, input, h('span.switch', {'aria-hidden': 'true'}), text)
            input.addEventListener('change', () => {
                // Back as it was: no change; else one kept aside.
                input.checked === has ? changes.delete(right) : changes.set(right, input.checked)
                row.classList.toggle('marked', input.checked !== has)
                show()
            })
            return row
        })
        const about = !who
            ? t('Права выдаются токенами. Кто их выдал, видно ниже.')
            : who.superadmin
                ? t('Как суперадмин, вы выдаёте любые права, себе тоже, и снимаете любые токены.')
                : giveable.length
                    ? t('Вы выдаёте только те права, которые есть у вас самих, и снимаете токены, которые выдали сами.')
                    : own ? t('Свои права вы можете с себя снять.') : t('Права выдаёт тот, у кого они есть сами.')
        box.replaceChildren(...[h('h2', {}, t('Права')),
            u.superadmin ? h('p', {}, h('span.bot-badge', {}, t('Суперадмин')), ' ', t('Выдаёт любые права и снимает любые токены.')) : null,
            h('p.text-muted', {}, about),
            said, ...rows, bar,
            h('h3', {}, t('Токены')),
            tokens.length ? h('div.grants', {}, ...tokens.map(k => grantRow(k, draw, fail))) : h('p.text-muted', {}, t('Пока ни одного.'))].filter(Boolean))
    }
    await draw()
    return box
}

/** A token: its right, who gave it and when, until when, its state. */
function grantRow(k, draw, fail) {
    const state = k.revoked
        ? t('снят: {who}, {when}', {who: k.revoked.by?.name ?? '?', when: when(k.revoked.at)})
        : k.in_force ? t('действует') : t('истёк')
    const back = k.revocable && k.in_force ? h('button.icon-button.small', {type: 'button', 'data-tip': t('Снять токен'), 'aria-label': t('Снять токен'), onclick: async () => {
        try {
            await api(`grants/${k.id}`, {method: 'DELETE'})
            await draw()
        } catch (e) {
            fail(e)
        }
    }}, icon('close')) : null
    return h(`div.grant${k.in_force ? '' : '.gone'}`, {},
        h('strong', {}, t(RIGHT_NAMES[k.right] ?? k.right)),
        h('span.text-muted', {}, k.by ? t('выдал {who}, {when}', {who: k.by.name, when: when(k.at)}) : t('с прежних времён, {when}', {when: when(k.at)}),
            ' · ', k.expires ? t('до {when}', {when: when(k.expires)}) : t('бессрочно'), ' · ', state),
        back)
}
