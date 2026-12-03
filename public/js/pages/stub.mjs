/** A section not made yet: its name and what it'll be. */
export function stub(main, title, about) {
    document.title = `${title} · WarRaft`
    main.innerHTML = '<h1></h1><p></p><p class="text-muted">Раздел в разработке.</p>'
    main.querySelector('h1').textContent = title
    main.querySelector('p').textContent = about
}

export function notFound(main) {
    document.title = 'Не найдено · WarRaft'
    main.innerHTML = '<h1>Нет такой страницы</h1><p><a href="/">На главную</a></p>'
}
