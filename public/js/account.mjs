import {me} from './dom.mjs'

/**
 * The top's account: "Войти через Discord" (the server's sign-in), or
 * the user signed in (/api/me), their avatar and name, and a sign-out.
 * @param {HTMLElement} box
 */
export async function account(box) {
    const user = await me()
    if (!user) {
        box.innerHTML = '<a class="button" href="/api/auth/login">Войти через Discord</a>'
        return
    }
    box.innerHTML = '<img class="avatar" alt="" width="28" height="28"><span class="name"></span><a href="/admin" hidden>Управление</a><button type="button">Выйти</button>'
    box.querySelector('a').hidden = !user.rights?.length
    box.querySelector('img').src = user.avatar
    box.querySelector('.name').textContent = user.name
    box.querySelector('button').addEventListener('click', async () => {
        await fetch('/api/auth/logout', {method: 'POST'})
        location.reload()
    })
}
