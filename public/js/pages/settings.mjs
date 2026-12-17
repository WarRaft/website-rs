import {t} from '../i18n.mjs'

/** The settings: the language, the theme's mode, each theme's background and accent,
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
                <legend>${t('Языки, на которых я читаю')}</legend>
                <label><input name="langs" placeholder="${navigator.languages?.join(', ') ?? ''}"> ${t('по порядку, через запятую')}</label>
                <p class="text-muted">${t('Переведённые части постов показываются на первом из них, на котором есть перевод. Пусто — языки браузера.')}</p>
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
            <fieldset>
                <legend>${t('Акцент (ссылки)')}</legend>
                <label><input type="color" name="accent-light"> ${t('Светлой темы')}</label>
                <label><input type="color" name="accent-dark"> ${t('Тёмной темы')}</label>
            </fieldset>
            <button type="reset">${t('Цвета по умолчанию')}</button>
        </form>
        <p class="text-muted">${t('Остальные цвета сайта выводятся из фона и акцента, так что текст читается при любом выборе.')}</p>
        <p class="text-muted">${t('Когда вы вошли, тема хранится в аккаунте: она та же в других браузерах, а лаунчер может прислать в неё свои цвета (его Настройки → «Цвета лаунчера на сайте»).')}</p>`
    const form = main.querySelector('form')
    const show = () => {
        form.elements['base-light'].value = Theme.base('light')
        form.elements['base-dark'].value = Theme.base('dark')
        form.elements['accent-light'].value = Theme.base('accent-light')
        form.elements['accent-dark'].value = Theme.base('accent-dark')
    }
    form.elements.langs.value = (localStorage.getItem('langs') ?? '').split(',').join(', ')
    form.addEventListener('input', e => {
        if (e.target.name === 'langs') {
            const v = e.target.value.split(/[\s,]+/).filter(Boolean).join(',')
            if (v) localStorage.setItem('langs', v)
            else localStorage.removeItem('langs')
        }
        if (e.target.name === 'base-light') Theme.setBase('light', e.target.value)
        if (e.target.name === 'base-dark') Theme.setBase('dark', e.target.value)
        if (e.target.name?.startsWith('accent-')) Theme.setBase(e.target.name, e.target.value)
    })
    form.addEventListener('reset', e => {
        e.preventDefault()
        // Colors only: the languages stay.
        const langs = form.elements.langs.value
        queueMicrotask(() => {
            form.elements.langs.value = langs
        })
        Theme.reset()
    })
    // Shown again on a change made elsewhere (the defaults),
    // till the page is left.
    const off = Theme.listen(() => form.isConnected ? show() : off())
    show()
}
