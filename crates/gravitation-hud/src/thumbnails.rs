//! CPU-rasterized 64×64 3D celestial thumbnails for the native `egui` spawn dock.
//!
//! Textured bodies (Sun, Moon, and all 8 planets) sample the exact same embedded NASA
//! equirectangular maps used by the 3D `wgpu` renderer, shaded with directional sunlight,
//! Fresnel atmosphere rims, and true 3D tilted rings for Saturn and Uranus. Stars,
//! compact remnants, black holes, and the atomic clock probe use procedural astrophysical
//! renders so every dock button immediately conveys the object's look.

use std::collections::HashMap;
use std::sync::OnceLock;

use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use gravitation_render_wgpu::{decode_all_atlas_layers, PlanetTextureId};
use gravitation_sim::dock_catalog;
use gravitation_sim::gravitation_core::BodyKind;

/// Square resolution in pixels for each rendered celestial dock thumbnail.
pub const THUMBNAIL_SIZE: usize = 64;

const LAYER_W: u32 = 128;
const LAYER_H: u32 = 64;

static CACHED_ATLAS_LAYERS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();

fn cached_atlas_layers() -> &'static [Vec<u8>] {
    CACHED_ATLAS_LAYERS
        .get_or_init(|| decode_all_atlas_layers(LAYER_W, LAYER_H).unwrap_or_default())
        .as_slice()
}

/// Lazily-uploaded GPU texture cache of 64×64 thumbnails for every spawnable `BodyKind`.
#[derive(Default)]
pub struct BodyThumbnailAtlas {
    handles: HashMap<BodyKind, TextureHandle>,
}

impl std::fmt::Debug for BodyThumbnailAtlas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BodyThumbnailAtlas")
            .field("count", &self.handles.len())
            .finish_non_exhaustive()
    }
}

impl BodyThumbnailAtlas {
    /// Decode NASA layers once and upload all 18 dock thumbnails into `egui`'s texture atlas.
    pub fn ensure_loaded(&mut self, ctx: &Context) {
        if !self.handles.is_empty() {
            return;
        }
        let layers = cached_atlas_layers();
        for entry in dock_catalog() {
            let image = render_body_thumbnail(entry.kind, layers);
            let handle = ctx.load_texture(
                format!("gravitation_body_thumb_{:?}", entry.kind),
                image,
                TextureOptions::LINEAR,
            );
            self.handles.insert(entry.kind, handle);
        }
    }

    pub fn texture_id(&self, kind: BodyKind) -> Option<egui::TextureId> {
        self.handles.get(&kind).map(TextureHandle::id)
    }
}

/// Render a single 64×64 RGBA thumbnail for `kind` using decoded NASA `atlas_layers`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn render_body_thumbnail(kind: BodyKind, atlas_layers: &[Vec<u8>]) -> ColorImage {
    let mut pixels = vec![Color32::TRANSPARENT; THUMBNAIL_SIZE * THUMBNAIL_SIZE];
    let inv_half = 2.0 / THUMBNAIL_SIZE as f32;

    for py in 0..THUMBNAIL_SIZE {
        let ny = 1.0 - (py as f32 + 0.5) * inv_half; // +1 top, -1 bottom
        for px in 0..THUMBNAIL_SIZE {
            let nx = (px as f32 + 0.5) * inv_half - 1.0; // -1 left, +1 right
            let rgba = shade_body_pixel(kind, nx, ny, atlas_layers);
            pixels[py * THUMBNAIL_SIZE + px] = Color32::from_rgba_unmultiplied(
                to_u8(rgba[0]),
                to_u8(rgba[1]),
                to_u8(rgba[2]),
                to_u8(rgba[3]),
            );
        }
    }

    ColorImage::new([THUMBNAIL_SIZE, THUMBNAIL_SIZE], pixels)
}

