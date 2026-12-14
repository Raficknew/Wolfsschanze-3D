// Scene pass: world geometry lit by the level's lamps (shadows by a grid DDA per lamp), unlit billboards, lamp
// glows and the first-person weapon. Output: R = display brightness (tonemapped, before gamma and film effects),
// G = surface id / 255 for the outline pass, B and A = camera depth in 16 bits (see pack_depth): the GL backend cannot
// read a depth texture back in the post pass, so the outline pass reads this instead.

const MAX_LIGHTS: u32 = 96u;
const PER_TILE: u32 = 12u;
const FALLOFF: f32 = 0.5;
const RANGE: f32 = 7.5;
const DYN_Z: f32 = 0.5;
const LAYER_SWITCH: i32 = 8;
const LAYER_SWITCH_ON: i32 = 9;

struct Scene {
    // x, y, eye height, unused
    eye: vec4<f32>,
    // dir.x, dir.y, right.x, right.y
    basis: vec4<f32>,
    // 1/PLANE, 1/HALF_V, near, far
    proj: vec4<f32>,
    // time, alarm (0/1), ambient, light count
    misc: vec4<f32>,
    // grid width, grid height, dynamic light count, fog density
    grid: vec4<f32>,
    lights: array<vec4<f32>, 96>,
    dyn_lights: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> u: Scene;
@group(0) @binding(1) var walls: texture_2d_array<f32>;
@group(0) @binding(2) var wall_sampler: sampler;
@group(0) @binding(3) var grid_tex: texture_2d<u32>;
@group(0) @binding(4) var list_tex: texture_2d<u32>;
@group(0) @binding(5) var atlas: texture_2d<f32>;
@group(0) @binding(6) var atlas_sampler: sampler;
@group(0) @binding(7) var weapon_atlas: texture_2d<f32>;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) layer: f32,
    @location(4) sid: f32,
};

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) @interpolate(flat) layer: f32,
    @location(4) @interpolate(flat) sid: f32,
    @location(5) depth: f32,
};

fn project(p: vec3<f32>) -> vec4<f32> {
    let v = p.xy - u.eye.xy;
    let d = dot(v, u.basis.xy);
    let r = dot(v, u.basis.zw);
    let near = u.proj.z;
    let far = u.proj.w;
    return vec4<f32>(r * u.proj.x, (p.z - u.eye.z) * u.proj.y, far * (d - near) / (far - near), d);
}

@vertex
fn vs_world(i: VIn) -> VOut {
    var o: VOut;
    o.clip = project(i.pos);
    o.world = i.pos;
    o.uv = i.uv;
    o.normal = i.normal;
    o.layer = i.layer;
    o.sid = i.sid;
    o.depth = o.clip.w;
    return o;
}

fn blocks(x: i32, y: i32) -> bool {
    let w = i32(u.grid.x);
    let h = i32(u.grid.y);
    if (x < 0 || y < 0 || x >= w || y >= h) {
        return true;
    }
    return textureLoad(grid_tex, vec2<i32>(x, y), 0).r != 0u;
}

// Grid DDA from a to b: false if a blocking tile lies between (the tiles of a and b never block).
fn visible(a: vec2<f32>, b: vec2<f32>) -> bool {
    var t = vec2<i32>(floor(a));
    let e = vec2<i32>(floor(b));
    let d = b - a;
    let s = vec2<i32>(select(-1, 1, d.x > 0.0), select(-1, 1, d.y > 0.0));
    let big = 1e9;
    let dd = vec2<f32>(select(abs(1.0 / d.x), big, d.x == 0.0), select(abs(1.0 / d.y), big, d.y == 0.0));
    var tm = vec2<f32>(
        select(select((a.x - f32(t.x)) * dd.x, (f32(t.x) + 1.0 - a.x) * dd.x, d.x > 0.0), big, d.x == 0.0),
        select(select((a.y - f32(t.y)) * dd.y, (f32(t.y) + 1.0 - a.y) * dd.y, d.y > 0.0), big, d.y == 0.0),
    );
    for (var i = 0; i < 20; i = i + 1) {
        if (t.x == e.x && t.y == e.y) {
            return true;
        }
        if (tm.x < tm.y) {
            t.x = t.x + s.x;
            tm.x = tm.x + dd.x;
        } else {
            t.y = t.y + s.y;
            tm.y = tm.y + dd.y;
        }
        if ((t.x != e.x || t.y != e.y) && blocks(t.x, t.y)) {
            return false;
        }
    }
    return true;
}

fn light_id(tile: vec2<i32>, k: u32) -> u32 {
    let texel = textureLoad(list_tex, vec2<i32>(tile.x * 3 + i32(k / 4u), tile.y), 0);
    let c = k % 4u;
    if (c == 0u) { return texel.r; }
    if (c == 1u) { return texel.g; }
    if (c == 2u) { return texel.b; }
    return texel.a;
}

