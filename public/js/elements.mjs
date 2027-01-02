// The elements a post's text may have (md-rs `META`, and the text's own),
// each with what it's for, beside the form: a click puts it in the text,
// the caret in it (one that's there: the caret only).

import {h} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'
import {parse} from './md.mjs'

/** `[name, what it's for]`, by groups. */
const GROUPS = [
    ['Главное', [
        ['title', 'Заголовок; ответу не нужен'],
        ['tags', 'Теги через пробел, на любом языке'],
        ['author', 'Кто это сделал; известные авторы подсказываются'],
        ['lang', 'Язык поста: ru, uk, en, zh'],
    ]],
    ['Что это за пост', [
        ['model', 'Модель: попадёт в «Модели». Внутри — имя, портрет, иконка и замена текстур, если их не видно по именам файлов; у вещей — at= точка и slot= что это; turn=180 — с какой стороны показать, в градусах; play=all — играть анимации подряд, play=1-9 — только эти, с нуля'],
        ['texture', 'Текстура: попадёт в «Текстуры»'],
        ['map', 'Карта'],
        ['declaration', 'Описание функции, типа или константы JASS'],
    ]],
    ['Файлы', [
        ['preview', 'Картинка поста: id файла'],
        ['minimap', 'Миникарта: id файла'],
        ['gamepath', 'Какой файл игры заменяет'],
        ['replaces', 'Вместо каких текстур годится: id их постов'],
        ['elements', 'Чужие модели рядом со своими: ссылки на их посты'],
        ['carrier', 'На какой модели показать оружие или щит: ссылка; ?at=hand left&seq=3 — точка и анимация, wear=0,3 — что надето'],
    ]],
    ['Связи', [
        ['reply', 'На какой пост это ответ: его id'],
        ['translation', 'Перевод поста, на который отвечаете: ru → en'],
        ['sidebar', 'Оглавление книги: список ссылок'],
    ]],
    ['Предложить правку в ответе', [
        ['tags add', 'Добавить посту теги'],
        ['tags rm', 'Убрать у поста теги'],
        ['author add', 'Указать автора'],
        ['author rm', 'Убрать автора'],
        ['edit', 'Новый текст поста; ставит кнопка «Предложить правку»'],
    ]],
    ['В тексте', [
        ['include', 'Раздел другого поста: ссылка на его заголовок', '<include>', '</include>'],
        ['math', 'Формула LaTeX', '<math>', '</math>'],
        ['table', 'Таблица с объединением ячеек', '<table>\n<tr><th>', '</th></tr>\n<tr><td></td></tr>\n</table>'],
    ]],
]

/** The element `name` holding `inner` put in `src` after the elements at its start: the text, and where `inner` is. */
export function withElement(src, name, inner = '') {
    let at = 0
    for (const p of parse(src).parts) {
        if (p.type === 'meta') at = p.parts.at(-1).mark[1]
        else if (!p.text || src.slice(...p.text).trim()) break
    }
    const open = `${at ? '\n' : ''}<${name}>`
    return [`${src.slice(0, at)}${open}${inner}</${name.split(' ')[0]}>${at ? '' : '\n'}${src.slice(at)}`, at + open.length]
}

/**
 * The list for the form whose text is `text` (md-dom.mjs's editor): its
 * element, and `marked()`, to mark what the text has.
 */
export function elementsPanel(text) {
    const there = name => parse(text.value).parts.find(p => p.type === 'meta' && p.name === name)
    /** Put after the elements at the text's start; the caret in it. */
    const put = name => {
        const old = there(name)
        if (old) return text.caret(old.parts.at(-1).mark[0])
        const [v, at] = withElement(text.value, name)
        text.value = v
        text.caret(at)
    }
    const buttons = []
    const element = h('nav.post-elements', {'aria-label': tr('Элементы поста')},
        ...GROUPS.map(([title, list]) => h('section', {}, h('h4', {}, tr(title)), ...list.map(([name, about, open, close]) => {
            const b = h('button.post-element', {type: 'button', onclick: () => open ? text.insert(open, close) : put(name)},
                h('code', {}, `<${name}>`), icon('check'), h('span.text-muted', {}, tr(about)))
            if (!open) buttons.push([name, b])
            return b
        }))),
        h('p.text-muted', {}, tr('Разметка — markdown, как в Discord. Ctrl+B, I, U — жирный, курсив, подчёркнутый; # подсказывает теги, @ — людей.')))
    const marked = () => {
        const has = new Set(parse(text.value).parts.filter(p => p.type === 'meta').map(p => p.name))
        for (const [name, b] of buttons) b.classList.toggle('there', has.has(name))
    }
    marked()
    return {element, marked}
}
