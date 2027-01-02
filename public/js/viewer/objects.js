'use strict'

/**
 * Draws what the map places, as the editor's process sent it (see
 * `editor/src/placed.rs`): each model's geosets, instanced at every place
 * it stands (moved, turned, scaled, tinted, in its player's colour), each
 * geoset's material's layers in order, as the game blends them (filter
 * modes: 0 opaque, 1 cut out at alpha 0.75, 2 blended, 3 added, 4 added
 * by alpha, 5 and 6 multiplied). Opaque layers first, the others after
 * with the depth kept. What's picked (`select`) is drawn lighter. A model
 * that moves (its Stand, baked by the editor: `anim::Baked`) has its
 * vertices moved on the GPU by its bones' matrices, a texture of them,
 * each one at its own place in the loop, between the two frames baked
 * about the time (smooth whatever the frames a second); a bone under a billboarded node
 * turned here to face the camera (or about one of its axes) about where
 * the node is.
 */
const EditorObjects = (() => {
    const VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_uv;
layout(location = 3) in vec4 a_place;
layout(location = 4) in vec3 a_scale;
layout(location = 5) in vec3 a_tint;
layout(location = 6) in vec3 a_team;
layout(location = 7) in vec4 a_bones;
layout(location = 8) in vec4 a_weights;
// Reforged's tangents (the fourth the bitangent's sign); (0, 0, 0, 1)
// without them.
layout(location = 9) in vec4 a_tangent;
// 1: one of the things picked together (the instance's last float, the page's).
layout(location = 10) in float a_picked;
layout(location = 11) in vec3 a_tilt;
uniform mat4 u_mvp;
uniform int u_selected;
// The model's animation: its bones' matrices, a row of four texels a
// bone (three of the matrix, then its billboard and where it's
// anchored), a row of the texture a frame (anim::Baked).
uniform bool u_animated;
uniform bool u_skinned;
// This geoset's colour and alpha in the row (anim::Baked), or -1.
uniform int u_geoset;
// The layer's texture animation's first texel (two a frame), or -1.
uniform int u_texanim;
uniform bool u_still;
// An animation played once: its last frame not blended into its first.
uniform bool u_once;
uniform highp sampler2D u_matrices;
uniform float u_time;
uniform float u_fps;
uniform int u_frames;
// The camera's right, up and forward (the world's), for billboards.
uniform vec3 u_camRight;
uniform vec3 u_camUp;
uniform vec3 u_camForward;
// The thing's turn: about z by its angle, then y, then x (the game's
// pitch and roll: placed::turn), Rz * Ry * Rx.
mat3 placeTurn() {
    float cz = cos(a_place.w), sz = sin(a_place.w);
    float cy = cos(a_tilt.x), sy = sin(a_tilt.x);
    float cx = cos(a_tilt.y), sx = sin(a_tilt.y);
    mat3 rz = mat3(cz, sz, 0.0, -sz, cz, 0.0, 0.0, 0.0, 1.0);
    mat3 ry = mat3(cy, 0.0, -sy, 0.0, 1.0, 0.0, sy, 0.0, cy);
    mat3 rx = mat3(1.0, 0.0, 0.0, 0.0, cx, sx, 0.0, -sx, cx);
    return rz * ry * rx;
}
vec3 unturn(vec3 v) {
    return transpose(placeTurn()) * v;
}
// A billboard's turn in the model (the thing's own turn taken back):
// its x toward the camera, y to the camera's right, z up; or about its
// x, y or z alone (2, 3, 4).
mat3 facing(int kind) {
    vec3 toward = -unturn(u_camForward);
    vec3 right = unturn(u_camRight);
    vec3 up = unturn(u_camUp);
    vec3 x = toward, y = right, z = up;
    if (kind == 2) {
        x = vec3(1.0, 0.0, 0.0);
        y = normalize(right - x * dot(right, x));
        z = cross(x, y);
    } else if (kind == 3) {
        y = vec3(0.0, 1.0, 0.0);
        x = normalize(toward - y * dot(toward, y) + vec3(1e-5, 0.0, 0.0));
        z = cross(x, y);
    } else if (kind == 4) {
        z = vec3(0.0, 0.0, 1.0);
        x = normalize(vec3(toward.xy, 0.0) + vec3(1e-5, 0.0, 0.0));
        y = cross(z, x);
    }
    return mat3(x, y, z);
}
// Frame x (frames since the start, any sign) of a loop of n, in whole
// numbers: a float mod can round to n itself, past the texture's last
// row (its texels 0: the model gone for a frame).
int loopFrame(float x, int n) {
    int f = int(floor(x));
    if (f < 0) f += n * ((-f) / n + 1);
    return min(f % n, n - 1);
}
vec3 skinned(vec4 v, int frame) {
    vec3 sum = vec3(0.0);
    for (int k = 0; k < 4; k++) {
        float w = a_weights[k];
        if (w <= 0.0) continue;
        int b = int(a_bones[k]) * 4;
        vec4 r0 = texelFetch(u_matrices, ivec2(b, frame), 0);
        vec4 r1 = texelFetch(u_matrices, ivec2(b + 1, frame), 0);
        vec4 r2 = texelFetch(u_matrices, ivec2(b + 2, frame), 0);
        vec4 anchor = texelFetch(u_matrices, ivec2(b + 3, frame), 0);
        vec3 x = vec3(dot(r0, v), dot(r1, v), dot(r2, v));
        int kind = int(anchor.x + 0.5);
        if (kind > 0) x = facing(kind) * x + anchor.yzw * v.w;
        sum += w * x;
    }
    return sum;
}
out vec2 v_uv;
out vec3 v_normal;
out vec4 v_tangent;
out vec3 v_tint;
out vec3 v_team;
out float v_selected;
out float v_dist;
out vec4 v_geoset;
out vec3 v_view;
out vec3 v_at;
flat out vec2 v_home;
uniform vec3 u_eye;
void main() {
    vec3 pos = a_pos;
    vec3 normal = a_normal;
    vec3 tangent = a_tangent.xyz;
    v_geoset = vec4(1.0);
    vec2 uvAnimated = a_uv;
    if (u_animated) {
        // Each one at its own place in the loop (its instance's: the editor
        // works the same pose out when it's clicked, placed::Posed).
        float phase = a_tilt.z * float(u_frames);
        // Between two frames baked, as far on as the time is: smooth
        // whatever the frames a second.
        float at = u_time * u_fps + phase;
        int frame = u_still ? 0 : loopFrame(at, u_frames);
        int next = u_still || u_frames < 2 ? frame : u_once ? min(frame + 1, u_frames - 1) : (frame + 1) % u_frames;
        float t = u_still ? 0.0 : fract(at);
        if (u_skinned) {
            pos = mix(skinned(vec4(a_pos, 1.0), frame), skinned(vec4(a_pos, 1.0), next), t);
            normal = mix(skinned(vec4(a_normal, 0.0), frame), skinned(vec4(a_normal, 0.0), next), t);
            tangent = mix(skinned(vec4(a_tangent.xyz, 0.0), frame), skinned(vec4(a_tangent.xyz, 0.0), next), t);
        }
        if (u_geoset >= 0) v_geoset = mix(texelFetch(u_matrices, ivec2(u_geoset, frame), 0), texelFetch(u_matrices, ivec2(u_geoset, next), 0), t);
        if (u_texanim >= 0) {
            // The texture animation's: uv' = R(S uv) + T.
            vec4 ta = mix(texelFetch(u_matrices, ivec2(u_texanim, frame), 0), texelFetch(u_matrices, ivec2(u_texanim, next), 0), t);
            vec4 sc = mix(texelFetch(u_matrices, ivec2(u_texanim + 1, frame), 0), texelFetch(u_matrices, ivec2(u_texanim + 1, next), 0), t);
            vec2 q = a_uv * sc.xy;
            float ca = cos(ta.z), sa = sin(ta.z);
            uvAnimated = vec2(q.x * ca - q.y * sa, q.x * sa + q.y * ca) + ta.xy;
            // The layer's own alpha, when it changes (view.anim.rs, Baked).
            v_geoset.a *= 1.0 - sc.z;
        }
    }
    // Turned, then scaled along the map's axes, as the game (tried in it:
    // a table at 45 degrees with a scale of 3, 1 is skewed).
    mat3 turn = placeTurn();
    vec3 p = turn * pos * a_scale + a_place.xyz;
    // (By the scale's cofactors: its inverse with no division, 128 the cells'.)
    v_normal = turn * normal * a_scale.yzx * a_scale.zxy * 16384.0 * sign(a_scale.x * a_scale.y * a_scale.z);
    v_tangent = vec4(turn * tangent.xyz, a_tangent.w);
    v_uv = uvAnimated;
    v_tint = a_tint;
    v_team = a_team;
    v_selected = gl_InstanceID == u_selected || a_picked > 0.5 ? 1.0 : 0.0;
    v_dist = distance(p, u_eye) * 128.0;
    v_view = u_eye - p;
    v_at = p;
    v_home = a_place.xy;
    gl_Position = u_mvp * vec4(p, 1.0);
}`

    const FS = `#version 300 es
precision highp float;
uniform sampler2D u_texture;
uniform int u_source;
uniform float u_alpha;
uniform vec3 u_colour;
uniform bool u_cutout;
// The layer's filter mode.
uniform int u_filter;
uniform bool u_unshaded;
uniform bool u_helper;
uniform vec3 u_light;
// The light goes with the camera (see headlight).
uniform bool u_headlight;
// Reforged's HD layer: its normal map (x, y), ORM (occlusion, roughness,
// metalness; its alpha where team colour goes), emissive, reflections
// (units 2, 3, 4, 5).
uniform bool u_hd;
uniform sampler2D u_normalMap;
uniform sampler2D u_orm;
uniform sampler2D u_emissive;
uniform sampler2D u_reflections;
uniform vec2 u_viewport;
in vec3 v_view;
in vec3 v_at;
flat in vec2 v_home;
${EditorLight.GLSL}
in float v_dist;
in vec2 v_uv;
in vec3 v_normal;
in vec4 v_tangent;
in vec3 v_tint;
in vec3 v_team;
in float v_selected;
in vec4 v_geoset;
out vec4 color;
void main() {
    // Hidden as its animation says at this frame.
    if (v_geoset.a <= 0.001) discard;
    color = u_source == 1 ? vec4(v_team, 1.0) : texture(u_texture, v_uv);
    // Team glow: TeamGlow00's (red's) shape, in the player's colour.
    if (u_source == 2) color = vec4(v_team * max(color.r, max(color.g, color.b)), color.a);
    color.rgb *= v_tint * v_geoset.rgb * u_colour;
    color.a *= u_alpha * v_geoset.a;
    if (u_cutout && color.a < 0.75) discard;
    // Opaque layers (None, Transparent past its test) as the game: the
    // texture's alpha isn't theirs (a JPEG BLP's near 0 would else show
    // through the page, premultiplied: white); only the layer's and the
    // frame's (a fade).
    if (u_filter <= 1) color.a = u_alpha * v_geoset.a;
    // How much of what's behind this changes (placed::texel_seen): a glow's
    // black corners are there but not seen, so not highlighted.
    float seen = 1.0;
    if (u_filter == 3 || u_filter == 4) seen = max(color.r, max(color.g, color.b)) * color.a;
    else if (u_filter == 5) seen = 1.0 - min(color.r, min(color.g, color.b));
    else if (u_filter > 5) seen = max(abs(color.r - 0.5), max(abs(color.g - 0.5), abs(color.b - 0.5))) * 2.0;
    if (u_filter > 2) seen = smoothstep(0.05, 0.3, seen);
    vec3 n = v_normal;
    vec3 glow = vec3(0.0);
    vec4 orm = vec4(1.0, 1.0, 0.0, 0.0);
    if (u_hd) {
        // As the game's HD shader: team colour where the ORM's alpha says,
        // the normal map's x and y (z worked out) about the vertex's
        // tangent, the emissive added after the light.
        orm = texture(u_orm, v_uv);
        color.rgb = mix(color.rgb, color.rgb * v_team, orm.a);
        if (dot(v_tangent.xyz, v_tangent.xyz) > 1e-4) {
            vec2 xy = texture(u_normalMap, v_uv).xy * 2.0 - 1.0;
            vec3 tn = vec3(xy, sqrt(max(0.0, 1.0 - dot(xy, xy))));
            vec3 N = unit(v_normal);
            vec3 T = normalize(v_tangent.xyz - N * dot(N, v_tangent.xyz));
            vec3 B = cross(N, T) * (v_tangent.w < 0.0 ? -1.0 : 1.0);
            n = T * tn.x + B * tn.y + N * tn.z;
        }
        glow = texture(u_emissive, v_uv).rgb;
    }
    // A two sided face seen from behind: lit as its front by the camera's light.
    if (u_headlight && !gl_FrontFacing) n = -n;
    if (!u_unshaded) {
        vec3 base = color.rgb;
        color.rgb = lit(color.rgb, n, clamp((dot(-u_light, unit(n)) + 1.0) * 0.5, 0.0, 1.0) * 1.2, v_at, v_home);
        if (u_hd) {
            // The highlight as Retera's Model Studio draws it: about the
            // half vector, as strong as the surface is smooth (G) and
            // metal (B), its colour the reflections' (an environment map
            // at the pixel's place on the screen) or, the rougher, the
            // surface's.
            vec3 N = unit(n);
            vec3 H = normalize(-u_light + normalize(v_view));
            float spec = pow(max(dot(N, H) * 0.5 + 0.5, 0.0), 32.0);
            vec3 sky = clamp(0.2 + 2.0 * texture(u_reflections, gl_FragCoord.xy / u_viewport * vec2(1.0, -1.0)).rgb, 0.0, 1.0);
            color.rgb += (max(0.5 - orm.g, 0.0) + orm.b) * spec * mix(sky, base, orm.g);
        }
    }
    color.rgb += glow;
    color.rgb = fogged(color.rgb, v_dist);
    // A click helper is seen through: the one picked much less.
    color.rgb = mix(color.rgb, vec3(0.3, 1.0, 0.3), v_selected * seen * (u_helper ? 0.6 : 0.35));
    if (u_helper && v_selected > 0.5) color.a = 0.8;
}`

    /** Where the view's own light goes (no day and night model): it stands with the world. */
    const LIGHT = [-0.3, -0.3, -0.25].map(v => v / Math.hypot(0.3, 0.3, 0.25))
    /**
     * A light going with the camera, for a model looked at from all round
     * (`draw`'s `camera.light`): from over the viewer's left shoulder, so
     * the side seen is always lit, its forms still shaded.
     */
    function headlight({forward, right, up}) {
        const v = forward.map((f, i) => f + right[i] * 0.35 - up[i] * 0.45)
        const l = Math.hypot(...v)
        return v.map(x => x / l)
    }
    /** `placed::texture`. */
    const TEAM_COLOR = -1
    /** The frame `x` of `n`, round and round (the shader's `loopFrame`). */
    const flip = (n, x) => ((Math.floor(x) % n) + n) % n
    /** Floats per instance (`placed::INSTANCE`). */
    const INSTANCE = 20

    function program(gl) {
        const shader = (type, src) => {
            const s = gl.createShader(type)
            gl.shaderSource(s, src)
            gl.compileShader(s)
            if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s))
            return s
        }
        const p = gl.createProgram()
        gl.attachShader(p, shader(gl.VERTEX_SHADER, VS))
        gl.attachShader(p, shader(gl.FRAGMENT_SHADER, FS))
        gl.linkProgram(p)
        if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p))
        const u = name => gl.getUniformLocation(p, name)
        const light = Object.fromEntries([...EditorLight.UNIFORMS, 'u_eye'].map(n => [n, u(n)]))
        return {...light, program: p, u_animated: u('u_animated'), u_skinned: u('u_skinned'), u_geoset: u('u_geoset'), u_texanim: u('u_texanim'), u_still: u('u_still'), u_once: u('u_once'), u_camRight: u('u_camRight'), u_camUp: u('u_camUp'), u_camForward: u('u_camForward'), u_matrices: u('u_matrices'), u_time: u('u_time'), u_fps: u('u_fps'), u_frames: u('u_frames'), u_mvp: u('u_mvp'), u_selected: u('u_selected'), u_texture: u('u_texture'), u_source: u('u_source'), u_alpha: u('u_alpha'), u_colour: u('u_colour'), u_cutout: u('u_cutout'), u_filter: u('u_filter'), u_unshaded: u('u_unshaded'), u_helper: u('u_helper'), u_light: u('u_light'), u_headlight: u('u_headlight'), u_hd: u('u_hd'), u_normalMap: u('u_normalMap'), u_orm: u('u_orm'), u_emissive: u('u_emissive'), u_reflections: u('u_reflections'), u_viewport: u('u_viewport')}
    }

    /** Is the instance at `at` a click helper (`placed::HELPER_KIND`), not a thing itself? */
    const isHelper = (data, at) => data[at + 13] >= 4
    /** The `file:index` of the thing the instance at `at` is (or helps). */
    const keyOf = (data, at) => `${data[at + 13] % 4 < 2 ? 0 : 1}:${data[at + 14]}`

    class Objects {
        /** @param {WebGL2RenderingContext} gl */
        constructor(gl) {
            this.gl = gl
            this.program = program(gl)
            this.textures = []
            this.models = []
            this.particles = new EditorParticles.Particles(gl)
            this.white = this.texture({width: 1, height: 1, rgba: new Uint8Array([255, 255, 255, 255])})
            // An HD layer's slots it hasn't: a flat normal, an ORM with no
            // team colour, no glow.
            this.flat = this.texture({width: 1, height: 1, rgba: new Uint8Array([128, 128, 255, 255])})
            this.plainOrm = this.texture({width: 1, height: 1, rgba: new Uint8Array([255, 255, 0, 0])})
            this.black = this.texture({width: 1, height: 1, rgba: new Uint8Array([0, 0, 0, 255])})
            /** The model and instance picked; -1 none. */
            this.selected = {model: -1, instance: -1}
            this.notes = []
            this.count = 0
            /** Whether the models move (their Stand); off: as their files have them. */
            this.animate = true
            /** The animation's played once (the model viewer's): its end held, not blended into its start. */
            this.once = false
        }

        /** A texture of `{width, height}` and its pixels: `rgba`, or an `image` (an `ImageBitmap`, its alpha not multiplied in). */
        texture(t) {
            const gl = this.gl
            const tex = gl.createTexture()
            gl.bindTexture(gl.TEXTURE_2D, tex)
            gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4)
            if (t.image) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, t.image)
            else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, t.width, t.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, t.rgba)
            gl.generateMipmap(gl.TEXTURE_2D)
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
            return tex
        }

        clear() {
            const gl = this.gl
            this.instanceData = []
            for (const t of this.textures) if (t !== this.white) gl.deleteTexture(t)
            for (const m of this.models) for (const g of m.geosets) {
                gl.deleteVertexArray(g.vao)
                g.buffers.forEach(b => gl.deleteBuffer(b))
            }
            for (const m of this.models) if (m.instanceBuffer) gl.deleteBuffer(m.instanceBuffer)
            for (const m of this.models) if (m.matrices) gl.deleteTexture(m.matrices)
            this.textures = []
            this.models = []
            this.count = 0
        }

        /**
         * Models and textures added at `firstModel`, `firstTexture` (0: all
         * anew); where they stand comes with `instances`.
         */
        set(msg) {
            const gl = this.gl
            if (msg.firstModel === 0 && msg.firstTexture === 0) this.clear()
            this.textures.length = msg.firstTexture
            this.textures.push(...msg.textures.map(t => t.error || !t.width ? this.white : this.texture(t)))
            this.models.length = msg.firstModel
            this.notes = msg.notes
            for (const m of msg.models) {
                const model = {path: m.path, start: /(^|\\)StartLocation\.md[lx]$/i.test(m.path), min: m.min, max: m.max, positions: m.geosets.filter(g => g.indices.length).map(g => g.positions), geosets: [], lights: m.lights, instances: 0, instanceBuffer: null}
                this.models.push(model)
                if (m.error) {
                    this.notes.push(m.error)
                    continue
                }
                const ib = gl.createBuffer()
                model.instanceBuffer = ib
                if (m.anim.frames) {
                    // Three texels a bone, a row a frame.
                    const t = gl.createTexture()
                    gl.bindTexture(gl.TEXTURE_2D, t)
                    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, m.anim.bones * 4 + m.anim.geosets + m.anim.texanims * 2, m.anim.frames, 0, gl.RGBA, gl.FLOAT, m.anim.matrices)
                    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST)
                    model.matrices = t
                    model.anim = {fps: m.anim.fps, frames: m.anim.frames, bones: m.anim.bones, geosets: m.anim.geosets, texanims: m.anim.texanims}
                    // Any bone of its first frame a billboard's (`anim::BONE`: the 13th float).
                    model.billboards = Array.from({length: m.anim.bones}, (_, b) => m.anim.matrices[b * 16 + 12]).some(k => k > 0)
                    // A geoset's alpha or colour not 1 in some frame: animated geosets.
                    const row = m.anim.bones * 16 + m.anim.geosets * 4 + m.anim.texanims * 8
                    model.geosetAnimated = Array.from({length: m.anim.frames * m.anim.geosets * 4}, (_, i) => m.anim.matrices[Math.floor(i / (m.anim.geosets * 4)) * row + m.anim.bones * 16 + (i % (m.anim.geosets * 4))]).some(v => v !== 1)
                }
                for (const g of m.geosets) {
                    const vao = gl.createVertexArray()
                    gl.bindVertexArray(vao)
                    const buffers = []
                    const attribute = (location, data, size) => {
                        const b = gl.createBuffer()
                        buffers.push(b)
                        gl.bindBuffer(gl.ARRAY_BUFFER, b)
                        gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW)
                        gl.enableVertexAttribArray(location)
                        gl.vertexAttribPointer(location, size, gl.FLOAT, false, 0, 0)
                    }
                    attribute(0, g.positions, 3)
                    attribute(1, g.normals, 3)
                    attribute(2, g.uvs, 2)
                    if (g.tangents.length) attribute(9, g.tangents, 4)
                    else gl.vertexAttrib4f(9, 0, 0, 0, 1)
                    if (g.skin.length) {
                        const b = gl.createBuffer()
                        buffers.push(b)
                        gl.bindBuffer(gl.ARRAY_BUFFER, b)
                        gl.bufferData(gl.ARRAY_BUFFER, g.skin, gl.STATIC_DRAW)
                        gl.enableVertexAttribArray(7)
                        gl.vertexAttribPointer(7, 4, gl.UNSIGNED_BYTE, false, 8, 0)
                        gl.enableVertexAttribArray(8)
                        gl.vertexAttribPointer(8, 4, gl.UNSIGNED_BYTE, true, 8, 4)
                    }
                    gl.bindBuffer(gl.ARRAY_BUFFER, ib)
                    const stride = INSTANCE * 4
                    for (const [location, size, offset] of [[3, 4, 0], [4, 3, 4], [5, 3, 7], [6, 3, 10], [10, 1, 15], [11, 3, 16]]) {
                        gl.enableVertexAttribArray(location)
                        gl.vertexAttribPointer(location, size, gl.FLOAT, false, stride, offset * 4)
                        gl.vertexAttribDivisor(location, 1)
                    }
                    const eb = gl.createBuffer()
                    buffers.push(eb)
                    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, eb)
                    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, g.indices, gl.STATIC_DRAW)
                    gl.bindVertexArray(null)
                    model.geosets.push({vao, buffers, count: g.indices.length, layers: g.layers, index: g.index})
                }
            }
            this.particles.set(msg, this.models.map(m => m.instanceBuffer))
        }

        /** The kinds not drawn (a bit each: 0 doodads, 1 destructables, 2 units, 3 items); their pathing is the terrain's, drawn all the same. */
        setHidden(mask) {
            if (mask === (this.hiddenKinds ?? 0)) return false
            this.hiddenKinds = mask
            ;(this.instanceData ?? []).forEach((_, i) => this.upload(i))
            return true
        }

        /** `data`'s instances but the kinds hidden (their click helpers too). */
        shown(data) {
            if (!this.hiddenKinds || !data.length) return data
            const kept = []
            for (let at = 0; at < data.length; at += INSTANCE) if (!(this.hiddenKinds & (1 << (data[at + 13] % 4)))) kept.push(data.subarray(at, at + INSTANCE))
            if (kept.length * INSTANCE === data.length) return data
            const out = new Float32Array(kept.length * INSTANCE)
            kept.forEach((k, j) => out.set(k, j * INSTANCE))
            return out
        }

        /** Where every model stands: a list, a model each, of its instances. */
        setInstances(list) {
            this.instanceData = list
            this.markGroup(list)
            this.count = 0
            list.forEach((data, i) => {
                const m = this.models[i]
                if (m) m.helper = data.length > 0 && isHelper(data, 0)
                if (!m?.instanceBuffer) return
                this.upload(i)
                this.count += data.length / INSTANCE
            })
        }

        /** Instances raised or lowered with the ground (`InstancesPart`): their height, their lean. Whether one is a lamp's. */
        moveInstances(moved) {
            const touched = new Set()
            for (const {model, instance, to} of moved) {
                const data = this.instanceData?.[model]
                if (!data) continue
                const at = instance * INSTANCE
                ;[data[at + 2], data[at + 16], data[at + 17]] = to
                touched.add(model)
            }
            for (const i of touched) this.upload(i)
            return [...touched].some(i => this.models[i]?.lights?.length)
        }

        /** Model `i`'s instances to the GPU: where its things stand, then the stamp's ghosts of it. */
        upload(i) {
            const gl = this.gl
            const m = this.models[i]
            if (!m?.instanceBuffer) return
            const data = this.shown(this.instanceData?.[i] ?? new Float32Array(0))
            const ghost = this.ghosts?.get(i)
            let all = data
            if (ghost?.length) {
                all = new Float32Array(data.length + ghost.length)
                all.set(data)
                all.set(ghost, data.length)
            }
            gl.bindBuffer(gl.ARRAY_BUFFER, m.instanceBuffer)
            gl.bufferData(gl.ARRAY_BUFFER, all, gl.DYNAMIC_DRAW)
            m.instances = all.length / INSTANCE
        }

        /**
         * The stamp brush's ghosts: instances drawn (lit, as picked) that
         * aren't things, by model (`Map` of a model's index to its
         * instances' floats); null: none.
         */
        setGhosts(ghosts) {
            const touched = new Set([...(this.ghosts?.keys() ?? []), ...(ghosts?.keys() ?? [])])
            this.ghosts = ghosts
            for (const i of touched) this.upload(i)
        }

        /** The instances (model, floats) of the things `keys` (file:index each), their click helpers' too: what a stamp's ghosts are made of. */
        instancesOf(keys) {
            const out = []
            ;(this.instanceData ?? []).forEach((data, model) => {
                for (let at = 0; at < data.length; at += INSTANCE) {
                    if (keys.has(keyOf(data, at))) out.push({model, floats: data.slice(at, at + INSTANCE), helper: isHelper(data, at)})
                }
            })
            return out
        }

        /** The model and instance of thing `index` of `file` (0 `war3map.doo`, 1 `war3mapUnits.doo`), if it's drawn. */
        find(file, index) {
            for (const [mi, data] of (this.instanceData ?? []).entries()) {
                if (data.length && isHelper(data, 0)) continue
                for (let i = 0; i < data.length / INSTANCE; i++) {
                    const kind = data[i * INSTANCE + 13]
                    if ((kind < 2 ? 0 : 1) === file && data[i * INSTANCE + 14] === index) return {model: mi, instance: i}
                }
            }
            return null
        }

        select(model, instance) {
            this.selected = {model, instance}
            const data = model >= 0 ? this.instanceData?.[model] : null
            this.selectedKey = data && instance * INSTANCE < data.length ? keyOf(data, instance * INSTANCE) : ''
            this.setGroup(this.group)
        }

        /** The things picked together (`file:index` keys), shown as the one picked is. */
        setGroup(keys) {
            this.group = keys
            ;(this.instanceData ?? []).forEach((data, i) => {
                if (this.markGroup([data])) this.upload(i)
            })
        }

        /** The group's flag in each instance of `list`; whether one changed. */
        markGroup(list) {
            let changed = false
            list.forEach(data => {
                for (let i = 0; i < data.length / INSTANCE; i++) {
                    const at = i * INSTANCE
                    const key = keyOf(data, at)
                    // A click helper is lit with the thing it's of.
                    const flag = this.group?.has(key) || (key === this.selectedKey && isHelper(data, at)) ? 1 : 0
                    if (data[at + 15] !== flag) {
                        data[at + 15] = flag
                        changed = true
                    }
                }
            })
            return changed
        }

        /** The middle of the things `keys` (file:index each), where they're drawn (cells): the mean; null: none is. */
        centreOf(keys) {
            const sum = [0, 0, 0]
            const seen = new Set()
            for (const data of this.instanceData ?? []) {
                if (data.length && isHelper(data, 0)) continue
                for (let at = 0; at < data.length; at += INSTANCE) {
                    const key = keyOf(data, at)
                    if (!keys.has(key) || seen.has(key)) continue
                    seen.add(key)
                    for (let i = 0; i < 3; i++) sum[i] += data[at + i]
                }
            }
            return seen.size ? sum.map(v => v / seen.size) : null
        }

        /** How many of the things `keys` (file:index each) are doodads, destructables, units, items. */
        kindsOf(keys) {
            const counts = [0, 0, 0, 0]
            for (const kind of this.kindOf(keys).values()) counts[kind]++
            return counts
        }

        /** The kind (as `inside`'s) of each of the things `keys` (`file:index`). */
        kindOf(keys) {
            const kinds = new Map()
            for (const data of this.instanceData ?? []) {
                for (let at = 0; at < data.length; at += INSTANCE) {
                    const key = keyOf(data, at)
                    if (keys.has(key)) kinds.set(key, data[at + 13] % 4)
                }
            }
            return kinds
        }

        /** The things standing on the ground of [x0, y0, x1, y1] (cells), as `inside`'s. */
        within([x0, y0, x1, y1]) {
            const out = []
            for (const data of this.instanceData ?? []) {
                if (data.length && isHelper(data, 0)) continue
                for (let at = 0; at < data.length; at += INSTANCE) {
                    const kind = data[at + 13] % 4
                    if (this.hiddenKinds & (1 << kind) || data[at + 14] >= 0xFFFFFFFF) continue
                    if (data[at] >= x0 && data[at] <= x1 && data[at + 1] >= y0 && data[at + 1] <= y1) out.push({file: kind < 2 ? 0 : 1, index: data[at + 14], kind})
                }
            }
            return out
        }

        /** The things whose place `mvp` puts inside the box of clip space [x0, y0, x1, y1]: (file, index, kind: 0 doodad, 1 destructable, 2 unit, 3 item) each. */
        inside(mvp, [x0, y0, x1, y1]) {
            const out = []
            for (const data of this.instanceData ?? []) {
                if (data.length && isHelper(data, 0)) continue
                for (let i = 0; i < data.length / INSTANCE; i++) {
                    const at = i * INSTANCE
                    const [x, y, z] = [data[at], data[at + 1], data[at + 2]]
                    const w = mvp[3] * x + mvp[7] * y + mvp[11] * z + mvp[15]
                    if (w <= 0) continue
                    const cx = (mvp[0] * x + mvp[4] * y + mvp[8] * z + mvp[12]) / w
                    const cy = (mvp[1] * x + mvp[5] * y + mvp[9] * z + mvp[13]) / w
                    if (this.hiddenKinds & (1 << (data[at + 13] % 4))) continue
                    // (A cliff's cave has no index: it isn't picked.)
                    if (data[at + 14] < 0xFFFFFFFF && cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1) out.push({file: data[at + 13] % 4 < 2 ? 0 : 1, index: data[at + 14], kind: data[at + 13] % 4})
                }
            }
            return out
        }

        draw(mvp, time = 0, camera = null, light = null, hours = 12) {
            const gl = this.gl
            const p = this.program
            gl.useProgram(p.program)
            gl.uniformMatrix4fv(p.u_mvp, false, mvp)
            gl.uniform3fv(p.u_light, camera?.light ?? LIGHT)
            gl.uniform1i(p.u_headlight, camera?.light ? 1 : 0)
            gl.uniform1i(p.u_texture, 0)
            gl.uniform1i(p.u_matrices, 1)
            gl.uniform1f(p.u_time, time)
            gl.uniform3fv(p.u_eye, camera?.eye ?? [0, 0, 0])
            gl.uniform3fv(p.u_camRight, camera?.right ?? [1, 0, 0])
            gl.uniform3fv(p.u_camUp, camera?.up ?? [0, 0, 1])
            gl.uniform3fv(p.u_camForward, camera?.view ?? [0, 1, 0])
            // Not animated: the first frame still (billboards face the camera all the same).
            gl.uniform1i(p.u_still, this.animate ? 0 : 1)
            gl.uniform1i(p.u_once, this.once ? 1 : 0)
            if (light) light.apply(gl, p, 'units', hours)
            else {
                gl.uniform1i(p.u_daylight, 0)
                gl.uniform1i(p.u_lamps, 0)
            }
            gl.activeTexture(gl.TEXTURE0)
            gl.enable(gl.DEPTH_TEST)
            // A material's layers one over another, at the same depth: each
            // after the first drawn where it's as near (team colour under a
            // texture, as classic models have it).
            gl.depthFunc(gl.LEQUAL)
            for (const pass of [0, 1]) {
                this.models.forEach((m, mi) => {
                    if (!m.instances || (m.helper && !this.helpers) || (this.plain && m.start)) return
                    gl.uniform1i(p.u_selected, this.selected.model === mi && !this.plain ? this.selected.instance : -1)
                    gl.uniform1i(p.u_helper, m.helper ? 1 : 0)
                    gl.uniform1i(p.u_animated, m.anim ? 1 : 0)
                    gl.uniform1i(p.u_skinned, m.anim?.bones ? 1 : 0)
                    if (m.anim) {
                        gl.uniform1f(p.u_fps, m.anim.fps)
                        gl.uniform1i(p.u_frames, m.anim.frames)
                        gl.activeTexture(gl.TEXTURE1)
                        gl.bindTexture(gl.TEXTURE_2D, m.matrices)
                        gl.activeTexture(gl.TEXTURE0)
                    }
                    for (const g of m.geosets) {
                        gl.bindVertexArray(g.vao)
                        gl.uniform1i(p.u_geoset, m.anim ? m.anim.bones * 4 + g.index : -1)
                        for (const l of g.layers) {
                            const translucent = l.filterMode >= 2
                            // Its texture at this frame, held to the next (a flipbook).
                            const picture = l.flipbook.length ? l.flipbook[this.animate ? flip(l.flipbook.length, time * m.anim.fps) : 0] : l.texture
                            if (translucent !== (pass === 1) || picture < TEAM_COLOR) continue
                            // A frame's alpha (`camera.alpha`): what's opaque blended by it.
                            const alpha = camera?.alpha ?? 1
                            this.blend(alpha < 1 && !l.filterMode ? 2 : l.filterMode)
                            gl.uniform1i(p.u_source, picture === TEAM_COLOR ? 1 : l.glow ? 2 : 0)
                            gl.bindTexture(gl.TEXTURE_2D, picture >= 0 ? this.textures[picture] ?? this.white : this.white)
                            gl.uniform1f(p.u_alpha, l.alpha * alpha)
                            // Its colour (`camera.colour`).
                            gl.uniform3fv(p.u_colour, camera?.colour ?? [1, 1, 1])
                            gl.uniform1i(p.u_texanim, m.anim && l.texanim >= 0 && l.texanim < m.anim.texanims ? m.anim.bones * 4 + m.anim.geosets + l.texanim * 2 : -1)
                            gl.uniform1i(p.u_cutout, l.filterMode === 1 ? 1 : 0)
                            gl.uniform1i(p.u_filter, l.filterMode)
                            gl.uniform1i(p.u_unshaded, l.shading & 1 ? 1 : 0)
                            // One-sided but with the layer's 0x10, as the game:
                            // a room's walls seen through from outside.
                            if (l.shading & 0x10) gl.disable(gl.CULL_FACE)
                            else gl.enable(gl.CULL_FACE)
                            gl.uniform1i(p.u_hd, l.hd ? 1 : 0)
                            if (l.hd) {
                                const own = (i, none) => (i >= 0 ? this.textures[i] : null) ?? none
                                for (const [unit, name, t] of [[2, 'u_normalMap', own(l.normal, this.flat)], [3, 'u_orm', own(l.orm, this.plainOrm)], [4, 'u_emissive', own(l.emissive, this.black)], [5, 'u_reflections', own(l.reflections, this.black)]]) {
                                    gl.activeTexture(gl.TEXTURE0 + unit)
                                    gl.bindTexture(gl.TEXTURE_2D, t)
                                    gl.uniform1i(p[name], unit)
                                }
                                gl.uniform2f(p.u_viewport, gl.drawingBufferWidth, gl.drawingBufferHeight)
                                gl.activeTexture(gl.TEXTURE0)
                            }
                            gl.drawElementsInstanced(gl.TRIANGLES, g.count, gl.UNSIGNED_SHORT, 0, m.instances)
                        }
                    }
                })
            }
            gl.bindVertexArray(null)
            gl.disable(gl.CULL_FACE)
            gl.disable(gl.BLEND)
            gl.depthMask(true)
            gl.depthFunc(gl.LESS)
            if (camera && this.animate && this.showParticles !== false) {
                this.particles.draw(mvp, time, camera, i => this.models[i]?.instances ?? 0, i => (i >= 0 ? this.textures[i] : null) ?? this.white)
            }
        }

        /**
         * The sky (its one model): around the eye, behind everything,
         * however big, in its own model's light, its animation through
         * the day (the world's stage 0 in the game).
         */
        drawSky(mvp, camera, light, hours, samples) {
            const gl = this.gl
            const m = Float32Array.from(mvp)
            const [x, y, z] = camera.eye
            for (let r = 0; r < 4; r++) m[12 + r] += mvp[r] * x + mvp[4 + r] * y + mvp[8 + r] * z
            // (No depth: neither near nor far cuts it.)
            for (const i of [2, 6, 10, 14]) m[i] = 0
            const {showFog, showLamps, units} = light
            Object.assign(light, {showFog: false, showLamps: false, units: samples})
            const anim = this.models[0]?.anim
            this.draw(m, anim ? hours / 24 * anim.frames / anim.fps : 0, {...camera, eye: [0, 0, 0]}, light, hours)
            Object.assign(light, {showFog, showLamps, units})
            gl.clear(gl.DEPTH_BUFFER_BIT)
        }

        /**
         * A layer's filter mode as the game draws it (Game.dll 0x6F5103F0
         * and its OpenGL tables 0x6FA88FFC, 0x6FA89014): additive and add
         * alpha the same, SRC_ALPHA, ONE; modulate DST_COLOR, ZERO;
         * modulate 2x DST_COLOR, SRC_COLOR. One without a name came as 0.
         */
        blend(mode) {
            const gl = this.gl
            if (mode <= 1) {
                gl.disable(gl.BLEND)
                gl.depthMask(true)
                return
            }
            gl.enable(gl.BLEND)
            gl.depthMask(false)
            switch (mode) {
                case 2: gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); break
                case 3:
                case 4: gl.blendFunc(gl.SRC_ALPHA, gl.ONE); break
                case 5: gl.blendFunc(gl.DST_COLOR, gl.ZERO); break
                default: gl.blendFunc(gl.DST_COLOR, gl.SRC_COLOR)
            }
        }
    }

    /**
     * The model's body, `[min, max]`: the box of its geosets drawn opaque
     * or cut out (a glow, a shadow, a spell's planes left out: wide and
     * flat, they'd make it small), else of all.
     */
    function body(m) {
        const solid = m.geosets.filter(g => g.layers.some(l => l.filterMode <= 1))
        const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity]
        for (const g of solid.length ? solid : m.geosets) {
            for (let i = 0; i < g.positions.length; i += 3) {
                for (let k = 0; k < 3; k++) {
                    min[k] = Math.min(min[k], g.positions[i + k])
                    max[k] = Math.max(max[k], g.positions[i + k])
                }
            }
        }
        return min[0] <= max[0] ? [min, max] : [m.min, m.max]
    }

    /**
     * As `body`, of what's seen in the first frame of its animation: its
     * bones' matrices on it, what's hidden then left out (a unit's pieces
     * it falls to, other weapons: kept aside of it in the file).
     */
    function standing(m) {
        const {bones = 0, frames = 0, matrices} = m.anim ?? {}
        const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity]
        for (const g of frames && bones ? m.geosets : []) {
            if (!g.skin.length || matrices[bones * 16 + g.index * 4 + 3] <= 0.001 || !g.layers.some(l => l.filterMode <= 1)) continue
            for (let v = 0; v * 3 < g.positions.length; v++) {
                for (let k = 0; k < 3; k++) {
                    let sum = 0
                    for (let b = 0; b < 4; b++) {
                        const at = g.skin[v * 8 + b] * 16 + k * 4
                        sum += g.skin[v * 8 + 4 + b] / 255 * (matrices[at] * g.positions[v * 3] + matrices[at + 1] * g.positions[v * 3 + 1] + matrices[at + 2] * g.positions[v * 3 + 2] + matrices[at + 3])
                    }
                    min[k] = Math.min(min[k], sum)
                    max[k] = Math.max(max[k], sum)
                }
            }
        }
        return min[0] <= max[0] ? [min, max] : body(m)
    }

    /**
     * What a view of the box turns about, `{target, min, max}`: always
     * the model's own axis (X and Y 0: what the game turns it about), at
     * half its height; the box widened to be as far on each side of it,
     * so it stays in view turned.
     */
    function about([min, max]) {
        const far = [0, 1].map(k => Math.max(-min[k], max[k]))
        return {target: [0, 0, (min[2] + max[2]) / 2], min: [-far[0], -far[1], min[2]], max: [...far, max[2]]}
    }

    /**
     * Where a view looks: at `about`, moved by `pan` (right and up on the
     * screen). Moved in the view, not in the world: turned by `yaw` and
     * `pitch`, the model still goes about `about`, wherever it's seen.
     */
    function aim({about, pan: [x, y], yaw, pitch}) {
        const [s, c, q] = [Math.sin(yaw), Math.cos(yaw), Math.sin(pitch)]
        return [about[0] - s * x - c * q * y, about[1] + c * x - s * q * y, about[2] + Math.cos(pitch) * y]
    }

    return {Objects, INSTANCE, headlight, standing, about, aim}
})()