fn shade_body_pixel(kind: BodyKind, nx: f32, ny: f32, layers: &[Vec<u8>]) -> [f32; 4] {
    match kind {
        BodyKind::Sun => shade_sun(nx, ny, layers),
        BodyKind::BlueGiant => shade_glowing_star(
            nx,
            ny,
            0.54,
            [0.86, 0.94, 1.0],
            [0.24, 0.60, 1.0],
            [0.10, 0.36, 0.98],
            true,
            0.0,
        ),
        BodyKind::RedDwarf => shade_glowing_star(
            nx,
            ny,
            0.54,
            [1.0, 0.72, 0.42],
            [0.95, 0.25, 0.14],
            [0.72, 0.12, 0.08],
            false,
            0.22,
        ),
        BodyKind::WhiteDwarf => shade_white_dwarf(nx, ny),
        BodyKind::NeutronStar => {
            shade_compact_dipole(nx, ny, 0.26, [0.82, 0.98, 1.0], [0.16, 0.76, 1.0], false)
        }
        BodyKind::Pulsar => {
            shade_compact_dipole(nx, ny, 0.24, [0.88, 1.0, 1.0], [0.18, 0.88, 1.0], true)
        }
        BodyKind::Magnetar => shade_magnetar(nx, ny),
        BodyKind::BlackHole => shade_black_hole(nx, ny),
        BodyKind::AtomicClockProbe => shade_atomic_clock_probe(nx, ny),
        BodyKind::Saturn => shade_saturn(nx, ny, layers),
        BodyKind::Uranus => shade_uranus(nx, ny, layers),
        BodyKind::Earth => shade_earth(nx, ny, layers),
        BodyKind::Mercury => shade_textured_planet(
            nx,
            ny,
            0.72,
            layers,
            PlanetTextureId::Mercury,
            0.22,
            None,
            [0.72, 0.66, 0.60],
        ),
        BodyKind::Venus => shade_textured_planet(
            nx,
            ny,
            0.72,
            layers,
            PlanetTextureId::Venus,
            0.35,
            Some([0.96, 0.82, 0.50]),
            [0.91, 0.79, 0.54],
        ),
        BodyKind::Moon => shade_textured_planet(
            nx,
            ny,
            0.70,
            layers,
            PlanetTextureId::Moon,
            0.15,
            None,
            [0.78, 0.80, 0.84],
        ),
        BodyKind::Mars => shade_textured_planet(
            nx,
            ny,
            0.72,
            layers,
            PlanetTextureId::Mars,
            0.40,
            Some([0.95, 0.52, 0.30]),
            [0.86, 0.43, 0.27],
        ),
        BodyKind::Jupiter => shade_textured_planet(
            nx,
            ny,
            0.75,
            layers,
            PlanetTextureId::Jupiter,
            0.12,
            Some([0.94, 0.74, 0.52]),
            [0.86, 0.66, 0.45],
        ),
        BodyKind::Neptune => shade_textured_planet(
            nx,
            ny,
            0.73,
            layers,
            PlanetTextureId::Neptune,
            0.30,
            Some([0.36, 0.62, 1.0]),
            [0.28, 0.49, 0.98],
        ),
        BodyKind::Io => shade_procedural_moon(
            nx,
            ny,
            0.68,
            [0.95, 0.85, 0.28],
            [0.72, 0.36, 0.12],
            None,
            true,
        ),
        BodyKind::Europa => shade_procedural_moon(
            nx,
            ny,
            0.68,
            [0.93, 0.91, 0.86],
            [0.56, 0.35, 0.22],
            None,
            false,
        ),
        BodyKind::Ganymede => shade_procedural_moon(
            nx,
            ny,
            0.70,
            [0.74, 0.70, 0.64],
            [0.34, 0.30, 0.26],
            None,
            false,
        ),
        BodyKind::Callisto => shade_procedural_moon(
            nx,
            ny,
            0.68,
            [0.42, 0.38, 0.34],
            [0.22, 0.20, 0.18],
            None,
            false,
        ),
        BodyKind::Titan => shade_procedural_moon(
            nx,
            ny,
            0.70,
            [0.90, 0.66, 0.30],
            [0.70, 0.44, 0.16],
            Some([0.96, 0.66, 0.24]),
            false,
        ),
        BodyKind::Nebula => shade_nebula(nx, ny),
        BodyKind::Protostar => shade_protostar(nx, ny),
        BodyKind::Custom => shade_textured_planet(
            nx,
            ny,
            0.68,
            layers,
            PlanetTextureId::FallbackWhite,
            0.0,
            Some([0.65, 0.80, 1.0]),
            [0.85, 0.88, 0.94],
        ),
    }
}

