import {t} from '../i18n.mjs'

export function notFound(main) {
    document.title = `${t('Не найдено')} · WarRaft`
    main.innerHTML = `<h1>${t('Нет такой страницы')}</h1><p><a href="/">${t('На главную')}</a></p>`
}
