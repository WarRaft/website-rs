/** The theme's settings: the mode, each theme's background, the defaults. */
export function settings(main) {
    document.title = 'Тема · WarRaft'
    main.innerHTML = `
        <h1>Тема</h1>
        <form class="theme-form block">
            <fieldset>
                <legend>Тема</legend>
                <label><input type="radio" name="theme-mode" value="light"> Светлая</label>
                <label><input type="radio" name="theme-mode" value="dark"> Тёмная</label>
                <label><input type="radio" name="theme-mode" value="auto"> Как в системе</label>
            </fieldset>
            <fieldset>
                <legend>Фон</legend>
                <label><input type="color" name="base-light"> Светлой темы</label>
                <label><input type="color" name="base-dark"> Тёмной темы</label>
            </fieldset>
            <button type="reset">Цвета по умолчанию</button>
        </form>
        <p class="text-muted">Остальные цвета сайта выводятся из фона, так что текст читается при любом выборе.</p>`
    const form = main.querySelector('form')
    const show = () => {
        for (const r of form.elements['theme-mode']) r.checked = r.value === Theme.mode
        form.elements['base-light'].value = Theme.base('light')
        form.elements['base-dark'].value = Theme.base('dark')
    }
    form.addEventListener('change', e => {
        if (e.target.name === 'theme-mode') Theme.mode = e.target.value
    })
    form.addEventListener('input', e => {
        if (e.target.name === 'base-light') Theme.setBase('light', e.target.value)
        if (e.target.name === 'base-dark') Theme.setBase('dark', e.target.value)
    })
    form.addEventListener('reset', e => {
        e.preventDefault()
        Theme.reset()
    })
    // Shown again on a change made elsewhere (the switch, the system's),
    // till the page is left.
    const off = Theme.listen(() => form.isConnected ? show() : off())
    show()
}
