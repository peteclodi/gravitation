//! Hardware-calibrated native quality tiers and progressive `< 30 FPS` degradation.

/// Native hardware tier calibrated for Fire HD 10, GTX 650 Ti Boost (2 GB), and GTX 1060 (3 GB).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum NativeQualityTier {
    Balanced = 1,
    High = 2,
    Ultra = 3,
}

impl NativeQualityTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced (Tier 1)",
            Self::High => "High (Tier 2)",
            Self::Ultra => "Ultra (Tier 3)",
        }
    }
}

/// Complete renderer quality configuration shared across Windows, Linux/Crostini, and Android.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct RenderQualitySettings {
    pub tier: NativeQualityTier,
    pub msaa_samples: u32,
    pub enable_hdr_bloom: bool,
    pub enable_gravitational_lensing: bool,
    pub enable_compute_particles: bool,
    pub max_particles: usize,
    pub spacetime_grid_segments: usize,
    pub render_scale: f32,
    pub bloom_mips: usize,
    pub bh_raymarch_steps: u32,
    pub show_spacetime_grid: bool,
    pub show_orbit_trails: bool,
    pub show_saturn_rings: bool,
    pub show_habitable_zone: bool,
    pub show_floating_labels: bool,
    pub exposure: f32,
    pub bloom_intensity: f32,
}

impl Default for RenderQualitySettings {
    fn default() -> Self {
        Self::for_tier(NativeQualityTier::High)
    }
}

impl RenderQualitySettings {
    /// Preset calibrated for each target hardware tier.
    /// Spacetime grid defaults to OFF per user preference.
    pub fn for_tier(tier: NativeQualityTier) -> Self {
        match tier {
            NativeQualityTier::Ultra => Self {
                tier,
                msaa_samples: 4,
                enable_hdr_bloom: true,
                enable_gravitational_lensing: true,
                enable_compute_particles: true,
                max_particles: 120_000,
                spacetime_grid_segments: 192,
                render_scale: 1.0,
                bloom_mips: 4,
                bh_raymarch_steps: 28,
                show_spacetime_grid: false,
                show_orbit_trails: true,
                show_saturn_rings: true,
                show_habitable_zone: true,
                show_floating_labels: true,
                exposure: 1.05,
                bloom_intensity: 0.42,
            },
            NativeQualityTier::High => Self {
                tier,
                msaa_samples: 1,
                enable_hdr_bloom: true,
                enable_gravitational_lensing: true,
                enable_compute_particles: true,
                max_particles: 25_000,
                spacetime_grid_segments: 128,
                render_scale: 0.90,
                bloom_mips: 3,
                bh_raymarch_steps: 18,
                show_spacetime_grid: false,
                show_orbit_trails: true,
                show_saturn_rings: true,
                show_habitable_zone: true,
                show_floating_labels: true,
                exposure: 1.05,
                bloom_intensity: 0.34,
            },
            NativeQualityTier::Balanced => Self {
                tier,
                msaa_samples: 1,
                enable_hdr_bloom: true,
                enable_gravitational_lensing: true,
                enable_compute_particles: true,
                max_particles: 10_000,
                spacetime_grid_segments: 64,
                render_scale: 0.75,
                bloom_mips: 2,
                bh_raymarch_steps: 12,
                show_spacetime_grid: false,
                show_orbit_trails: true,
                show_saturn_rings: true,
                show_habitable_zone: true,
                show_floating_labels: true,
                exposure: 1.05,
                bloom_intensity: 0.26,
            },
        }
    }

    /// Texture layer resolution for the shared NASA 2:1 equirectangular atlas.
    pub fn atlas_dimensions(&self) -> (u32, u32) {
        match self.tier {
            NativeQualityTier::Balanced => (1024, 512),
            NativeQualityTier::High | NativeQualityTier::Ultra => (2048, 1024),
        }
    }
}

