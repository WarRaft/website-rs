import {t} from '../i18n.mjs'

/** The settings: the language, the theme's mode, each theme's background,
 * the defaults (on a phone the top hasn't the switches). */
export function settings(main) {
    document.title = `${t('Настройки')} · WarRaft`
    main.innerHTML = `
        <h1>${t('Настройки')}</h1>
        <form class="theme-form block">
            <fieldset>
                <legend>${t('Язык')}</legend>
                <lang-switch></lang-switch>
            </fieldset>
            <fieldset>
                <legend>${t('Тема')}</legend>
                <theme-switch></theme-switch>
            </fieldset>
            <fieldset>
                <legend>${t('Фон')}</legend>
                <label><input type="color" name="base-light"> ${t('Светлой темы')}</label>
                <label><input type="color" name="base-dark"> ${t('Тёмной темы')}</label>
            </fieldset>
            <button type="reset">${t('Цвета по умолчанию')}</button>
        </form>
        <p class="text-muted">${t('Остальные цвета сайта выводятся из фона, так что текст читается при любом выборе.')}</p>`
    const form = main.querySelector('form')
    const show = () => {
        form.elements['base-light'].value = Theme.base('light')
        form.elements['base-dark'].value = Theme.base('dark')
    }
    form.addEventListener('input', e => {
        if (e.target.name === 'base-light') Theme.setBase('light', e.target.value)
        if (e.target.name === 'base-dark') Theme.setBase('dark', e.target.value)
    })
    form.addEventListener('reset', e => {
        e.preventDefault()
        Theme.reset()
    })
    // Shown again on a change made elsewhere (the defaults),
    // till the page is left.
    const off = Theme.listen(() => form.isConnected ? show() : off())
    show()
}
