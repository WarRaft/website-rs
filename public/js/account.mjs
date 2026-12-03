/**
 * The top's account: "Войти через Discord" (the server's sign-in), or
 * the user signed in (/api/me), their avatar and name, and a sign-out.
 * @param {HTMLElement} box
 */
export async function account(box) {
    let me = null
    try {
        const r = await fetch('/api/me')
        if (r.ok) me = await r.json()
    } catch (_) {
        // No answer: shown as signed out.
    }
    if (!me) {
        box.innerHTML = '<a class="button" href="/api/auth/login">Войти через Discord</a>'
        return
    }
    box.innerHTML = '<img class="avatar" alt="" width="28" height="28"><span class="name"></span><button type="button">Выйти</button>'
    box.querySelector('img').src = me.avatar
    box.querySelector('.name').textContent = me.name
    box.querySelector('button').addEventListener('click', async () => {
        await fetch('/api/auth/logout', {method: 'POST'})
        account(box)
    })
}
