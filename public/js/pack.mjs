// A post's files taken apart (README "Asset store", "Elements"; the
// server's: src/packs.rs): the models in them with their portraits,
// icons and textures, what's missing, what nothing names, shown under the
// form's text. What names don't tell is in the post's settings.bni: an
// icon picked here is written in it, and it's edited here as text.

import {h, api} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'
import {parse} from './md.mjs'

/** A file kept as an asset, by its name. */
export const isAsset = name => /\.(mdx|mdl|blp|tga|dds)$/i.test(name)

/** The text's elements called `name`. */
const metas = (src, ...names) => parse(src).parts.filter(p => p.type === 'meta' && names.includes(p.name))
const inner = (src, el) => src.slice(el.parts[0].mark[1], el.parts.at(-1).mark[0])

/** The elements that say what a post is. */
const KINDS = ['model', 'texture', 'map', 'declaration']
/** The file that says what names don't (src/elements.rs). */
export const SETTINGS = 'settings.bni'
/** What a post's taken apart by: its assets and what's said of them. */
export const isPacked = name => isAsset(name) || name.split('/').pop().toLowerCase() === SETTINGS

/**
 * The panel of the form whose text is `text` (`{value}`): its element, and
 * `refresh(sent)`, asked for when its files changed (`sent`: what's
 * uploaded here, `{id, path, mine}`: the game's own too, which isn't the
 * user's to post; a path's folder says whose a texture is). `settings(text)`:
 * the post's settings.bni is to be this (null: none).
 */