fn shade_sun(nx: f32, ny: f32, layers: &[Vec<u8>]) -> [f32; 4] {
    let r = nx.hypot(ny);
    let sr = 0.56;
    let halo = (1.0 - ((r - sr) / 0.44).clamp(0.0, 1.0)).powf(2.1) * 0.72;
    let mut out = [1.0 * halo, 0.62 * halo, 0.14 * halo, halo];

    let mask = smoothstep(sr + 0.035, sr - 0.035, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let (u, v) = sphere_uv(sx, sy, sz, 0.18);
        let tex = sample_layer(layers, PlanetTextureId::Sun, u, v, [1.0, 0.85, 0.46]);
        let tex_lum = 0.299 * tex[0] + 0.587 * tex[1] + 0.114 * tex[2];
        let tex_mod = 0.86 + 0.24 * tex_lum;
        let mu = sz.max(0.02).powf(0.55);
        let limb = 0.52 + 0.48 * mu;
        let col = [
            (lerp(0.94, 1.0, mu) * tex_mod * (0.82 + 0.24 * limb)).clamp(0.0, 1.0),
            (lerp(0.42, 0.92, mu) * tex_mod * (0.76 + 0.30 * limb)).clamp(0.0, 1.0),
            (lerp(0.08, 0.68, mu * mu) * tex_mod * (0.70 + 0.34 * limb)).clamp(0.0, 1.0),
        ];
        out = blend_over(out, [col[0], col[1], col[2], mask]);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn shade_glowing_star(
    nx: f32,
    ny: f32,
    sr: f32,
    core_col: [f32; 3],
    mid_col: [f32; 3],
    halo_col: [f32; 3],
    four_point: bool,
    spot_strength: f32,
) -> [f32; 4] {
    let r = nx.hypot(ny);
    let mut halo = (1.0 - ((r - sr) / 0.46).clamp(0.0, 1.0)).powf(2.0) * 0.78;
    if four_point {
        let sx = (1.0 - (ny.abs() / 0.08).clamp(0.0, 1.0)) * (1.0 - r.clamp(0.0, 1.0));
        let sy = (1.0 - (nx.abs() / 0.08).clamp(0.0, 1.0)) * (1.0 - r.clamp(0.0, 1.0));
        halo = (halo + (sx + sy) * 0.32).clamp(0.0, 1.0);
    }
    let mut out = [
        halo_col[0] * halo,
        halo_col[1] * halo,
        halo_col[2] * halo,
        halo,
    ];

    let mask = smoothstep(sr + 0.035, sr - 0.035, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let gran = 0.5
            + 0.28 * (sx * 11.0 + sy * 7.0).sin()
            + 0.22 * (sy * 13.0 - sx * 9.0 + sz * 5.0).cos();
        let spot = (gran - 0.25).clamp(0.0, 1.0);
        let t = (sz.powf(0.55) * 0.85 + 0.15 * gran).clamp(0.0, 1.0);
        let darken = 1.0 - spot_strength * (1.0 - spot);
        let col = [
            lerp(mid_col[0], core_col[0], t) * darken,
            lerp(mid_col[1], core_col[1], t) * darken,
            lerp(mid_col[2], core_col[2], t) * darken,
        ];
        out = blend_over(out, [col[0], col[1], col[2], mask]);
    }
    out
}

fn shade_white_dwarf(nx: f32, ny: f32) -> [f32; 4] {
    let r = nx.hypot(ny);
    let halo = (1.0 - (r / 0.92).clamp(0.0, 1.0)).powf(2.6) * 0.85;
    let spike_h = (1.0 - (ny.abs() / 0.065).clamp(0.0, 1.0)).powf(1.8)
        * (1.0 - (nx.abs() / 0.95).clamp(0.0, 1.0));
    let spike_v = (1.0 - (nx.abs() / 0.065).clamp(0.0, 1.0)).powf(1.8)
        * (1.0 - (ny.abs() / 0.95).clamp(0.0, 1.0));
    let spikes = (spike_h + spike_v).clamp(0.0, 1.0) * 0.72;
    let core = smoothstep(0.38, 0.24, r);
    let a = (halo + spikes + core).clamp(0.0, 1.0);
    [
        (0.68 * halo + 0.88 * spikes + core).clamp(0.0, 1.0),
        (0.84 * halo + 0.95 * spikes + core).clamp(0.0, 1.0),
        (1.0 * halo + spikes + core).clamp(0.0, 1.0),
        a,
    ]
}

fn shade_compact_dipole(
    nx: f32,
    ny: f32,
    core_r: f32,
    core_col: [f32; 3],
    accent_col: [f32; 3],
    with_beams: bool,
) -> [f32; 4] {
    let r = nx.hypot(ny);
    let halo = (1.0 - (r / 0.85).clamp(0.0, 1.0)).powf(2.8) * 0.78;
    let mut out = [
        accent_col[0] * halo,
        accent_col[1] * halo,
        accent_col[2] * halo,
        halo,
    ];

    // Subtle dipole field arcs on left and right.
    for side in [-1.0_f32, 1.0_f32] {
        let dx = nx - side * 0.38;
        let arc_r = dx.hypot(ny * 1.15);
        let arc = (1.0 - ((arc_r - 0.32).abs() / 0.045).clamp(0.0, 1.0)) * 0.45;
        if arc > 0.0 {
            out = add_glow(out, accent_col, arc);
        }
    }

    if with_beams {
        let (sa, ca) = (-0.65_f32).sin_cos();
        let along = nx * ca + ny * sa;
        let perp = (-nx * sa + ny * ca).abs();
        let beam_half_w = 0.035 + along.abs() * 0.24;
        let beam =
            smoothstep(beam_half_w, 0.0, perp) * (1.0 - (along.abs() / 0.98).clamp(0.0, 1.0));
        out = add_glow(out, [0.42, 0.96, 1.0], beam * 0.92);
    }

    let core = smoothstep(core_r + 0.05, core_r - 0.04, r);
    blend_over(out, [core_col[0], core_col[1], core_col[2], core])
}

fn shade_magnetar(nx: f32, ny: f32) -> [f32; 4] {
    let r = nx.hypot(ny);
    let halo = (1.0 - (r / 0.92).clamp(0.0, 1.0)).powf(2.4) * 0.78;
    let mut out = [0.76 * halo, 0.16 * halo, 0.92 * halo, halo];

    for side in [-1.0_f32, 1.0_f32] {
        let dx = nx - side * 0.36;
        let arc_r = dx.hypot(ny * 1.05);
        let loop_a = (1.0 - ((arc_r - 0.35).abs() / 0.055).clamp(0.0, 1.0)) * 0.72;
        if loop_a > 0.0 {
            let col = if side < 0.0 {
                [1.0, 0.32, 0.88]
            } else {
                [0.98, 0.65, 0.28]
            };
            out = add_glow(out, col, loop_a);
        }
    }

    let core = smoothstep(0.30, 0.18, r);
    blend_over(out, [1.0, 0.88, 1.0, core])
}

fn shade_black_hole(nx: f32, ny: f32) -> [f32; 4] {
    let r = nx.hypot(ny);
    let (st, ct) = (-0.34_f32).sin_cos();
    let rx = nx * ct - ny * st;
    let ry = nx * st + ny * ct;

    let mut out = [0.0_f32; 4];

    // Twin electric-cyan polar relativistic jets.
    let jet_w = 0.032 + ry.abs() * 0.055;
    let jet = smoothstep(jet_w, 0.0, rx.abs())
        * smoothstep(0.24, 0.42, ry.abs())
        * (1.0 - (ry.abs() / 0.98).clamp(0.0, 1.0));
    out = add_glow(out, [0.22, 0.88, 1.0], jet * 0.88);

    // Gravitational lensing halo arch over the event horizon.
    let lens_r = (r - 0.35).abs();
    let lens = (1.0 - (lens_r / 0.13).clamp(0.0, 1.0)).powf(2.0) * 0.58;
    out = add_glow(out, [1.0, 0.62, 0.22], lens);

    // Back half of tilted Kerr accretion disk.
    let disk_r = rx.hypot(ry * 3.15);
    let disk_mask = smoothstep(0.28, 0.36, disk_r) * smoothstep(0.96, 0.72, disk_r);
    let doppler = 0.72 + 0.38 * (-rx).clamp(-1.0, 1.0);
    let swirl = 0.82 + 0.18 * (disk_r * 24.0 + rx * 4.0).sin();
    let disk_t = (1.0 - ((disk_r - 0.34) / 0.60).clamp(0.0, 1.0)).powf(0.8);
    let disk_col = [
        (lerp(0.85, 1.0, disk_t) * doppler * swirl).clamp(0.0, 1.0),
        (lerp(0.22, 0.82, disk_t) * doppler * swirl).clamp(0.0, 1.0),
        (lerp(0.04, 0.40, disk_t) * doppler).clamp(0.0, 1.0),
    ];

    if ry >= 0.0 && disk_mask > 0.0 {
        out = blend_over(out, [disk_col[0], disk_col[1], disk_col[2], disk_mask]);
    }

    // Event horizon pitch-black shadow.
    let shadow = smoothstep(0.305, 0.265, r);
    out = blend_over(out, [0.01, 0.01, 0.02, shadow]);

    // Razor-sharp blazing photon ring at 1.5 r_s.
    let photon = (1.0 - ((r - 0.315).abs() / 0.032).clamp(0.0, 1.0)).powf(1.5);
    out = add_glow(out, [1.0, 0.88, 0.56], photon * 0.95);

    // Front half of accretion disk crossing over the shadow.
    if ry < 0.0 && disk_mask > 0.0 {
        out = blend_over(out, [disk_col[0], disk_col[1], disk_col[2], disk_mask]);
    }

    out
}

#[allow(clippy::cast_possible_truncation)]
fn shade_atomic_clock_probe(nx: f32, ny: f32) -> [f32; 4] {
    let r = nx.hypot(ny);
    let mut out = [0.0_f32; 4];

    // Subtle emerald atomic phase ring.
    let ring = (1.0 - ((r - 0.72).abs() / 0.05).clamp(0.0, 1.0)) * 0.55;
    out = add_glow(out, [0.38, 1.0, 0.72], ring);

    // Twin blue solar wing panels.
    if ny.abs() < 0.16 && nx.abs() > 0.24 && nx.abs() < 0.86 {
        let cell = if ((nx * 14.0).floor() as i32) % 2 == 0 {
            1.0
        } else {
            0.84
        };
        out = blend_over(out, [0.16 * cell, 0.54 * cell, 0.96 * cell, 1.0]);
    }

    // Metallic octagonal bus + glowing cyan core beacon.
    let body = smoothstep(0.28, 0.22, nx.abs().max(ny.abs() * 0.95));
    out = blend_over(out, [0.76, 0.84, 0.92, body]);
    let beacon = smoothstep(0.14, 0.06, r);
    out = blend_over(out, [0.46, 1.0, 0.78, beacon]);

    out
}

fn shade_earth(nx: f32, ny: f32, layers: &[Vec<u8>]) -> [f32; 4] {
    let sr = 0.72;
    let r = nx.hypot(ny);
    let atmo_halo = (1.0 - ((r - sr) / 0.20).clamp(0.0, 1.0)).powf(2.4) * 0.52;
    let mut out = [
        0.22 * atmo_halo,
        0.62 * atmo_halo,
        1.0 * atmo_halo,
        atmo_halo,
    ];

    let mask = smoothstep(sr + 0.03, sr - 0.03, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let (u, v) = sphere_uv(sx, sy, sz, 0.42);
        let base = sample_layer(layers, PlanetTextureId::Earth, u, v, [0.18, 0.46, 0.88]);
        let clouds = sample_layer(
            layers,
            PlanetTextureId::EarthClouds,
            (u + 0.23).rem_euclid(1.0),
            v,
            [0.0, 0.0, 0.0],
        );
        let cloud_a = clouds[0] * 0.58;
        let albedo = [
            lerp(base[0], 0.96, cloud_a),
            lerp(base[1], 0.97, cloud_a),
            lerp(base[2], 1.0, cloud_a),
        ];

        let light = sun_diffuse(sx, sy, sz);
        let fresnel = (1.0 - sz).powf(2.8) * 0.72;
        let spec = ocean_specular(sx, sy, sz) * (1.0 - cloud_a) * 0.28;
        let col = [
            (albedo[0] * light + 0.28 * fresnel + spec).clamp(0.0, 1.0),
            (albedo[1] * light + 0.66 * fresnel + spec).clamp(0.0, 1.0),
            (albedo[2] * light + 1.0 * fresnel + spec).clamp(0.0, 1.0),
        ];
        out = blend_over(out, [col[0], col[1], col[2], mask]);
    }
    out
}

fn shade_saturn(nx: f32, ny: f32, layers: &[Vec<u8>]) -> [f32; 4] {
    let sr = 0.45;
    let r = nx.hypot(ny);
    let (st, ct) = (-0.31_f32).sin_cos(); // -18 deg roll
    let rx = nx * ct - ny * st;
    let ry = nx * st + ny * ct;

    let ring_r = rx.hypot(ry * 2.55); // ~23 deg tilt
    let in_ring = smoothstep(0.55, 0.58, ring_r) * smoothstep(0.99, 0.95, ring_r);
    let cassini = 1.0 - 0.85 * smoothstep(0.045, 0.0, (ring_r - 0.80).abs());
    let ring_bands = 0.78 + 0.22 * (ring_r * 42.0).sin();
    let ring_alpha = (in_ring * cassini * 0.88).clamp(0.0, 1.0);
    let ring_col = [
        (0.92 * ring_bands).clamp(0.0, 1.0),
        (0.83 * ring_bands).clamp(0.0, 1.0),
        (0.64 * ring_bands).clamp(0.0, 1.0),
    ];

    let mut out = [0.0_f32; 4];
    if ry >= 0.0 && ring_alpha > 0.0 {
        out = blend_over(out, [ring_col[0], ring_col[1], ring_col[2], ring_alpha]);
    }

    let mask = smoothstep(sr + 0.03, sr - 0.03, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let (u, v) = sphere_uv(sx, sy, sz, 0.15);
        let albedo = sample_layer(layers, PlanetTextureId::Saturn, u, v, [0.90, 0.81, 0.58]);
        let light = sun_diffuse(sx, sy, sz);
        let rim = (1.0 - sz).powf(3.0) * 0.22;
        out = blend_over(
            out,
            [
                (albedo[0] * light + 0.95 * rim).clamp(0.0, 1.0),
                (albedo[1] * light + 0.84 * rim).clamp(0.0, 1.0),
                (albedo[2] * light + 0.58 * rim).clamp(0.0, 1.0),
                mask,
            ],
        );
    }

    if ry < 0.0 && ring_alpha > 0.0 {
        out = blend_over(out, [ring_col[0], ring_col[1], ring_col[2], ring_alpha]);
    }

    out
}

fn shade_uranus(nx: f32, ny: f32, layers: &[Vec<u8>]) -> [f32; 4] {
    let sr = 0.48;
    let r = nx.hypot(ny);
    // Nearly vertical pole-to-pole ring plane matching Uranus's 97.77 deg axial tilt.
    let (st, ct) = (1.39_f32).sin_cos();
    let rx = nx * ct - ny * st;
    let ry = nx * st + ny * ct;

    let ring_r = rx.hypot(ry * 2.8);
    let in_ring = smoothstep(0.66, 0.70, ring_r) * smoothstep(0.95, 0.90, ring_r);
    let ring_alpha = (in_ring * 0.62).clamp(0.0, 1.0);
    let ring_col = [0.68, 0.90, 0.96];

    let mut out = [0.0_f32; 4];
    if ry >= 0.0 && ring_alpha > 0.0 {
        out = blend_over(out, [ring_col[0], ring_col[1], ring_col[2], ring_alpha]);
    }

    let mask = smoothstep(sr + 0.03, sr - 0.03, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let (u, v) = sphere_uv(sx, sy, sz, 0.25);
        let albedo = sample_layer(layers, PlanetTextureId::Uranus, u, v, [0.56, 0.87, 0.92]);
        let light = sun_diffuse(sx, sy, sz);
        let rim = (1.0 - sz).powf(2.8) * 0.35;
        out = blend_over(
            out,
            [
                (albedo[0] * light + 0.56 * rim).clamp(0.0, 1.0),
                (albedo[1] * light + 0.88 * rim).clamp(0.0, 1.0),
                (albedo[2] * light + 0.95 * rim).clamp(0.0, 1.0),
                mask,
            ],
        );
    }

    if ry < 0.0 && ring_alpha > 0.0 {
        out = blend_over(out, [ring_col[0], ring_col[1], ring_col[2], ring_alpha]);
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn shade_textured_planet(
    nx: f32,
    ny: f32,
    sr: f32,
    layers: &[Vec<u8>],
    tex_id: PlanetTextureId,
    lon_offset: f32,
    atmo_rim: Option<[f32; 3]>,
    fallback_rgb: [f32; 3],
) -> [f32; 4] {
    let r = nx.hypot(ny);
    let mut out = [0.0_f32; 4];
    if let Some(rim_col) = atmo_rim {
        let halo = (1.0 - ((r - sr) / 0.16).clamp(0.0, 1.0)).powf(2.5) * 0.32;
        out = [
            rim_col[0] * halo,
            rim_col[1] * halo,
            rim_col[2] * halo,
            halo,
        ];
    }

    let mask = smoothstep(sr + 0.03, sr - 0.03, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let (u, v) = sphere_uv(sx, sy, sz, lon_offset);
        let albedo = sample_layer(layers, tex_id, u, v, fallback_rgb);
        let light = sun_diffuse(sx, sy, sz);
        let (rr, rg, rb) = if let Some(rim_col) = atmo_rim {
            let f = (1.0 - sz).powf(2.8) * 0.42;
            (rim_col[0] * f, rim_col[1] * f, rim_col[2] * f)
        } else {
            (0.0, 0.0, 0.0)
        };
        out = blend_over(
            out,
            [
                (albedo[0] * light + rr).clamp(0.0, 1.0),
                (albedo[1] * light + rg).clamp(0.0, 1.0),
                (albedo[2] * light + rb).clamp(0.0, 1.0),
                mask,
            ],
        );
    }
    out
}

fn shade_procedural_moon(
    nx: f32,
    ny: f32,
    sr: f32,
    base_col: [f32; 3],
    accent_col: [f32; 3],
    atmo_rim: Option<[f32; 3]>,
    volcanic: bool,
) -> [f32; 4] {
    let r = nx.hypot(ny);
    let mut out = [0.0_f32; 4];
    if let Some(rim_col) = atmo_rim {
        let halo = (1.0 - ((r - sr) / 0.18).clamp(0.0, 1.0)).powf(2.4) * 0.44;
        out = [
            rim_col[0] * halo,
            rim_col[1] * halo,
            rim_col[2] * halo,
            halo,
        ];
    }
    let mask = smoothstep(sr + 0.03, sr - 0.03, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let pat = 0.5
            + 0.30 * (sx * 9.0 + sy * 6.0 + sz * 4.0).sin()
            + 0.20 * (sy * 14.0 - sx * 11.0).cos();
        let t = pat.clamp(0.0, 1.0);
        let light = sun_diffuse(sx, sy, sz);
        let (mut cr, mut cg, mut cb) = (
            lerp(accent_col[0], base_col[0], t) * light,
            lerp(accent_col[1], base_col[1], t) * light,
            lerp(accent_col[2], base_col[2], t) * light,
        );
        if volcanic && pat > 0.86 {
            cr = (cr + 0.45).min(1.0);
            cg = (cg + 0.12).min(1.0);
        }
        if let Some(rim_col) = atmo_rim {
            let f = (1.0 - sz).powf(2.6) * 0.55;
            cr = (cr + rim_col[0] * f).min(1.0);
            cg = (cg + rim_col[1] * f).min(1.0);
            cb = (cb + rim_col[2] * f).min(1.0);
        }
        out = blend_over(out, [cr, cg, cb, mask]);
    }
    out
}

fn shade_nebula(nx: f32, ny: f32) -> [f32; 4] {
    let r = nx.hypot(ny);
    let swirl = 0.5 + 0.28 * (nx * 4.5 + ny * 3.8).sin() + 0.22 * (ny * 6.2 - nx * 5.1).cos();
    let ion = (0.5 + 0.5 * (nx * 3.2 - ny * 4.4).sin()).clamp(0.0, 1.0);
    let envelope = (1.0 - (r / 0.96).clamp(0.0, 1.0)).powf(1.35);
    let alpha = (envelope * (0.45 + 0.55 * swirl)).clamp(0.0, 1.0);
    if alpha <= 1e-4 {
        return [0.0; 4];
    }
    let cr = lerp(0.96, 0.30, ion) * (0.65 + 0.35 * swirl);
    let cg = lerp(0.36, 0.92, ion) * (0.55 + 0.45 * swirl);
    let cb = lerp(0.72, 1.0, ion);
    [
        cr.clamp(0.0, 1.0),
        cg.clamp(0.0, 1.0),
        cb.clamp(0.0, 1.0),
        alpha,
    ]
}

fn shade_protostar(nx: f32, ny: f32) -> [f32; 4] {
    let r = nx.hypot(ny);
    let sr = 0.52;
    let halo = (1.0 - ((r - sr) / 0.44).clamp(0.0, 1.0)).powf(2.0) * 0.72;
    let mut out = [0.95 * halo, 0.40 * halo, 0.22 * halo, halo];
    let mask = smoothstep(sr + 0.04, sr - 0.04, r);
    if mask > 0.0 {
        let sx = (nx / sr).clamp(-1.0, 1.0);
        let sy = (ny / sr).clamp(-1.0, 1.0);
        let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
        let turb = 0.5
            + 0.28 * (sx * 10.0 + sy * 8.0).sin()
            + 0.22 * (sy * 12.0 - sx * 9.0 + sz * 5.0).cos();
        let t = (sz.powf(0.55) * 0.72 + 0.28 * turb).clamp(0.0, 1.0);
        let col = [
            lerp(0.84, 1.0, t),
            lerp(0.28, 0.90, t),
            lerp(0.14, 0.58, t * t),
        ];
        out = blend_over(out, [col[0], col[1], col[2], mask]);
    }
    out
}

fn sun_diffuse(sx: f32, sy: f32, sz: f32) -> f32 {
    // Key light from upper-left front.
    let dot = (-0.54 * sx + 0.42 * sy + 0.728 * sz).max(0.0);
    0.16 + 0.94 * dot
}

fn ocean_specular(sx: f32, sy: f32, sz: f32) -> f32 {
    // Blinn-Phong half-vector between light and camera (+Z).
    let hx = -0.29_f32;
    let hy = 0.226_f32;
    let hz = 0.93_f32;
    (hx * sx + hy * sy + hz * sz).max(0.0).powf(18.0)
}

fn sphere_uv(sx: f32, sy: f32, sz: f32, lon_offset: f32) -> (f32, f32) {
    let u = (sx.atan2(sz) / std::f32::consts::TAU + 0.5 + lon_offset).rem_euclid(1.0);
    let v = (0.5 - sy.clamp(-1.0, 1.0).asin() / std::f32::consts::PI).clamp(0.0, 1.0);
    (u, v)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn sample_layer(
    layers: &[Vec<u8>],
    id: PlanetTextureId,
    u: f32,
    v: f32,
    fallback: [f32; 3],
) -> [f32; 3] {
    let Some(data) = layers.get(id as usize) else {
        return fallback;
    };
    let expected = (LAYER_W * LAYER_H * 4) as usize;
    if data.len() < expected {
        return fallback;
    }

    let fx = u.rem_euclid(1.0) * (LAYER_W - 1) as f32;
    let fy = v.clamp(0.0, 1.0) * (LAYER_H - 1) as f32;
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1) % LAYER_W;
    let y1 = (y0 + 1).min(LAYER_H - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let read = |x: u32, y: u32| -> [f32; 3] {
        let i = ((y * LAYER_W + x) * 4) as usize;
        [
            f32::from(data[i]) / 255.0,
            f32::from(data[i + 1]) / 255.0,
            f32::from(data[i + 2]) / 255.0,
        ]
    };
    let c00 = read(x0, y0);
    let c10 = read(x1, y0);
    let c01 = read(x0, y1);
    let c11 = read(x1, y1);

    [
        lerp(lerp(c00[0], c10[0], tx), lerp(c01[0], c11[0], tx), ty),
        lerp(lerp(c00[1], c10[1], tx), lerp(c01[1], c11[1], tx), ty),
        lerp(lerp(c00[2], c10[2], tx), lerp(c01[2], c11[2], tx), ty),
    ]
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend_over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let sa = src[3].clamp(0.0, 1.0);
    let da = dst[3].clamp(0.0, 1.0);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return [0.0; 4];
    }
    [
        (src[0] * sa + dst[0] * da * (1.0 - sa)) / out_a,
        (src[1] * sa + dst[1] * da * (1.0 - sa)) / out_a,
        (src[2] * sa + dst[2] * da * (1.0 - sa)) / out_a,
        out_a,
    ]
}

fn add_glow(dst: [f32; 4], rgb: [f32; 3], alpha: f32) -> [f32; 4] {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 1e-5 {
        return dst;
    }
    let out_a = (dst[3] + a).clamp(0.0, 1.0);
    [
        (dst[0] * dst[3] + rgb[0] * a).clamp(0.0, 1.0) / out_a.max(1e-5),
        (dst[1] * dst[3] + rgb[1] * a).clamp(0.0, 1.0) / out_a.max(1e-5),
        (dst[2] * dst[3] + rgb[2] * a).clamp(0.0, 1.0) / out_a.max(1e-5),
        out_a,
    ]
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}
