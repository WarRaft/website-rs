// The uploader of a post's form: files and whole folders (dropped
// anywhere on the form, picked, pasted), each a row with how far it is,
// its folder kept (a pack's models and textures may lie in folders;
// src/packs.rs looks in a model's own first). Three at once; one that
// failed may be tried again, one taken off leaves the post.

import {h, api, loading, pageSignal} from './dom.mjs'
import {icon} from './icons.mjs'
import {t as tr} from './i18n.mjs'
import {isAsset} from './pack.mjs'
import {size} from './pages/files.mjs'

/** How many are sent at once. */
const AT_ONCE = 3
/** What systems leave in folders: never sent (said). */
const junk = path => /(^|\/)(\.[^/]*|__MACOSX(\/.*)?|Thumbs\.db|desktop\.ini)$/i.test(path) || /(^|\/)(__MACOSX|\.[^/]+)\//.test(path)

/** A drop's files, its folders opened: each `{file, path}`. (Its entries are taken at once: gone after the event.) */
export async function dropped(transfer) {
    const entries = [...transfer.items].filter(i => i.kind === 'file').map(i => i.webkitGetAsEntry?.() ?? i.getAsFile()).filter(Boolean)
    const out = []
    const open = async (e, at) => {
        if (e instanceof File) return out.push({file: e, path: e.name})
        if (e.isFile) return out.push({file: await new Promise((ok, no) => e.file(ok, no)), path: at + e.name})
        const r = e.createReader()
        // A folder gives its entries by portions, an empty one last.
        for (;;) {
            const some = await new Promise((ok, no) => r.readEntries(ok, no))
            if (!some.length) return
            for (const x of some) await open(x, `${at}${e.name}/`)
        }
    }
    for (const e of entries) await open(e, '')
    return out
}

/** One file sent: the site's answer; `said(0–1)` how far. */
function send(file, name, said) {
    return new Promise((ok, no) => {
        const x = new XMLHttpRequest()
        x.open('POST', '/api/files')
        x.setRequestHeader('X-Name', encodeURIComponent(name))
        // A post's picture is kept as pixels (what it shows); a model, a texture as an asset.
        const as = /^image\/(png|jpeg|gif|webp)$/.test(file.type) ? 'pixels' : isAsset(name) ? 'asset' : null
        if (as) x.setRequestHeader('X-As', as)
        x.setRequestHeader('Content-Type', file.type || 'application/octet-stream')
        x.upload.onprogress = e => e.lengthComputable && said(e.loaded / e.total)
        x.onload = () => {
            let v = null
            try { v = JSON.parse(x.responseText) } catch { /* said below */ }
            x.status < 300 && v ? ok(v) : no(new Error(v?.error ?? `${x.status} ${x.statusText}`))
        }
        x.onerror = () => no(new Error(tr('нет связи')))
        x.onabort = () => no(new Error(tr('прервано')))
        pageSignal().addEventListener('abort', () => x.abort(), {once: true})
        x.send(file)
    })
}

/**
 * The uploader: `{element, add, busy, kept, rows}`. `onChange` after files came
 * (`added`: their ids, the user's to post) or one was taken off
 * (`removed`: its id); `drop`: those of a name; `small`: one line high (an answer's form).
 * @param {{small?: boolean, onChange: (c: {added?: string[], removed?: string}) => void, onBusy?: (busy: boolean) => void}} o
 */
