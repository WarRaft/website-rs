'use strict'

/**
 * The map's light, as the editor's process baked it (`editor/src/light.rs`):
 * the ground's and the things' through the day (the sun's direction, its
 * colour, the ambient light, every half an hour from midnight), the
 * shadows (`war3map.shd`), the fog (the map's options). The page picks
 * the time (noon, or the day going round as the game's, eight minutes a
 * day) and gives every shader the same few uniforms (`GLSL`).
 *
 * The lights of the models placed (torches, lamps: `mdx_rs::view::lights`)
 * light what's around them as the game does (Game.dll 1.26a `Lights_Near`
 * 0x6F7B5F20): the ground's split into squares of 1024, each lit by the
 * strongest at its middle, eight with the sun; every light weakens by
 * `1 / (1 + 0.0005 d^2)`, its model's attenuation not read. The game
 * works them out at the corners of triangles, this at every pixel.
 */
const EditorLight = (() => {
    /** The most lamps a square's lit by: the game's eight lights, the sun one. */
    const LAMPS = 7
    /** How a lamp's light weakens with the distance squared. */
    const FADE = 0.0005
    /** A square's side, the game's units. */
    const SQUARE = 1024
    /** `lights::LIGHT_FRAME`. */
    const LIGHT_FRAME = 11
    /** What the terrain's and the things' shaders put in: light, fog. */
    const GLSL = `
uniform bool u_daylight;
uniform vec3 u_sun;
uniform vec3 u_diffuse;
uniform vec3 u_ambient;
uniform bool u_fog;
uniform float u_fogStart;
uniform float u_fogEnd;
uniform vec3 u_fogColor;
// The models' lights: a row a light (its place, its colour, its ambient
// colour); a square's, two texels: which light their rows, the strongest
// first, -1 no more.
uniform bool u_lamps;
uniform highp sampler2D u_lampList;
uniform highp sampler2D u_lampSquares;
// Where the view's origin is in the game's units, the first square.
uniform vec4 u_lampFrom;
// What they give a surface at \`at\` of normal n, by the square \`home\` is in.
vec3 lamps(vec3 n, vec3 at, vec2 home) {
    if (!u_lamps) return vec3(0.0);
    ivec2 size = textureSize(u_lampSquares, 0) / ivec2(2, 1);
    ivec2 square = clamp(ivec2(floor((u_lampFrom.xy + home * 128.0 + 512.0) / 1024.0) - u_lampFrom.zw), ivec2(0), size - 1);
    vec4 first = texelFetch(u_lampSquares, ivec2(square.x * 2, square.y), 0);
    vec4 then = texelFetch(u_lampSquares, ivec2(square.x * 2 + 1, square.y), 0);
    vec3 sum = vec3(0.0);
    for (int i = 0; i < ${LAMPS}; i++) {
        int row = int(i < 4 ? first[i] : then[i - 4]);
        if (row < 0) break;
        vec3 to = (texelFetch(u_lampList, ivec2(0, row), 0).xyz - at) * 128.0;
        float far = dot(to, to);
        vec3 light = texelFetch(u_lampList, ivec2(1, row), 0).rgb * max(dot(n, to * inversesqrt(max(far, 1e-6))), 0.0);
        sum += (light + texelFetch(u_lampList, ivec2(2, row), 0).rgb) / (1.0 + ${FADE} * far);
    }
    return sum;
}
// A normal made 1 long. One of zeros (some models have them) stays zeros, lit
// by the ambient alone, as in the game: normalize() of it is no number, the
// surface black.
vec3 unit(vec3 n) {
    float d = dot(n, n);
    return d > 1e-12 ? n * inversesqrt(d) : vec3(0.0);
}
// The light on a surface at \`at\` (the view's units) of normal n, of what
// stands at \`home\`: the ambient, the sun's, the lamps'; without a day and
// night model, the view's own light (own) for the first two.
vec3 lit(vec3 c, vec3 n, float own, vec3 at, vec2 home) {
    n = unit(n);
    if (!u_daylight) return c * (own + lamps(n, at, home));
    // No more than 1, as Direct3D's fixed lighting keeps it.
    return c * min(u_ambient + u_diffuse * max(dot(-u_sun, n), 0.0) + lamps(n, at, home), 1.0);
}
// The fog at a distance (the game's units) from the camera.
vec3 fogged(vec3 c, float dist) {
    if (!u_fog || u_fogEnd <= u_fogStart) return c;
    return mix(c, u_fogColor, clamp((dist - u_fogStart) / (u_fogEnd - u_fogStart), 0.0, 1.0));
}
`
    /** `light::SAMPLE`, `light::SAMPLES`. */
    const SAMPLE = 10
    const SAMPLES = 48
    /** Seconds a day in the game. */
    const DAY = 480
    /** The uniforms `GLSL` has, for `apply`. */
    const UNIFORMS = ['u_daylight', 'u_sun', 'u_diffuse', 'u_ambient', 'u_fog', 'u_fogStart', 'u_fogEnd', 'u_fogColor', 'u_lamps', 'u_lampList', 'u_lampSquares', 'u_lampFrom']

    /** Vector `v` turned as a thing is: about x by `tilt[1]`, y by `tilt[0]`, z by `angle` (objects.js' `placeTurn`). */
    function turned([x, y, z], angle, tilt) {
        const [cx, sx, cy, sy, cz, sz] = [Math.cos(tilt[1]), Math.sin(tilt[1]), Math.cos(tilt[0]), Math.sin(tilt[0]), Math.cos(angle), Math.sin(angle)]
        ;[y, z] = [cx * y - sx * z, sx * y + cx * z]
        ;[x, z] = [cy * x + sy * z, cy * z - sy * x]
        return [cz * x - sz * y, sz * x + cz * y, z]
    }

    /** The lights of the models placed, and which of them light each square. */
    class Lamps {
        /** @param {WebGL2RenderingContext} gl */
        constructor(gl) {
            this.gl = gl
            const texture = () => {
                const t = gl.createTexture()
                gl.bindTexture(gl.TEXTURE_2D, t)
                for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST)
                return t
            }
            this.list = texture()
            this.squares = texture()
            this.lamps = []
            this.from = [0, 0, 0, 0]
        }

        /**
         * Those of `models` (each its `lights`) standing as `instances`
         * has them (a list a model, `stride` floats each), over `ground`
         * (its width, height, offset; `heightAt(x, y)`).
         */
        set(models, instances, stride, ground, heightAt) {
            const gl = this.gl
            this.lamps = []
            models.forEach((m, i) => {
                const data = instances[i]
                if (!m.lights?.length || !data) return
                for (const l of m.lights) {
                    // As strong as it gets: which light a square doesn't change as they flicker.
                    let [own, ambient] = [0, 0]
                    for (let f = 0; f < l.frames.length; f += LIGHT_FRAME) {
                        own = Math.max(own, l.frames[f + 9])
                        ambient = Math.max(ambient, l.frames[f + 10])
                    }
                    if (own <= 0 && ambient <= 0) continue
                    for (let at = 0; at < data.length; at += stride) this.lamps.push({light: l, data, at, own, ambient})
                }
            })
            this.moving = this.lamps.some(l => l.light.frames.length > LIGHT_FRAME)
            this.values = new Float32Array(Math.max(this.lamps.length, 1) * 12)
            this.drawnAt = null
            if (!this.lamps.length) return
            this.work(0)
            const [ox, oy] = ground.offset
            const square = v => Math.floor((v + SQUARE / 2) / SQUARE)
            const [x0, y0] = [square(ox), square(oy)]
            const w = square(ox + (ground.width - 1) * 128) - x0 + 1
            const h = square(oy + (ground.height - 1) * 128) - y0 + 1
            this.from = [ox, oy, x0, y0]
            const picked = new Float32Array(w * h * 8).fill(-1)
            const best = new Float64Array(LAMPS)
            for (let y = 0; y < h; y++) {
                for (let x = 0; x < w; x++) {
                    const [mx, my] = [((x + x0) * SQUARE - ox) / 128, ((y + y0) * SQUARE - oy) / 128]
                    const mz = heightAt(mx, my)
                    const row = (y * w + x) * 8
                    let n = 0
                    for (let i = 0; i < this.lamps.length; i++) {
                        const [dx, dy, dz] = [this.values[i * 12] - mx, this.values[i * 12 + 1] - my, this.values[i * 12 + 2] - mz]
                        const strength = this.lamps[i].own / (1 + FADE * 128 * 128 * (dx * dx + dy * dy + dz * dz)) + this.lamps[i].ambient
                        if (n === LAMPS && strength <= best[n - 1]) continue
                        let k = n < LAMPS ? n++ : n - 1
                        for (; k > 0 && best[k - 1] < strength; k--) {
                            best[k] = best[k - 1]
                            picked[row + k] = picked[row + k - 1]
                        }
                        best[k] = strength
                        picked[row + k] = i
                    }
                }
            }
            gl.bindTexture(gl.TEXTURE_2D, this.squares)
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, w * 2, h, 0, gl.RGBA, gl.FLOAT, picked)
        }

        /** Each one's place and colours at `time` (seconds) in `values`. */
        work(time) {
            this.lamps.forEach(({light, data, at}, i) => {
                const frames = light.frames.length / LIGHT_FRAME
                // As its model's bones (objects.js): its own place in the loop.
                const x = frames > 1 ? (time * light.fps + data[at + 18] * frames) % frames : 0
                const [a, t] = [Math.floor(x) % frames, x % 1]
                const b = (a + 1) % frames
                const v = k => light.frames[a * LIGHT_FRAME + k] * (1 - t) + light.frames[b * LIGHT_FRAME + k] * t
                const p = turned([v(0), v(1), v(2)], data[at + 3], [data[at + 16], data[at + 17]]).map((c, k) => c * data[at + 4 + k])
                this.values.set([data[at] + p[0], data[at + 1] + p[1], data[at + 2] + p[2], 0, v(3), v(4), v(5), 0, v(6), v(7), v(8), 0], i * 12)
            })
        }

        /** The light of each at `time`, for what's drawn next. */
        update(time) {
            if (!this.lamps.length || (this.drawnAt !== null && (!this.moving || this.drawnAt === time))) return
            const gl = this.gl
            this.drawnAt = time
            this.work(time)
            gl.bindTexture(gl.TEXTURE_2D, this.list)
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 3, this.lamps.length, 0, gl.RGBA, gl.FLOAT, this.values)
        }
    }

    class Light {
        constructor() {
            this.terrain = new Float32Array(0)
            this.units = new Float32Array(0)
            this.fog = null
            this.hours = 12
            /** When the day started going round from `hours` (seconds). */
            this.from = 0
            /** Whether it was going round at the last `now`. */
            this.cycling = false
            this.showFog = false
            /** The models' lights (`Lamps`), or null. */
            this.lamps = null
            this.showLamps = true
        }

        set(msg) {
            this.terrain = msg.terrain
            this.units = msg.units
            this.fog = msg.fog
        }

        /**
         * The hours of the day now: `hours`, or going round from `hours`
         * since it started to (or was last set); stopped, it stays where
         * it went round to.
         */
        now(time, cycle) {
            if (cycle !== this.cycling) {
                if (cycle) this.from = time
                else this.hours = (this.hours + (time - this.from) / DAY * 24) % 24
                this.cycling = cycle
            }
            return cycle ? (this.hours + (time - this.from) / DAY * 24) % 24 : this.hours
        }

        /** The time of day set to `hours` at `time`: going round, from there. */
        setHours(hours, time) {
            this.hours = hours
            this.from = time
        }

        /** The light of `samples` at `hours`, between the half hours. */
        at(samples, hours) {
            if (!samples.length) return null
            const x = hours / 24 * SAMPLES
            const i = Math.floor(x) % SAMPLES
            const j = (i + 1) % SAMPLES
            const t = x - Math.floor(x)
            const v = k => samples[i * SAMPLE + k] * (1 - t) + samples[j * SAMPLE + k] * t
            return {sun: [v(0), v(1), v(2)], diffuse: [v(3), v(4), v(5)], ambient: [v(6), v(7), v(8)]}
        }

        /**
         * Gives program `u` (its uniforms by name) the light of
         * `which` ('terrain' or 'units') at `hours`, and the fog.
         */
        apply(gl, u, which, hours) {
            const l = this.at(which === 'units' ? this.units : this.terrain, hours)
            gl.uniform1i(u.u_daylight, l ? 1 : 0)
            if (l) {
                gl.uniform3fv(u.u_sun, l.sun)
                gl.uniform3fv(u.u_diffuse, l.diffuse)
                gl.uniform3fv(u.u_ambient, l.ambient)
            }
            const lamps = this.showLamps && this.lamps?.lamps.length ? this.lamps : null
            gl.uniform1i(u.u_lamps, lamps ? 1 : 0)
            gl.uniform1i(u.u_lampList, 10)
            gl.uniform1i(u.u_lampSquares, 11)
            if (lamps) {
                gl.activeTexture(gl.TEXTURE10)
                gl.bindTexture(gl.TEXTURE_2D, lamps.list)
                gl.activeTexture(gl.TEXTURE11)
                gl.bindTexture(gl.TEXTURE_2D, lamps.squares)
                gl.uniform4fv(u.u_lampFrom, lamps.from)
            }
            const fog = this.showFog && this.fog
            gl.uniform1i(u.u_fog, fog ? 1 : 0)
            if (fog) {
                gl.uniform1f(u.u_fogStart, fog.start)
                gl.uniform1f(u.u_fogEnd, fog.end)
                gl.uniform3fv(u.u_fogColor, fog.color.slice(0, 3).map(v => v / 255))
            }
        }
    }

    return {Light, Lamps, GLSL, UNIFORMS, turned}
})()
