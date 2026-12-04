/**
 * Formulas: a part of LaTeX's math read into MathML (the browser draws
 * it: no library, no fonts of ours). No DOM here: a tree of
 * `{tag, attrs?, children}` and `{text}`, md-dom.mjs makes the elements.
 *
 * What's read: numbers, letters (each a variable), operators; `{…}`
 * groups; `x^2`, `x_i`, `x_i^2`; `\frac{a}{b}`, `\sqrt{x}`,
 * `\sqrt[n]{x}`; `\text{…}`, `\mathrm{…}`, `\operatorname{…}`; `\left(`
 * … `\right)`; Greek letters (`\alpha` … `\Omega`), the usual symbols
 * (`\cdot`, `\times`, `\le`, `\ne`, `\infty`, `\to`, `\sum`, `\int` …),
 * functions (`\sin`, `\log`, `\max` …), spaces (`\,`, `\;`, `\quad`).
 * A command not known is shown as written, marked (`mtext.unknown`).
 */

const GREEK = 'alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega'.split(' ')
const GREEK_UPPER = {Gamma: 'Γ', Delta: 'Δ', Theta: 'Θ', Lambda: 'Λ', Xi: 'Ξ', Pi: 'Π', Sigma: 'Σ', Upsilon: 'Υ', Phi: 'Φ', Psi: 'Ψ', Omega: 'Ω'}
const LETTERS = {
    ...Object.fromEntries(GREEK.map((g, i) => [g, String.fromCodePoint(0x3b1 + i + (i >= 17 ? 1 : 0))])),
    varepsilon: 'ε', vartheta: 'ϑ', varphi: 'φ', varrho: 'ϱ', varsigma: 'ς', phi: 'ϕ', epsilon: 'ϵ',
    ...GREEK_UPPER,
    ell: 'ℓ', hbar: 'ℏ', infty: '∞', emptyset: '∅', nabla: '∇', partial: '∂',
}
const SYMBOLS = {
    cdot: '·', times: '×', div: '÷', pm: '±', mp: '∓', ast: '∗', circ: '∘', bullet: '•',
    le: '≤', leq: '≤', ge: '≥', geq: '≥', ne: '≠', neq: '≠', approx: '≈', equiv: '≡', sim: '∼', simeq: '≃', propto: '∝',
    ll: '≪', gg: '≫', in: '∈', notin: '∉', ni: '∋', subset: '⊂', supset: '⊃', subseteq: '⊆', supseteq: '⊇',
    cup: '∪', cap: '∩', setminus: '∖', land: '∧', lor: '∨', lnot: '¬', neg: '¬', forall: '∀', exists: '∃',
    to: '→', rightarrow: '→', leftarrow: '←', leftrightarrow: '↔', Rightarrow: '⇒', Leftarrow: '⇐', Leftrightarrow: '⇔', iff: '⇔', implies: '⇒', mapsto: '↦',
    sum: '∑', prod: '∏', int: '∫', oint: '∮', lim: 'lim',
    ldots: '…', cdots: '⋯', dots: '…', vdots: '⋮', ddots: '⋱',
    langle: '⟨', rangle: '⟩', lfloor: '⌊', rfloor: '⌋', lceil: '⌈', rceil: '⌉', vert: '|', Vert: '‖', mid: '∣',
    deg: '°', prime: '′', angle: '∠', perp: '⊥', parallel: '∥',
    '{': '{', '}': '}', '%': '%', '$': '$', '#': '#', '&': '&', '_': '_', '|': '‖',
}
const FUNCTIONS = 'sin cos tan cot sec csc arcsin arccos arctan sinh cosh tanh log ln lg exp min max sup inf det gcd mod arg dim ker'.split(' ')
const SPACES = {',': '0.17em', ':': '0.22em', ';': '0.28em', ' ': '0.25em', quad: '1em', qquad: '2em', '!': '0'}
// A big operator's limits above and below it (in a block).
const LIMITS = new Set(['sum', 'prod', 'lim', 'max', 'min', 'sup', 'inf'])

const node = (tag, children = [], attrs) => attrs ? {tag, attrs, children} : {tag, children}
const leaf = (tag, text, attrs) => node(tag, [{text}], attrs)

/**
 * `src` (TeX, without its `$`) as MathML's tree: a `<math>`, `display`
 * a block's.
 */
