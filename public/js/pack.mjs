// A post's files taken apart (README "Asset store", "Elements"; the
// server's: src/packs.rs): the models in them with their portraits,
// icons and textures, what's missing, what nothing names, shown under the
// form's text. What names don't tell is said in the text's <model> (or
// <texture>): an icon picked here is written in it.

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
/** What's said in the text's <model>, <texture> (src/elements.rs). */
export const saidIn = src => metas(src, 'model', 'texture').map(el => inner(src, el).trim()).join('\n')
/** A file that says it, as packs have it: the site puts it in the text. */
const SETTINGS = 'settings.bni'
/** What a post's taken apart by: its assets and what's said of them. */
export const isPacked = name => isAsset(name) || name.split('/').pop().toLowerCase() === SETTINGS

/**
 * The panel of the form whose text is `text` (`{value}`) and whose files'
 * ids `named()` gives: its element, and `refresh(sent)`, asked for when
 * its files or what's said of them changed (`sent`: what's uploaded here,
 * `{id, path, mine}`: the game's own too, which isn't the user's to post;
 * a path's folder says whose a texture is).
 */
export function packPanel(text, named) {
    const el = h('section.pack')
    let known = []
    const said = {fill: {}, icons: {}}
    /** `words` said in the text: in its <model> (its <texture>; made if there's neither). */
    const say = words => {
        const v = text.value
        const has = metas(v, 'model', 'texture')[0]
        const put = words.trim() ? `\n${words.trim()}\n` : ''
        text.value = has ? v.slice(0, has.parts[0].mark[1]) + put + v.slice(has.parts.at(-1).mark[0]) : `<model>${put}</model>\n${v}`
    }
    const tile = (x, ...under) => h('span.tile', {'data-tip': x.name}, h('span.tile-pic', {}, x.picture ? h('img', {src: x.picture, alt: '', loading: 'lazy'}) : icon(x.model ? 'model' : 'image')), h('span.tile-title', {}, x.name.split(/[\\/]/).pop()), ...under)
    let turn = 0
    const refresh = async (sent = known) => {
        known = sent
        const files = [...new Set([...named(), ...known.filter(f => !f.mine).map(f => f.id)])]
        const paths = Object.fromEntries(known.map(f => [f.id, f.path]))
        const mine = ++turn
        if (!files.length) return el.replaceChildren()
        const words = saidIn(text.value)
        let v
        try {
            v = await api('elements', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({files, paths, ...said, ...words ? {settings: words} : {}})})
        } catch (e) {
            if (mine === turn) el.replaceChildren(h('p', {}, icon('warning'), ' ', tr('Файлы не разобраны: {e}', {e: e.message})))
            return
        }
        // An icon picked: written in the text.
        if (Object.keys(said.icons).length) {
            said.icons = {}
            say(v.settings ?? '')
        }
        if (mine === turn) show(v)
    }
    /** What it starts as: the things as they were found. */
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
            // Nothing said yet: the things as they are, to be changed there.
            v.elements.some(e => e.file) && !saidIn(text.value) && !v.settings ? h('div.buttons', {}, h('button', {type: 'button', onclick: () => {
                say(template(v.elements))
                refresh()
            }}, icon('edit'), h('span.label', {}, tr('Записать в <model>, что где')))) : null,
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
