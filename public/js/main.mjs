import './day-night.mjs'

// The theme's form (render.rs): the mode, each theme's background, a
// reset; it shows what's set (a change elsewhere too: the switch, the
// system's in auto).
const form = document.querySelector('.theme-form')
if (form) {
    const show = () => {
        for (const r of form.elements['theme-mode']) r.checked = r.value === Theme.mode
        form.elements['base-light'].value = Theme.base('light')
        form.elements['base-dark'].value = Theme.base('dark')
    }
    form.addEventListener('change', e => {
        const el = e.target
        if (el.name === 'theme-mode') Theme.mode = el.value
    })
    form.addEventListener('input', e => {
        const el = e.target
        if (el.name === 'base-light') Theme.setBase('light', el.value)
        if (el.name === 'base-dark') Theme.setBase('dark', el.value)
    })
    form.addEventListener('reset', e => {
        e.preventDefault()
        Theme.reset()
    })
    Theme.listen(show)
    show()
}
