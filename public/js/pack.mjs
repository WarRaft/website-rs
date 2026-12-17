// A post's files taken apart (README "Asset store", "Bundles"; the
// server's: src/packs.rs): the models in them with their portraits,
// icons and textures, what's missing, what nothing names, shown under the
// form's text; a `<bundle>` is put in the text by a press, nobody writes
// it by hand.

import {h, api} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'
import {parse} from './md.mjs'

/** A file kept as an asset, by its name. */
export const isAsset = name => /\.(mdx|mdl|blp|tga|dds)$/i.test(name)

/** The text's elements called `name`. */
const metas = (src, ...names) => parse(src).parts.filter(p => p.type === 'meta' && names.includes(p.name))
const inner = (src, el) => src.slice(el.parts[0].mark[1], el.parts.at(-1).mark[0])
const model = text => /^\s*model\s*=\s*([0-9a-f]{64})\s*$/im.exec(text)?.[1].toLowerCase()

/** `bundle` in the text `src`: in place of the one of its model, else after its files. */
function withBundle(src, bundle) {
    const end = el => el.parts.at(-1).mark[1]
    const old = metas(src, 'bundle').find(el => model(inner(src, el)) === model(bundle))
    if (old) return src.slice(0, old.parts[0].mark[0]) + bundle + src.slice(end(old))
    const all = metas(src, 'title', 'tags', 'files', 'model', 'texture', 'map', 'bundle', 'author')
    const at = all.length ? Math.max(...all.map(end)) : 0
    return `${src.slice(0, at)}${at ? '\n' : ''}${bundle}${at ? '' : '\n'}${src.slice(at)}`
}

/**
 * The panel of the form whose text is `text` (`{value}`): its element, and
 * `refresh(sent)`, asked for when its files changed (`sent`: what's
 * uploaded here, `{id, path, mine}`: the game's own too, which isn't the
 * user's to post; a path's folder says whose a texture is).
 */
export function packPanel(text) {
    const el = h('section.pack')
    let known = []
    const said = {fill: {}, icons: {}}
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
            v = await api('bundles/pack', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({files, paths, ...said})})
        } catch (e) {
            if (mine === turn) el.replaceChildren(h('p.text-muted', {}, tr('Файлы не разобраны: {e}', {e: e.message})))
            return
        }
        if (mine === turn) show(v)
    }
    /** The kind's element (`<model></model>`) put in, if the text has none. */
    const kind = name => {
        if (!metas(text.value, 'model', 'texture', 'map', 'declaration').length) text.value = `<${name}></${name}>\n${text.value}`
    }
    const show = v => {
        if (!v.elements.length && !v.unused.length) return el.replaceChildren()
        const there = metas(text.value, 'bundle').map(b => inner(text.value, b).trim())
        const written = e => there.find(b => model(b) === e.model)
        const body = e => e.text.replace(/^<bundle>\n|\n<\/bundle>$/g, '').trim()
        const put = list => {
            kind('model')
            for (const e of list) text.value = withBundle(text.value, e.text)
            show(v)
        }
        const left = v.elements.filter(e => written(e) !== body(e))
        el.replaceChildren(...[
            h('h3', {}, v.elements.length ? tr('Что в файлах') : tr('Текстуры')),
            ...v.elements.map(e => {
                const now = written(e)
                return h('div.block.pack-element', {},
                    h('div.row', {},
                        e.icon_picture ? h('img.bundle-icon', {src: e.icon_picture, alt: tr('Иконка'), width: 32, height: 32}) : icon('model'),
                        h('strong.grow', {}, e.name, h('span.text-muted', {}, e.portrait ? ` · ${tr('с портретом')}` : '')),
                        now === body(e)
                            ? h('span.text-muted', {}, icon('check'), ' ', tr('В посте'))
                            : h('button', {type: 'button', onclick: () => put([e])}, icon(now ? 'save' : 'plus'), h('span.label', {}, now ? tr('Обновить в посте') : tr('Добавить в пост')))),
                    e.textures.length ? h('div.tiles.small', {}, ...e.textures.map(t => tile(t, t.game ? h('span.tile-title.text-muted', {}, tr('из игры')) : null))) : null)
            }),
            left.length > 1 ? h('div.buttons', {}, h('button', {type: 'button', onclick: () => put(left)}, icon('plus'), h('span.label', {}, tr('Добавить все ({n})', {n: left.length})))) : null,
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
            v.elements.length ? null : h('div.block', {}, h('div.tiles.small', {}, ...v.unused.map(x => tile(x))),
                metas(text.value, 'texture').length ? null : h('div.buttons', {}, h('button', {type: 'button', onclick: () => {
                    kind('texture')
                    show(v)
                }}, icon('plus'), h('span.label', {}, tr('Это пост текстуры'))))),
        ].filter(Boolean))
    }
    /** An unused texture made a model's icon: the one model's, or the one picked. */
    const iconOf = (x, elements) => {
        const set = key => {
            said.icons[key] = x.key
            refresh()
        }
        if (elements.length === 1) return h('button.small', {type: 'button', onclick: () => set(elements[0].model)}, tr('Иконка'))
        const pick = h('select', {'aria-label': tr('Иконка модели')}, h('option', {value: ''}, tr('Иконка модели')), ...elements.map(e => h('option', {value: e.model}, e.name)))
        pick.addEventListener('change', () => pick.value && set(pick.value))
        return pick
    }
    return {element: el, refresh}
}