export function tex(src, display = false) {
    let i = 0
    const peek = () => src[i]
    const space = () => {
        while (i < src.length && /\s/.test(src[i])) i++
    }
    const command = () => {
        // At `\`: its name (letters, or one other character).
        i++
        if (/[a-zA-Z]/.test(src[i] ?? '')) {
            const s = i
            while (/[a-zA-Z]/.test(src[i] ?? '')) i++
            return src.slice(s, i)
        }
        return src[i++] ?? ''
    }
    /** A `{…}` group's raw text (`\text`'s). */
    const raw = () => {
        space()
        if (peek() !== '{') return src[i++] ?? ''
        let depth = 0
        const s = i + 1
        for (; i < src.length; i++) {
            if (src[i] === '\\') {
                i++
                continue
            }
            if (src[i] === '{') depth++
            if (src[i] === '}' && --depth === 0) return src.slice(s, i++)
        }
        return src.slice(s)
    }
    /** One argument: a group, or one atom. */
    const argument = () => {
        space()
        if (peek() === '{') {
            i++
            const r = row('}')
            i++
            return r
        }
        return atom() ?? node('mrow')
    }
    /** An atom (a base, before its scripts); null at a group's end. */
    const atom = () => {
        space()
        const c = peek()
        if (c === undefined || c === '}' || c === '&') return null
        if (c === '{') {
            i++
            const r = row('}')
            i++
            return r
        }
        if (/[0-9.]/.test(c)) {
            const s = i
            while (/[0-9]/.test(src[i] ?? '') || (src[i] === '.' && /[0-9]/.test(src[i + 1] ?? ''))) i++
            if (i === s) i++
            return leaf('mn', src.slice(s, i))
        }
        if (c === '\\') {
            const at = i
            const name = command()
            if (name === 'right') {
                i = at
                return null
            }
            if (name === 'frac' || name === 'dfrac' || name === 'tfrac') return node('mfrac', [argument(), argument()])
            if (name === 'sqrt') {
                space()
                if (peek() === '[') {
                    i++
                    const n = row(']')
                    i++
                    const x = argument()
                    return node('mroot', [x, n])
                }
                return node('msqrt', [argument()])
            }
            if (name === 'text' || name === 'textrm' || name === 'mbox') return leaf('mtext', raw())
            if (name === 'mathrm' || name === 'operatorname') return leaf('mi', raw(), {mathvariant: 'normal'})
            if (name === 'mathbf') return node('mrow', [argument()], {mathvariant: 'bold'})
            if (name === 'left') {
                space()
                const open = src[i] === '\\' ? (SYMBOLS[command()] ?? '') : src[i++] ?? ''
                const inner = row('\\right')
                let close = ''
                if (src.startsWith('\\right', i)) {
                    i += 6
                    space()
                    close = src[i] === '\\' ? (SYMBOLS[command()] ?? '') : src[i++] ?? ''
                }
                const fence = f => f && f !== '.' ? [leaf('mo', f, {fence: 'true', stretchy: 'true'})] : []
                return node('mrow', [...fence(open), inner, ...fence(close)])
            }
            if (name in SPACES) return node('mspace', [], {width: SPACES[name]})
            if (name === '\\') return node('mspace', [], {linebreak: 'newline'})
            // Upper-case Greek upright, as TeX sets it.
            if (name in LETTERS) return leaf('mi', LETTERS[name], name in GREEK_UPPER ? {mathvariant: 'normal'} : undefined)
            if (FUNCTIONS.includes(name)) return leaf('mi', name, {mathvariant: 'normal'})
            if (name in SYMBOLS) return leaf('mo', SYMBOLS[name], LIMITS.has(name) ? {movablelimits: 'true'} : undefined)
            return leaf('mtext', `\\${name}`, {class: 'unknown'})
        }
        i++
        if (/\p{L}/u.test(c)) return leaf('mi', c)
        if (c === "'") return leaf('mo', '′')
        if (c === '*') return leaf('mo', '∗')
        if (c === '-') return leaf('mo', '−')
        return leaf('mo', c)
    }
    /** Atoms with their scripts, till `end` (`}`, `]`, `\right`) or the text's end. */
    const row = end => {
        const items = []
        for (;;) {
            space()
            if (i >= src.length || src.startsWith(end, i)) break
            let base = atom()
            if (!base) {
                if (src.startsWith(end, i) || i >= src.length) break
                // A stray `}` or `&`: skipped.
                i++
                continue
            }
            let sub = null
            let sup = null
            for (;;) {
                space()
                if (peek() === '_' && !sub) {
                    i++
                    sub = argument()
                } else if (peek() === '^' && !sup) {
                    i++
                    sup = argument()
                } else break
            }
            const limits = display && base.attrs?.movablelimits
            if (sub && sup) base = node(limits ? 'munderover' : 'msubsup', [base, sub, sup])
            else if (sub) base = node(limits ? 'munder' : 'msub', [base, sub])
            else if (sup) base = node(limits ? 'mover' : 'msup', [base, sup])
            items.push(base)
        }
        return node('mrow', items)
    }
    const body = row('\0')
    return node('math', [body], display ? {display: 'block'} : undefined)
}
