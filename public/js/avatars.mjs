// Users' avatars: Discord's animated ones (their hash begins with `a_`)
// moving on their page, and elsewhere while the pointer is over them or
// their user's line, as in Discord: a page of posts stays still, and a
// still one is ten times lighter. One that doesn't load: Discord's default.

const NO_AVATAR = 'https://cdn.discordapp.com/embed/avatars/0.png'
const still = matchMedia('(prefers-reduced-motion: reduce)')

/**
 * The address `src` (the server's: a still PNG) of an avatar `size`
 * pixels wide, moving if it's an animated one.
 * @param {string} src
 * @param {number} size a power of two, 16 and up
 */
export function moving(src, size) {
    const sized = src.replace('size=64', `size=${size}`)
    return still.matches ? sized : sized.replace(/(\/avatars\/\d+\/a_\w+)\.png\?/, '$1.webp?animated=true&')
}

// Discord gives an avatar no more once its user has another (the server
// renews the addresses every few hours). An image's `error` doesn't
// bubble: caught on its way down.
addEventListener('error', e => {
    const img = e.target
    if (img instanceof HTMLImageElement && img.matches('.avatar, .profile-avatar') && img.src !== NO_AVATAR) img.src = NO_AVATAR
}, true)

/** The avatar under the pointer: itself, its still address. @type {{line: Element, img: HTMLImageElement, src: string}|null} */
let over = null

addEventListener('pointerover', e => {
    const line = e.target instanceof Element ? e.target.closest('.user-row, a, button, .avatar') : null
    if (over && line === over.line) return
    if (over) {
        over.img.src = over.src
        over = null
    }
    const img = line?.matches('.avatar') ? line : line?.querySelector('.avatar')
    if (!(img instanceof HTMLImageElement)) return
    const to = moving(img.src, 64)
    if (to === img.src) return
    const now = over = {line, img, src: img.src}
    // Loaded first: the still one stays till then.
    const loaded = new Image()
    loaded.onload = () => { if (over === now) img.src = to }
    loaded.src = to
})
document.documentElement.addEventListener('pointerleave', () => {
    if (over) over.img.src = over.src
    over = null
})