fn shade(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let vertical = abs(n.z) < 0.5;
    let ceil = n.z < -0.5;
    // Wall points are looked up from the open tile in front of them.
    let q = select(p.xy, p.xy + n.xy * 0.02, vertical);
    var lum = u.misc.z * select(1.0, 0.8, ceil);
    let tile = vec2<i32>(floor(q));
    let inside = tile.x >= 0 && tile.y >= 0 && tile.x < i32(u.grid.x) && tile.y < i32(u.grid.y);
    if (inside) {
        for (var k = 0u; k < PER_TILE; k = k + 1u) {
            let id = light_id(tile, k);
            if (id == 255u || id >= MAX_LIGHTS) {
                break;
            }
            let l = u.lights[id];
            if (l.w <= 0.0) {
                continue;
            }
            let e = l.xy - q;
            let h2 = dot(e, e);
            let window = 1.0 - smoothstep(RANGE - 2.0, RANGE, sqrt(h2));
            if (window <= 0.0) {
                continue;
            }
            var a = 0.0;
            if (vertical) {
                let front = dot(e, n.xy);
                if (front <= 0.0) {
                    continue;
                }
                let dz = l.z - p.z;
                let d2 = h2 + dz * dz;
                a = front / (sqrt(d2) * (1.0 + FALLOFF * d2));
            } else if (!ceil) {
                let z = l.z;
                let d2 = h2 + z * z;
                a = z / sqrt(d2) / (1.0 + FALLOFF * d2);
            } else {
                let z = max(0.1, 1.0 - l.z);
                let d2 = h2 + z * z;
                a = (0.3 + 0.7 * z / sqrt(d2)) / (1.0 + FALLOFF * d2);
            }
            if (a > 0.0 && visible(q, l.xy)) {
                lum = lum + l.w * a * window;
            }
        }
    }
    let nd = i32(u.grid.z);
    for (var j = 0; j < 4; j = j + 1) {
        if (j >= nd) {
            break;
        }
        let dl = u.dyn_lights[j];
        let e = dl.xy - p.xy;
        let h2 = dot(e, e);
        let r2 = dl.z * dl.z;
        if (h2 >= r2) {
            continue;
        }
        let ez = DYN_Z - p.z;
        let d2 = h2 + ez * ez;
        let d = max(sqrt(d2), 1e-3);
        let dt = select(abs(ez) / d, dot(e, n.xy) / d, vertical);
        if (dt <= 0.0) {
            continue;
        }
        lum = lum + dl.w * dt * (1.0 - h2 / r2) / (1.0 + FALLOFF * d2);
    }
    return lum;
}

const DEPTH_RANGE: f32 = 64.0;

fn pack_depth(d: f32) -> vec2<f32> {
    let t = clamp(d / DEPTH_RANGE, 0.0, 1.0) * 255.0;
    return vec2<f32>(floor(t) / 255.0, fract(t));
}

fn tone(x: f32) -> f32 {
    return 1.0 - exp(-1.4 * max(x, 0.0));
}

fn fog(depth: f32) -> f32 {
    return exp(-u.grid.w * max(depth, 0.0));
}

@fragment
fn fs_world(i: VOut) -> @location(0) vec4<f32> {
    var layer = i32(i.layer + 0.5);
    if (layer == LAYER_SWITCH && u.misc.y > 0.5) {
        layer = LAYER_SWITCH_ON;
    }
    let s = textureSample(walls, wall_sampler, i.uv, layer);
    let n = normalize(i.normal);
    let lit = s.r * shade(i.world, n) + s.g * 3.0;
    let v = tone(lit) * fog(i.depth);
    let z = pack_depth(i.depth);
    return vec4<f32>(v, i.sid / 255.0, z.x, z.y);
}

// Billboards: the atlas grey, unlit; layer >= 1 marks a lamp fixture whose bulb glows with `layer - 1`.
@fragment
fn fs_sprite(i: VOut) -> @location(0) vec4<f32> {
    let s = textureSample(atlas, atlas_sampler, i.uv);
    if (s.a < 0.5) {
        discard;
    }
    var v = s.r;
    if (i.layer >= 1.0 && v > 0.85) {
        v = mix(0.18, 1.0, clamp(i.layer - 1.0, 0.0, 1.0));
    }
    // Far figures sink into the dark like the walls behind them, but slower: they stay readable silhouettes.
    v = v * mix(1.0, fog(i.depth), 0.7);
    let z = pack_depth(i.depth);
    return vec4<f32>(v, i.sid / 255.0, z.x, z.y);
}

// Lamp glow: additive halo, layer = strength.
@fragment
fn fs_glow(i: VOut) -> @location(0) vec4<f32> {
    let r = length(i.uv * 2.0 - vec2<f32>(1.0, 1.0));
    let g = max(0.0, 1.0 - r);
    return vec4<f32>(g * g * i.layer, 0.0, 0.0, 0.0);
}

struct WOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) light: f32,
};

// The weapon: vertices already in clip space (z 0, the nearest depth), layer = brightness.
@vertex
fn vs_screen(i: VIn) -> WOut {
    var o: WOut;
    o.clip = vec4<f32>(i.pos.xy, 0.0, 1.0);
    o.uv = i.uv;
    o.light = i.layer;
    return o;
}

@fragment
fn fs_weapon(i: WOut) -> @location(0) vec4<f32> {
    let s = textureSample(weapon_atlas, atlas_sampler, i.uv);
    if (s.a < 0.5) {
        discard;
    }
    let z = pack_depth(0.15);
    return vec4<f32>(s.r * i.light, 30.0 / 255.0, z.x, z.y);
}
