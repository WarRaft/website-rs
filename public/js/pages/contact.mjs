// /contact: a letter to those who run the site (src/reports.rs `contact`),
// no account needed: a claim, a question, a bug. `?post=<id>`: of that post
// (its flag's link, for who isn't signed in).
import {h, me, api} from '../dom.mjs'
import {icon} from '../icons.mjs'
import {t} from '../i18n.mjs'

export async function contact(main) {
    document.title = `${t('Написать нам')} · WarRaft`
    const id = new URLSearchParams(location.search).get('post') ?? ''
    const text = h('textarea', {name: 'text', rows: 8, maxlength: 5000, required: true})
    const back = h('input', {name: 'contact', type: 'text', maxlength: 200, autocomplete: 'email', placeholder: t('Почта, Discord, ссылка на профиль')})
    const send = h('button', {type: 'submit'}, icon('mail'), h('span.label', {}, t('Отправить')))
    const status = h('span.text-muted', {role: 'status'})
    const of = h('p', {hidden: true})
    const form = h('form.contact.block', {},
        of,
        h('label', {}, t('Сообщение'), text),
        h('label', {}, t('Как вам ответить'), back),
        h('p.text-muted', {}, t('Необязательно, но без этого ответить не получится. Сообщение и контакт увидят только те, кто разбирает жалобы.')),
        h('div.row', {}, send, status))
    main.append(h('h1', {}, t('Написать нам')),
        h('p', {}, t('Регистрация не нужна. Если на сайте лежит ваша работа без вашего согласия, пришлите ссылку на неё и напишите, что вы её автор: мы закроем доступ к файлам или уберём её. Вопросы и сообщения об ошибках — тоже сюда.')),
        form)
    form.addEventListener('submit', async e => {
        e.preventDefault()
        send.disabled = true
        status.textContent = ''
        try {
            await api('contact', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({text: text.value, contact: back.value, post: id})})
            form.replaceChildren(h('p', {role: 'status'}, t('Отправлено, спасибо.'), ' ', back.value.trim() ? t('Ответим сюда: {contact}', {contact: back.value.trim()}) : ''))
        } catch (err) {
            // What's written stays.
            status.textContent = err.status === 429 ? t('Слишком много сообщений. Попробуйте через час.') : err.message
            send.disabled = false
        }
    })
    if (id) {
        const p = await api(`posts/${encodeURIComponent(id)}`).catch(() => null)
        of.replaceChildren(t('О посте:'), ' ', h('a', {href: `/post/${id}`}, p?.title || p?.post?.title || id))
        of.hidden = false
    }
    // Signed in: an answer can reach them by their account.
    const user = await me()
    if (user && !back.value) back.value = user.username ? `Discord: ${user.username}` : ''
}
