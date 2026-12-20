//! Embedded NASA 2K planetary texture array (`texture_2d_array`) with safe Rust mipmap generation.

use image::imageops::FilterType;

const SUN_JPG: &[u8] = include_bytes!("../../../assets/textures/sun.jpg");
const MERCURY_JPG: &[u8] = include_bytes!("../../../assets/textures/mercury.jpg");
const EARTH_JPG: &[u8] = include_bytes!("../../../assets/textures/earth.jpg");
const EARTH_CLOUDS_JPG: &[u8] = include_bytes!("../../../assets/textures/earth_clouds.jpg");
const MOON_JPG: &[u8] = include_bytes!("../../../assets/textures/moon.jpg");
const JUPITER_JPG: &[u8] = include_bytes!("../../../assets/textures/jupiter.jpg");
const SATURN_JPG: &[u8] = include_bytes!("../../../assets/textures/saturn.jpg");
const VENUS_JPG: &[u8] = include_bytes!("../../../assets/textures/venus.jpg");
const MARS_JPG: &[u8] = include_bytes!("../../../assets/textures/mars.jpg");
const URANUS_JPG: &[u8] = include_bytes!("../../../assets/textures/uranus.jpg");
const NEPTUNE_JPG: &[u8] = include_bytes!("../../../assets/textures/neptune.jpg");

/// Number of layers in the planetary `texture_2d_array`.
pub const ATLAS_LAYER_COUNT: u32 = 12;

/// Layer index inside `PlanetTextureAtlas`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum PlanetTextureId {
    Sun = 0,
    Mercury = 1,
    Earth = 2,
    EarthClouds = 3,
    Moon = 4,
    Jupiter = 5,
    Saturn = 6,
    FallbackWhite = 7,
    Venus = 8,
    Mars = 9,
    Uranus = 10,
    Neptune = 11,
}

impl PlanetTextureId {
    pub fn from_texture_key(key: Option<&str>) -> i32 {
        match key {
            Some("sun") => Self::Sun as i32,
            Some("mercury") => Self::Mercury as i32,
            Some("earth") => Self::Earth as i32,
            Some("moon") => Self::Moon as i32,
            Some("jupiter") => Self::Jupiter as i32,
            Some("saturn") => Self::Saturn as i32,
            Some("venus") => Self::Venus as i32,
            Some("mars") => Self::Mars as i32,
            Some("uranus") => Self::Uranus as i32,
            Some("neptune") => Self::Neptune as i32,
            _ => -1,
        }
    }
}

/// One decoded mip level of RGBA8 pixel bytes.
#[derive(Debug, Clone)]
pub struct MipLevel {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Pure-Rust box-filter mipmap chain generator for an RGBA8 image.
pub fn generate_mipmaps_rgba8(width: u32, height: u32, base_rgba: Vec<u8>) -> Vec<MipLevel> {
    let mut levels = vec![MipLevel {
        width,
        height,
        rgba: base_rgba,
    }];

    while let Some(prev) = levels.last() {
        if prev.width <= 1 && prev.height <= 1 {
            break;
        }
        let next_w = (prev.width / 2).max(1);
        let next_h = (prev.height / 2).max(1);
        let mut next = vec![0_u8; (next_w * next_h * 4) as usize];

        for y in 0..next_h {
            let y0 = (y * 2).min(prev.height - 1);
            let y1 = (y0 + 1).min(prev.height - 1);
            for x in 0..next_w {
                let x0 = (x * 2).min(prev.width - 1);
                let x1 = (x0 + 1).min(prev.width - 1);

                let i00 = ((y0 * prev.width + x0) * 4) as usize;
                let i10 = ((y0 * prev.width + x1) * 4) as usize;
                let i01 = ((y1 * prev.width + x0) * 4) as usize;
                let i11 = ((y1 * prev.width + x1) * 4) as usize;
                let out_i = ((y * next_w + x) * 4) as usize;

                for c in 0..4 {
                    let sum = u32::from(prev.rgba[i00 + c])
                        + u32::from(prev.rgba[i10 + c])
                        + u32::from(prev.rgba[i01 + c])
                        + u32::from(prev.rgba[i11 + c]);
                    next[out_i + c] = u8::try_from((sum + 2) / 4).unwrap_or(255);
                }
            }
        }

        levels.push(MipLevel {
            width: next_w,
            height: next_h,
            rgba: next,
        });
    }

    levels
}

/// Decode one embedded JPEG into RGBA8 resized cleanly to `(target_w, target_h)`.
pub fn decode_layer_rgba8(bytes: &[u8], target_w: u32, target_h: u32) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
        .map_err(|err| format!("failed to decode embedded JPEG: {err}"))?;
    let resized = if img.width() == target_w && img.height() == target_h {
        img.to_rgba8()
    } else {
        img.resize_exact(target_w, target_h, FilterType::Triangle)
            .to_rgba8()
    };
    Ok(resized.into_raw())
}

/// Decode all 11 embedded NASA 2K textures (plus white fallback layer) at `(target_w, target_h)`.
pub fn decode_all_atlas_layers(target_w: u32, target_h: u32) -> Result<Vec<Vec<u8>>, String> {
    let sources: [&[u8]; 7] = [
        SUN_JPG,
        MERCURY_JPG,
        EARTH_JPG,
        EARTH_CLOUDS_JPG,
        MOON_JPG,
        JUPITER_JPG,
        SATURN_JPG,
    ];
    let mut layers = Vec::with_capacity(ATLAS_LAYER_COUNT as usize);
    for bytes in sources {
        layers.push(decode_layer_rgba8(bytes, target_w, target_h)?);
    }
    layers.push(vec![255_u8; (target_w * target_h * 4) as usize]);
    for bytes in [VENUS_JPG, MARS_JPG, URANUS_JPG, NEPTUNE_JPG] {
        layers.push(decode_layer_rgba8(bytes, target_w, target_h)?);
    }
    Ok(layers)
}

/// Single GPU `texture_2d_array<f32>` holding every NASA planetary map + full mip chain.
#[derive(Debug)]
pub struct PlanetTextureAtlas {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub width: u32,
    pub height: u32,
    pub mip_count: u32,
}

impl PlanetTextureAtlas {
    pub fn upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_w: u32,
        target_h: u32,
    ) -> Result<Self, String> {
        let layers = decode_all_atlas_layers(target_w, target_h)?;
        let max_dim = target_w.max(target_h).max(1);
        let mip_count = max_dim.bit_width();

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("nasa_planet_texture_array"),
            size: wgpu::Extent3d {
                width: target_w,
                height: target_h,
                depth_or_array_layers: ATLAS_LAYER_COUNT,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        for (layer_idx, base_rgba) in layers.into_iter().enumerate() {
            let mips = generate_mipmaps_rgba8(target_w, target_h, base_rgba);
            for (mip_idx, mip) in mips.into_iter().enumerate() {
                let mip_u32 = u32::try_from(mip_idx).unwrap_or(u32::MAX);
                if mip_u32 >= mip_count {
                    break;
                }
                let layer_u32 = u32::try_from(layer_idx).unwrap_or(0);
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: mip_u32,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: layer_u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &mip.rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(mip.width * 4),
                        rows_per_image: Some(mip.height),
                    },
                    wgpu::Extent3d {
                        width: mip.width,
                        height: mip.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("nasa_planet_texture_array_view"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            array_layer_count: Some(ATLAS_LAYER_COUNT),
            ..Default::default()
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nasa_planet_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        Ok(Self {
            texture,
            view,
            sampler,
            width: target_w,
            height: target_h,
            mip_count,
        })
    }
}