export function packPanel(text, settings) {
    const el = h('section.pack')
    let known = []
    const said = {fill: {}, icons: {}}
    // settings.bni being written: its text (null: not open).
    let writing = null
    const tile = (x, ...under) => h('span.tile', {'data-tip': x.name}, h('span.tile-pic', {}, x.picture ? h('img', {src: x.picture, alt: '', loading: 'lazy'}) : icon(x.model ? 'model' : 'image')), h('span.tile-title', {}, x.name.split(/[\\/]/).pop()), ...under)
    let turn = 0
    const refresh = async (sent = known) => {
        known = sent
        const named = metas(text.value, 'files').flatMap(f => inner(text.value, f).split(/\s+/).filter(Boolean))
        const files = [...new Set([...named, ...known.filter(f => !f.mine).map(f => f.id)])]
        const paths = Object.fromEntries(known.map(f => [f.id, f.path]))
        const mine = ++turn
        if (!files.length) return el.replaceChildren()
        let v
        try {
            v = await api('elements', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({files, paths, ...said})})
        } catch (e) {
            if (mine === turn) el.replaceChildren(h('p', {}, icon('warning'), ' ', tr('Файлы не разобраны: {e}', {e: e.message})), ...known.some(f => !isAsset(f.path) && isPacked(f.path)) ? [h('div.pack-settings', {}, own({settings: null, elements: []}))] : [])
            return
        }
        // An icon picked: kept in the post's settings.bni.
        if (Object.keys(said.icons).length) {
            said.icons = {}
            settings(v.settings)
        }
        if (mine === turn) show(v)
    }
    /** settings.bni: opened, written, put in the post. */
    const own = v => {
        if (writing === null) {
            const has = known.find(f => !isAsset(f.path) && isPacked(f.path))
            return h('div.block', {}, h('div.row', {}, h('span.grow', {}, h('strong', {}, SETTINGS), h('span.text-muted', {}, ` · ${tr('имя, портрет, иконка и замена текстур, если их не видно по именам файлов')}`)),
                h('button', {type: 'button', onclick: async () => {
                    writing = v.settings ?? (has ? await fetch(`/files/${has.id}/${SETTINGS}`).then(r => r.text()) : template(v.elements))
                    el.querySelector('.pack-settings')?.replaceChildren(own(v))
                }}, icon('edit'), h('span.label', {}, has ? tr('Изменить') : tr('Создать')))))
        }
        const area = h('textarea.code', {rows: Math.min(20, writing.split('\n').length + 2), spellcheck: false, 'aria-label': SETTINGS})
        area.value = writing
        area.addEventListener('input', () => { writing = area.value })
        const close = () => {
            writing = null
            el.querySelector('.pack-settings')?.replaceChildren(own(v))
        }
        return h('div.block', {}, h('strong', {}, SETTINGS), area, h('div.buttons', {},
            h('button', {type: 'button', onclick: () => {
                const text = writing.trim()
                writing = null
                settings(text ? `${text}\n` : null)
            }}, icon('save'), h('span.label', {}, tr('Сохранить'))),
            h('button', {type: 'button', onclick: close}, icon('close'), h('span.label', {}, tr('Отмена')))))
    }
    /** What a new one starts as: the things as they were found. */
    const template = list => list.filter(e => e.file).map(e => `[${e.name}]\nmodel=${e.file}\n`).join('\n') || '[Name]\nmodel=\n'
    /** The kind's element (`<model></model>`) put in, if the text has none. */
    const kind = name => {
        if (!metas(text.value, ...KINDS).length) text.value = `<${name}></${name}>\n${text.value}`
    }
    const show = v => {
        if (!v.elements.length && !v.unused.length) return el.replaceChildren()
        const is = v.elements.some(e => e.model) ? 'model' : 'texture'
        el.replaceChildren(...[
            h('h3', {}, v.elements.length ? tr('Что в файлах') : tr('Текстуры')),
            ...v.elements.map(e => h('div.block.pack-element', {},
                h('div.row', {},
                    e.icon_picture ? h('img.element-icon', {src: e.icon_picture, alt: tr('Иконка'), width: 32, height: 32}) : icon('model'),
                    h('strong.grow', {}, e.name, h('span.text-muted', {}, e.portrait ? ` · ${tr('с портретом')}` : ''))),
                e.textures.length ? h('div.tiles.small', {}, ...e.textures.map(t => tile(t, t.game ? h('span.tile-title.text-muted', {}, tr('из игры')) : null))) : null)),
            v.elements.length > 1 ? h('p.text-muted', {}, tr('Несколько моделей в одном посте — варианты одной вещи. Не связанные между собой лучше публиковать отдельными постами.')) : null,
            ...v.missing.map(m => h('div.block.pack-missing', {},
                h('p', {}, icon('warning'), ' ', tr('Не хватает {name}', {name: m.name}), h('span.text-muted', {}, ` · ${m.elements.map(n => v.elements[n].name).join(', ')}`)),
                h('p.text-muted', {}, m.maybe.length ? tr('Добавьте файл с этим именем или выберите из загруженных раньше:') : tr('Добавьте файл с этим именем. Можно опубликовать и так: текстура будет отмечена как отсутствующая.')),
                m.maybe.length ? h('div.tiles.small', {}, ...m.maybe.map(x => tile(x, h('button.small', {type: 'button', onclick: () => {
                    said.fill[m.name] = x.key
                    refresh()
                }}, tr('Эта'))))) : null)),
            v.unused.length && v.elements.length ? h('div.block', {}, h('p', {}, tr('Эти файлы не использует ни одна модель')),
                h('div.tiles.small', {}, ...v.unused.map(x => tile(x, x.model ? null : iconOf(x, v.elements))))) : null,
            v.elements.length ? null : h('div.block', {}, h('div.tiles.small', {}, ...v.unused.map(x => tile(x)))),
            // What the post is, said by a press.
            metas(text.value, ...KINDS).length ? null : h('div.buttons', {}, h('button', {type: 'button', onclick: () => {
                kind(is)
                show(v)
            }}, icon('plus'), h('span.label', {}, is === 'model' ? tr('Это пост модели') : tr('Это пост текстуры')))),
            h('div.pack-settings', {}, own(v)),
        ].filter(Boolean))
    }
    /** An unused texture made a model's icon: the one model's, or the one picked. */
    const iconOf = (x, elements) => {
        const set = key => {
            said.icons[key] = x.key
            refresh()
        }
        elements = elements.filter(e => e.model)
        if (!elements.length) return null
        if (elements.length === 1) return h('button.small', {type: 'button', onclick: () => set(elements[0].model)}, tr('Иконка'))
        const pick = h('select', {'aria-label': tr('Иконка модели')}, h('option', {value: ''}, tr('Иконка модели')), ...elements.map(e => h('option', {value: e.model}, e.name)))
        pick.addEventListener('change', () => pick.value && set(pick.value))
        return pick
    }
    return {element: el, refresh}
}
