// Post pass: ink outlines, black-and-white film look, death roll and darkening, iris, menu dim, gamma, and the 2D
// overlay on top. Draws the whole target: the 3D view in its top `view_frac`, the overlay over everything.

struct Post {
    // view width, view height (scene texture), target width, target height
    size: vec4<f32>,
    // time, gamma, dim (brightness factor, 1 = untouched), iris (0 open .. 1 closed)
    a: vec4<f32>,
    // death dark (share removed), roll (radians, clockwise), roll zoom, srgb target (0/1)
    b: vec4<f32>,
    // near, far, alarm pulse 0..1, view fraction of the target height
    c: vec4<f32>,
    // overlay width, height, overlay present (0/1), outline width in pixels
    d: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: Post;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var overlay: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn hash(q: vec2<f32>) -> f32 {
    let h = dot(q, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453);
}


// One overlay texel, premultiplied (the image holds straight alpha).
fn overlay_texel(c: vec2<i32>) -> vec4<f32> {
    let m = vec2<i32>(i32(p.d.x) - 1, i32(p.d.y) - 1);
    let t = textureLoad(overlay, clamp(c, vec2<i32>(0, 0), m), 0);
    return vec4<f32>(t.rgb * t.a, t.a);
}

// The overlay at a position in its own texels (centres at .5), bilinear, premultiplied.
fn overlay_at(q: vec2<f32>) -> vec4<f32> {
    let f = q - 0.5;
    let i = vec2<i32>(floor(f));
    let t = f - floor(f);
    let a = mix(overlay_texel(i), overlay_texel(i + vec2<i32>(1, 0)), t.x);
    let b = mix(overlay_texel(i + vec2<i32>(0, 1)), overlay_texel(i + vec2<i32>(1, 1)), t.x);
    return mix(a, b, t.y);
}

fn load(c: vec2<i32>) -> vec4<f32> {
    let m = vec2<i32>(i32(p.size.x) - 1, i32(p.size.y) - 1);
    return textureLoad(scene, clamp(c, vec2<i32>(0, 0), m), 0);
}

// Camera depth in tiles, packed by the scene pass into B (high byte) and A (low byte); cleared pixels read 0, which
// counts as far away.
fn load_depth(c: vec2<i32>) -> f32 {
    let s = load(c);
    let d = (s.b * 255.0 + s.a) / 255.0 * 64.0;
    return select(d, 64.0, d <= 0.0);
}

// 0 where an ink line runs through pixel c: a depth break or a change of surface.
fn ink(c: vec2<i32>, r: i32) -> f32 {
    let d0 = load_depth(c);
    let s0 = load(c).g;
    var edge = 0.0;
    var offs = array<vec2<i32>, 4>(vec2<i32>(r, 0), vec2<i32>(-r, 0), vec2<i32>(0, r), vec2<i32>(0, -r));
    for (var k = 0; k < 4; k = k + 1) {
        let q = c + offs[k];
        let d = load_depth(q);
        let s = load(q).g;
        // Only the nearer side of a depth break gets the line, so lines keep one width.
        let rel = (d - d0) / max(d0, 0.05);
        if (rel > 0.12) {
            edge = 1.0;
        }
        if (abs(s - s0) > 0.002 && d >= d0 - 0.02) {
            edge = max(edge, 0.85);
        }
    }
    // Lines thin out into the distance, like a pen that cannot draw what it cannot see.
    let fade = 1.0 - smoothstep(14.0, 30.0, d0);
    return 1.0 - edge * fade;
}


fn to_target(c: vec3<f32>) -> vec3<f32> {
    // Values are display-referred; an sRGB target re-encodes on write, so undo that first.
    if (p.b.w > 0.5) {
        return pow(c, vec3<f32>(2.2));
    }
    return c;
}

@fragment
fn fs_post(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let px = frag.xy;
    let tw = p.size.z;
    let th = p.size.w;
    let view_h = th * p.c.w;
    let t = p.a.x;
    let frame = floor(t * 24.0);
    let paper = vec3<f32>(0.95, 0.925, 0.86);
    let ink_col = vec3<f32>(0.055, 0.052, 0.05);
    var col = ink_col;

    if (px.y < view_h) {
        // Gate weave: the whole picture jitters by a fraction of a pixel-scale step a few times a second.
        let scale = th / 184.0;
        let weave = (vec2<f32>(hash(vec2<f32>(floor(t * 8.0), 1.0)), hash(vec2<f32>(floor(t * 8.0), 2.0))) - 0.5) * scale * 0.6;
        // Death roll about the view centre, zoomed so no corner is empty.
        let centre = vec2<f32>(tw * 0.5, view_h * 0.5);
        let rel = (px + weave - centre) / max(p.b.z, 1e-3);
        let cr = cos(p.b.y);
        let sr = sin(p.b.y);
        let rot = vec2<f32>(cr * rel.x + sr * rel.y, -sr * rel.x + cr * rel.y);
        let src = (rot + centre) * vec2<f32>(p.size.x / tw, p.size.y / view_h);
        let c = vec2<i32>(floor(src));
        var v = load(c).r;
        let r = max(1, i32(round(p.d.w)));
        v = v * ink(c, r);
        // A gentle S-curve: inky shadows, clean paper highlights.
        v = clamp(v, 0.0, 1.0);
        v = v * v * (3.0 - 2.0 * v) * 0.55 + v * 0.45;
        // Film: flicker, grain, vignette, a scratch now and then, dust.
        let flicker = 1.0 + (hash(vec2<f32>(frame, 7.0)) - 0.5) * 0.07;
        v = v * flicker;
        let g = hash(floor(px / max(1.0, scale)) + vec2<f32>(frame * 13.1, frame * 7.7)) - 0.5;
        v = v + g * 0.035;
        let uvn = (px - centre) / vec2<f32>(tw * 0.5, view_h * 0.5);
        v = v * (1.0 - 0.33 * dot(uvn, uvn) * 0.55);
        let sx = hash(vec2<f32>(frame, 3.0));
        if (hash(vec2<f32>(frame, 5.0)) > 0.82 && abs(px.x - sx * tw) < scale * 0.45) {
            v = mix(v, 0.95, 0.5);
        }
        let dust = hash(floor(px / (scale * 1.5)) + vec2<f32>(frame, frame * 3.0));
        if (dust > 0.9993) {
            v = 0.05;
        }
        // Alarm: the picture throbs with the siren, the edges most.
        v = v * (1.0 - p.c.z * (0.22 + 0.45 * smoothstep(0.15, 1.1, length(uvn))));
        v = v * (1.0 - p.b.x) * p.a.z;
        // Iris: a closing circle, black outside, with a soft ink rim.
        let rad = (1.0 - p.a.w) * length(vec2<f32>(tw, view_h)) * 0.55;
        let dist = length(px - centre);
        if (p.a.w > 0.0) {
            v = v * (1.0 - smoothstep(rad - scale, rad + scale, dist));
        }
        v = pow(clamp(v, 0.0, 1.0), 1.0 / max(p.a.y, 0.05));
        col = mix(ink_col, paper, v);
    }

    if (p.d.z > 0.5) {
        // The overlay is stretched over the whole target with bilinear filtering, done here by hand on
        // premultiplied texels so transparent texels (colour 0) leave no dark fringe round drawn edges.
        let o = overlay_at(px * vec2<f32>(p.d.x / tw, p.d.y / th));
        col = o.rgb + col * (1.0 - o.a);
    }
    return vec4<f32>(to_target(col), 1.0);
}
