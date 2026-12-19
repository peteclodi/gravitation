//! Procedural GPU geometry (Z-up UV sphere, spacetime grid indices, line vertex layout).

use bytemuck::{Pod, Zeroable};

/// Vertex for celestial body spheres with Z-up polar axis aligned to physics ecliptic.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct SphereVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// Build a Z-up UV sphere matching NASA 2:1 equirectangular textures (north pole at `+Z`).
pub fn build_uv_sphere(lon_segments: u32, lat_segments: u32) -> (Vec<SphereVertex>, Vec<u32>) {
    let lon = lon_segments.max(8);
    let lat = lat_segments.max(4);
    let vert_count = ((lon + 1) * (lat + 1)) as usize;
    let mut vertices = Vec::with_capacity(vert_count);
    let mut indices = Vec::with_capacity((lon * lat * 6) as usize);

    for iy in 0..=lat {
        let v = iy as f32 / lat as f32;
        let phi = v * std::f32::consts::PI; // 0 = north pole (+Z), PI = south pole (-Z)
        let (sin_phi, cos_phi) = phi.sin_cos();

        for ix in 0..=lon {
            let u = ix as f32 / lon as f32;
            let theta = u * std::f32::consts::TAU;
            let (sin_theta, cos_theta) = theta.sin_cos();

            let nx = sin_phi * cos_theta;
            let ny = sin_phi * sin_theta;
            let nz = cos_phi;

            vertices.push(SphereVertex {
                pos: [nx, ny, nz],
                normal: [nx, ny, nz],
                uv: [u, v],
            });
        }
    }

    let stride = lon + 1;
    for iy in 0..lat {
        for ix in 0..lon {
            let a = iy * stride + ix;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    (vertices, indices)
}

/// Vertex for the curved spacetime gravity-well heightfield mesh.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct GridVertex {
    pub pos: [f32; 3],
    pub depth: f32,
    pub ripple: f32,
    pub uv: [f32; 2],
    pub pad: f32,
}

/// Generate triangle list indices for a `(segments + 1) x (segments + 1)` heightfield grid.
pub fn build_spacetime_grid_indices(segments: usize) -> Vec<u32> {
    let seg = segments.max(2);
    let side = seg + 1;
    let side_u32 = u32::try_from(side).expect("grid side fits u32");
    let mut indices = Vec::with_capacity(seg * seg * 6);
    for iy in 0..seg {
        for ix in 0..seg {
            let a = u32::try_from(iy * side + ix).expect("grid index fits u32");
            let b = a + 1;
            let c = a + side_u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    indices
}

/// Vertex for HDR orbit trails and slingshot preview trajectories.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}