export function uploader(o) {
    /** @type {{path: string, size: number, state: 'wait'|'sending'|'done'|'failed', file?: File, v?: object, el: HTMLElement}[]} */
    const rows = []
    const list = h('ul.upload-list')
    const total = h('span.text-muted.grow')
    const note = h('p.text-muted.upload-note')
    const clear = h('button.small', {type: 'button', onclick: () => retry()}, icon('undo'), h('span.label', {}, tr('Повторить неудавшиеся')))
    const pick = (folder, label, name) => {
        const input = h('input', {type: 'file', multiple: true, hidden: true, webkitdirectory: folder})
        input.addEventListener('change', () => {
            add([...input.files].map(file => ({file, path: file.webkitRelativePath || file.name})))
            input.value = ''
        })
        return [h('button', {type: 'button', onclick: () => input.click()}, icon(name), h('span.label', {}, label)), input]
    }
    const zone = h(`div.upload-zone${o.small ? '.small' : ''}`, {},
        o.small ? null : icon('plus'),
        h('p', {}, h('strong', {}, tr('Перетащите сюда файлы или целые папки')), h('br'), h('span.text-muted', {}, o.small
            ? tr('Папки — со всем, что внутри.')
            : tr('Можно бросить в любое место страницы. Папка загрузится со всем, что внутри: модели сами найдут свои текстуры. Картинки можно вставить из буфера.'))),
        h('div.buttons', {}, ...pick(false, tr('Выбрать файлы'), 'copy'), ...pick(true, tr('Выбрать папку'), 'folder')))
    const head = h('div.row.upload-head', {hidden: true}, total, clear)
    const element = h('section.upload', {}, zone, head, note, list)

    const draw = r => {
        const at = r.path.lastIndexOf('/') + 1
        const v = r.v
        r.el.className = `upload-row ${r.state}`
        r.bar ??= h('span.upload-bar')
        r.said = h('span.text-muted.upload-said', {}, r.state === 'failed' ? r.error : r.state === 'wait' ? tr('ждёт') : r.state === 'sending' ? '' : v?.asset && v.mine === false ? tr('файл игры') : size(r.size))
        r.el.replaceChildren(...[
            h('span.upload-pic', {}, v?.image ? h('img', {src: v.url, alt: ''}) : icon(/\.(mdx|mdl)$/i.test(r.path) ? 'model' : /\.(blp|tga|dds|png|jpe?g|gif|webp)$/i.test(r.path) ? 'image' : /\.w3[xm]$/i.test(r.path) ? 'map' : 'copy')),
            h('span.upload-name', {title: r.path}, at ? h('span.text-muted', {}, r.path.slice(0, at)) : null, r.path.slice(at)),
            r.said,
            r.state === 'failed' && r.file ? h('button.icon-button.small', {type: 'button', 'aria-label': tr('Повторить'), 'data-tip': tr('Повторить'), onclick: () => retry(r)}, icon('undo')) : null,
            r.state === 'sending' ? null : h('button.icon-button.small', {type: 'button', 'aria-label': tr('Убрать из поста'), 'data-tip': tr('Убрать из поста'), onclick: () => {
                rows.splice(rows.indexOf(r), 1)
                r.el.remove()
                counted()
                o.onChange({removed: r.v?.id})
            }}, icon('close')),
            r.state === 'sending' ? r.bar : null].filter(Boolean))
    }
    const counted = () => {
        const done = rows.filter(r => r.state === 'done')
        const failed = rows.filter(r => r.state === 'failed').length
        head.hidden = rows.length < 2 && !failed
        total.textContent = [tr('Файлов: {n} из {all}', {n: done.length, all: rows.length}), size(rows.reduce((n, r) => n + r.size, 0)), failed ? tr('не загружено: {n}', {n: failed}) : ''].filter(Boolean).join(' · ')
        clear.hidden = !failed
    }

    let running = null
    const run = async () => {
        // The limits once for them all; what a file takes of the user's
        // room the server says (the site may have it: then nothing).
        const {limits} = await api('files')
        const came = []
        const one = async () => {
            for (;;) {
                const r = rows.find(r => r.state === 'wait')
                if (!r) return
                r.state = 'sending'
                r.bar = null
                draw(r)
                try {
                    const image = /^image\/(png|jpeg|gif|webp)$/.test(r.file.type)
                    const max = image ? limits.image : limits.file
                    if (r.size > max) throw new Error(tr(image ? 'картинка — до {max}' : 'файл — до {max}', {max: size(max)}))
                    r.v = await send(r.file, r.path.split('/').pop(), k => { r.bar.style.width = `${k * 100}%` })
                    r.state = 'done'
                    came.push(r)
                } catch (e) {
                    r.state = 'failed'
                    r.error = e.message
                }
                // (Taken off the list meanwhile: not the post's.)
                if (rows.includes(r)) draw(r)
                counted()
            }
        }
        await Promise.all(Array.from({length: AT_ONCE}, one))
        // Models first (a post's picture is its first file's), then as they lie.
        const model = r => /\.(mdx|mdl)$/i.test(r.path) && !/_portrait\.\w+$/i.test(r.path)
        const mine = came.filter(r => rows.includes(r)).sort((a, b) => model(b) - model(a) || rows.indexOf(a) - rows.indexOf(b)).filter(r => !r.v.asset || r.v.mine)
        o.onChange({added: mine.map(r => r.v.id)})
    }
    const start = () => {
        if (running || !rows.some(r => r.state === 'wait')) return
        o.onBusy?.(true)
        running = loading(run()).catch(e => {
            for (const r of rows.filter(r => r.state === 'wait')) {
                Object.assign(r, {state: 'failed', error: e.message})
                draw(r)
            }
            counted()
        }).finally(() => {
            running = null
            // Added while the last ones went.
            if (rows.some(r => r.state === 'wait')) start()
            else o.onBusy?.(false)
        })
    }
    const retry = one => {
        for (const r of one ? [one] : rows.filter(r => r.state === 'failed' && r.file)) {
            r.state = 'wait'
            draw(r)
        }
        counted()
        start()
    }
    /** `found` (`{file, path}`s) put in the list and sent; one there already (its path and size) once. */
    const add = found => {
        const good = found.filter(f => !junk(f.path))
        note.textContent = found.length > good.length ? tr('Служебные файлы пропущены: {n}', {n: found.length - good.length}) : ''
        for (const {file, path} of good.sort((a, b) => a.path.localeCompare(b.path))) {
            if (rows.some(r => r.path === path && r.size === file.size && r.state !== 'failed')) continue
            const r = {path, size: file.size, file, state: 'wait', el: h('li')}
            rows.push(r)
            list.append(r.el)
            draw(r)
        }
        counted()
        start()
    }
    return {
        element,
        add,
        /** Files the post has already (an edit's, a draft's), as the site says them. */
        kept: files => {
            for (const v of files) {
                const r = {path: v.name, size: v.size, v, state: 'done', el: h('li')}
                rows.push(r)
                list.append(r.el)
                draw(r)
            }
            counted()
        },
        /** The files called `name` (whatever their folder) taken off the list: their ids. */
        drop: name => {
            const gone = rows.filter(r => r.path.split('/').pop().toLowerCase() === name)
            for (const r of gone) {
                rows.splice(rows.indexOf(r), 1)
                r.el.remove()
            }
            counted()
            return gone.map(r => r.v?.id).filter(Boolean)
        },
        /** Every file that's there: `{id, path, mine}`. */
        files: () => rows.filter(r => r.state === 'done').map(r => ({id: r.v.id, path: r.path, mine: r.v.mine !== false})),
    }
}