/// Classify a `wgpu` adapter into the best calibrated tier and compute capability profile.
pub fn classify_adapter(
    name: &str,
    device_type: wgpu::DeviceType,
    backend: wgpu::Backend,
    limits: &wgpu::Limits,
) -> RenderQualitySettings {
    let lower = name.to_ascii_lowercase();

    let tier = if matches!(device_type, wgpu::DeviceType::Cpu)
        || [
            "mali",
            "adreno",
            "powervr",
            "swiftshader",
            "llvmpipe",
            "virgl",
            "software",
            "apple gpu",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        NativeQualityTier::Balanced
    } else if [
        "gtx 650",
        "gtx 660",
        "gtx 670",
        "gtx 680",
        "gtx 750",
        "gtx 760",
        "gtx 770",
        "gtx 950",
        "gtx 960",
        "650 ti",
        "iris",
        "uhd",
        "hd graphics",
        "vega",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
        || matches!(device_type, wgpu::DeviceType::IntegratedGpu)
    {
        NativeQualityTier::High
    } else if [
        "1060", "1070", "1080", "1650", "1660", "2060", "2070", "2080", "3060", "3070", "3080",
        "3090", "4060", "4070", "4080", "4090", "5060", "5070", "5080", "5090", "rx ", "radeon",
        "arc ",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
        || matches!(device_type, wgpu::DeviceType::DiscreteGpu)
    {
        NativeQualityTier::Ultra
    } else {
        NativeQualityTier::High
    };

    let mut settings = RenderQualitySettings::for_tier(tier);
    if limits.max_compute_workgroups_per_dimension == 0
        || limits.max_storage_buffers_per_shader_stage == 0
        || backend == wgpu::Backend::Gl
    {
        settings.enable_compute_particles = false;
    }
    if limits.max_sample_count_per_texture() < settings.msaa_samples {
        settings.msaa_samples = 1;
    }
    settings.msaa_samples = normalize_msaa_samples(settings.msaa_samples, 4);
    settings
}

/// Normalize requested MSAA sample count to portable WebGPU values (`1` or `4` only; never `2`).
pub fn normalize_msaa_samples(requested: u32, max_supported: u32) -> u32 {
    if requested >= 4 && max_supported >= 4 {
        4
    } else {
        1
    }
}

trait LimitsExt {
    fn max_sample_count_per_texture(&self) -> u32;
}

impl LimitsExt for wgpu::Limits {
    fn max_sample_count_per_texture(&self) -> u32 {
        // Guaranteed portable MSAA cap inside wgpu downlevel/default profiles.
        if self.max_texture_dimension_2d >= 4096 {
            4
        } else {
            1
        }
    }
}

/// Step down one quality notch when sustained frame rate drops below 30 FPS.
/// Returns `true` if any setting was reduced.
pub fn step_down_quality(settings: &mut RenderQualitySettings) -> bool {
    if settings.max_particles > 4_000 {
        settings.max_particles = (settings.max_particles / 2).max(4_000);
        return true;
    }
    if settings.msaa_samples > 1 {
        settings.msaa_samples = 1;
        return true;
    }
    if settings.render_scale > 0.85 {
        settings.render_scale = 0.80;
        return true;
    }
    if settings.render_scale > 0.72 {
        settings.render_scale = 0.68;
        return true;
    }
    if settings.bh_raymarch_steps > 16 {
        settings.bh_raymarch_steps = 14;
        return true;
    }
    if settings.bh_raymarch_steps > 12 {
        settings.bh_raymarch_steps = 12;
        return true;
    }
    if settings.bloom_mips > 2 {
        settings.bloom_mips = 2;
        return true;
    }
    if settings.enable_hdr_bloom {
        settings.enable_hdr_bloom = false;
        return true;
    }
    if settings.enable_gravitational_lensing {
        settings.enable_gravitational_lensing = false;
        return true;
    }
    match settings.tier {
        NativeQualityTier::Ultra => {
            settings.tier = NativeQualityTier::High;
            settings.spacetime_grid_segments = settings.spacetime_grid_segments.min(128);
            true
        }
        NativeQualityTier::High => {
            settings.tier = NativeQualityTier::Balanced;
            settings.spacetime_grid_segments = settings.spacetime_grid_segments.min(64);
            true
        }
        NativeQualityTier::Balanced => false,
    }
}
