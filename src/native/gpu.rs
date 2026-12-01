//! GPU drawing and presentation. Vello encodes/rasterizes the native scene on
//! compute-capable GPUs; only layout, shaping and cached glyph resources use CPU.
use super::{
    gpu_scene::{color, GpuSceneEncoder},
    raster::{Glyph, Shape},
    RasterPainter,
};
use crate::{declarative::PaintBatch, graphics::Image};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use vello::{peniko::ImageData, wgpu};
#[cfg(feature = "native")]
use winit::window::Window;

pub(super) fn alpha_mode(modes: &[wgpu::CompositeAlphaMode]) -> Option<wgpu::CompositeAlphaMode> {
    [
        wgpu::CompositeAlphaMode::PreMultiplied,
        wgpu::CompositeAlphaMode::PostMultiplied,
    ]
    .into_iter()
    .find(|m| modes.contains(m))
}
fn opaque_alpha_mode(modes: &[wgpu::CompositeAlphaMode]) -> Option<wgpu::CompositeAlphaMode> {
    // Android SurfaceView can advertise only Inherit. Its native opaque pixel
    // format owns that policy; do not request an unsupported Opaque swapchain.
    [
        wgpu::CompositeAlphaMode::Opaque,
        wgpu::CompositeAlphaMode::Inherit,
    ]
    .into_iter()
    .find(|mode| modes.contains(mode))
}
fn negotiated_alpha_mode(
    modes: &[wgpu::CompositeAlphaMode],
    transparent: bool,
    allow_opaque_alpha: bool,
) -> Result<wgpu::CompositeAlphaMode, String> {
    if transparent {
        alpha_mode(modes)
            .or_else(|| {
                if allow_opaque_alpha {
                    opaque_alpha_mode(modes)
                } else {
                    None
                }
            })
            .ok_or_else(|| "compositor does not advertise transparent alpha support".into())
    } else {
        opaque_alpha_mode(modes)
            .ok_or_else(|| "compositor has no opaque/inherited alpha mode".into())
    }
}
fn alpha_is_transparent(alpha: wgpu::CompositeAlphaMode) -> bool {
    matches!(
        alpha,
        wgpu::CompositeAlphaMode::PreMultiplied | wgpu::CompositeAlphaMode::PostMultiplied
    )
}
#[cfg(feature = "native")]
fn native_x11_surface(window: Option<&Window>) -> bool {
    use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    cfg!(target_os = "linux")
        && window.is_some_and(|window| {
            matches!(
                window.display_handle().map(|handle| handle.as_raw()),
                Ok(RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_))
            )
        })
}

// Separate surface configuration from pixel encoding: wgpu (26 through 30)
// advertises PostMultiplied for Metal, although Core Animation consumes premultiplied RGB.
// Keep the advertised/supported SurfaceConfiguration, but compensate in the
// presentation shader. Do not apply this quirk to genuine straight-alpha
// compositors. Revisit on a wgpu pin change: gfx-rs/wgpu#9896, #9922.
fn present_straight_alpha(backend: wgpu::Backend, alpha: wgpu::CompositeAlphaMode) -> bool {
    alpha == wgpu::CompositeAlphaMode::PostMultiplied && backend != wgpu::Backend::Metal
}
fn shader_source(post: bool) -> String {
    format!(
        r#"
@group(0) @binding(0) var pixels:texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {{
    var p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.));return vec4(p[i],0.,1.);
}}
@fragment fn fs(@builtin(position) pos:vec4<f32>)->@location(0) vec4<f32> {{
    let c=textureLoad(pixels,vec2<i32>(pos.xy),0);
    // Vello's output texture is straight alpha. Adapt on the GPU for the
    // compositor's effective encoding; opaque output naturally has alpha=1.
    if ({post}) {{ return c; }}
    return vec4(c.rgb*c.a,c.a);
}}
"#
    )
}
/// Vello drops a frame that overflows any of its fixed GPU buffers, leaving
/// the previous image in place (a window that looks frozen). Such frames are
/// drawn in software instead; this is reported once per process.
fn report_fallback_once(reason: &str) {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    if !REPORTED.swap(true, Ordering::Relaxed) {
        eprintln!(
            "Volt UI: frame would overflow Vello's {reason} buffer; drawing such frames in software. Deeply nested clips/opacity over large areas, very dense vector paths/text or many large images cause this."
        );
    }
}
/// Premultiplied RGBA (our `Image` and tiny-skia storage) to straight alpha.
fn unpremultiply(data: &[u8]) -> Cow<'_, [u8]> {
    // Opaque assets (and already-zero transparent pixels) are already straight
    // alpha. Borrow them for queue.write_texture instead of cloning up to 64 MiB.
    if data
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p[3] == 0 || p[3] == 255)
    {
        return Cow::Borrowed(data);
    }
    let mut out = data.to_vec();
    for p in out.as_chunks_mut::<4>().0.iter_mut() {
        let a = u16::from(p[3]);
        if a != 0 && a != 255 {
            for c in &mut p[..3] {
                *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Cow::Owned(out)
}
/// Mark the device unusable on loss or an uncaptured validation error (wgpu's
/// default handler panics), so the host can recreate it or fall back.
fn watch_device(device: &wgpu::Device) -> Arc<AtomicBool> {
    let lost = Arc::new(AtomicBool::new(false));
    let flag = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        eprintln!("Volt UI: GPU device lost ({reason:?}): {message}");
        flag.store(true, Ordering::Relaxed);
    });
    let flag = lost.clone();
    device.on_uncaptured_error(std::sync::Arc::new(move |error: wgpu::Error| {
        eprintln!("Volt UI: GPU error: {error}");
        flag.store(true, Ordering::Relaxed);
    }));
    lost
}
/// Images uploaded once as GPU textures and registered with Vello. Vello still
/// packs them into its per-frame atlas, but by GPU copy instead of re-uploading
/// CPU pixels every frame. LRU-bounded; images used this frame stay resident.
#[derive(Default)]
struct TextureImages {
    map: HashMap<usize, Registered>,
    bytes: usize,
    clock: u64,
}
struct Registered {
    /// Keeps the pixel buffer (the key's address) alive while registered.
    _source: Image,
    data: ImageData,
    bytes: usize,
    used: u64,
}
const TEXTURE_BUDGET: usize = 96 * 1024 * 1024;

/// Admit explicit images before any GPU upload. Area alone is insufficient:
/// a full-width strip and a full-height strip cannot coexist in the atlas.
/// Match Vello's allocator and image order at its maximum atlas size.
fn image_admission(
    batches: &[PaintBatch<Shape, Glyph>],
    max_side: u32,
) -> Result<HashSet<usize>, &'static str> {
    let mut specs = Vec::new();
    let mut stack = vec![(batches, 0usize)];
    while let Some((batches, depth)) = stack.pop() {
        if depth > 24 {
            return Err("transform depth");
        }
        for shape in batches.iter().flat_map(|b| &b.shapes) {
            match shape {
                Shape::Image(_, background, _) => {
                    let image = &background.image;
                    specs.push((
                        image.pixels().as_ptr() as usize,
                        image.width(),
                        image.height(),
                        image.pixels().len(),
                    ));
                }
                Shape::Transformed(_, content, _) => stack.push((content, depth + 1)),
                _ => {}
            }
        }
    }
    admit_images(specs.into_iter(), max_side)
}

fn admit_images(
    images: impl Iterator<Item = (usize, u32, u32, usize)>,
    max_side: u32,
) -> Result<HashSet<usize>, &'static str> {
    let mut ids = HashSet::new();
    let mut bytes = 0usize;
    let mut atlas = None;
    for (id, w, h, len) in images {
        if !ids.insert(id) {
            continue;
        }
        if w == 0 || h == 0 || w.max(h) > max_side.min(8192) {
            return Err("image dimensions");
        }
        bytes = bytes.checked_add(len).ok_or("image residency")?;
        if bytes > TEXTURE_BUDGET {
            return Err("image residency");
        }
        if atlas
            .get_or_insert_with(|| guillotiere::AtlasAllocator::new(guillotiere::size2(8192, 8192)))
            .allocate(guillotiere::size2(w as i32, h as i32))
            .is_none()
        {
            return Err("image atlas packing");
        }
    }
    Ok(ids)
}

fn encode_frame(
    encoder: &mut GpuSceneEncoder,
    textures: &mut TextureImages,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut vello::Renderer,
    batches: &[PaintBatch<Shape, Glyph>],
    painter: &mut RasterPainter,
) -> Result<(), String> {
    let ids = match image_admission(batches, device.limits().max_texture_dimension_2d) {
        Ok(ids) => ids,
        Err(reason) => {
            encoder.reject_frame(reason);
            return Ok(());
        }
    };
    textures.clock += 1;
    // Protect all needed cache hits, not just those already encountered in
    // draw order, avoiding evict/re-upload churn within the same frame.
    for id in ids {
        if let Some(r) = textures.map.get_mut(&id) {
            r.used = textures.clock;
        }
    }
    textures.release_unowned(renderer);
    let mut resolve = |image: &Image| textures.resolve(image, device, queue, renderer);
    encoder.encode_with(batches, painter, Some(&mut resolve))
}
impl TextureImages {
    fn release_unowned(&mut self, renderer: &mut vello::Renderer) {
        // Keep application-owned images warm even when off screen. A cache-only
        // Image has no remaining caller that could reuse its identity, so its
        // registered GPU texture can be released without future upload churn.
        self.map.retain(|_, r| {
            if r.used < self.clock && r._source.is_uniquely_owned() {
                self.bytes -= r.bytes;
                renderer.unregister_texture(r.data.clone());
                false
            } else {
                true
            }
        });
    }

    fn resolve(
        &mut self,
        image: &Image,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: &mut vello::Renderer,
    ) -> Result<ImageData, String> {
        let id = image.pixels().as_ptr() as usize;
        if let Some(r) = self.map.get_mut(&id) {
            r.used = self.clock;
            return Ok(r.data.clone());
        }
        let (w, h) = (image.width(), image.height());
        if w.max(h) > device.limits().max_texture_dimension_2d {
            return Err("image exceeds GPU texture limits".into());
        }
        let bytes = w as usize * h as usize * 4;
        while self.bytes + bytes > TEXTURE_BUDGET {
            let Some(old) = self
                .map
                .iter()
                .filter(|(_, r)| r.used < self.clock)
                .min_by_key(|(_, r)| r.used)
                .map(|(k, _)| *k)
            else {
                return Err("GPU image residency budget exceeded".into());
            };
            let old = self.map.remove(&old).unwrap();
            self.bytes -= old.bytes;
            renderer.unregister_texture(old.data);
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Volt UI image"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        // Vello treats registered textures as straight (unpremultiplied) alpha.
        queue.write_texture(
            texture.as_image_copy(),
            &unpremultiply(image.pixels()),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let data = renderer.register_texture(texture);
        self.bytes += bytes;
        self.map.insert(
            id,
            Registered {
                _source: image.clone(),
                data: data.clone(),
                bytes,
                used: self.clock,
            },
        );
        Ok(data)
    }
}
/// Premultiplied tiny-skia pixels to the straight alpha the present shader expects.
/// Render the encoded frame into `target`. A frame the encoder split into
/// strips renders each strip through a reusable strip texture (the scene
/// shifted up by the strip's offset) and copies it into place, so large
/// displays stay on the GPU within Vello's fixed per-pass buffers.
struct StripTarget {
    texture: wgpu::Texture,
    extent: [u32; 2],
    viewport: [u32; 2],
}

#[allow(clippy::too_many_arguments)]
fn render_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut vello::Renderer,
    encoder: &GpuSceneEncoder,
    target: &wgpu::Texture,
    size: [u32; 2],
    background: [f32; 4],
    strip: &mut Option<StripTarget>,
) -> Result<(), String> {
    let params = |height| vello::RenderParams {
        base_color: color(background),
        width: size[0],
        height,
        antialiasing_method: vello::AaConfig::Area,
    };
    if encoder.bands.len() <= 1 {
        // Retire a band target from an obsolete viewport. Keep it warm at
        // the same extent: animated scenes near an admission boundary may
        // alternate between one/two bands, and must not allocate every frame.
        if strip.as_ref().is_some_and(|target| target.viewport != size) {
            *strip = None;
        }
        return renderer
            .render_to_texture(
                device,
                queue,
                &encoder.scene,
                &target.create_view(&Default::default()),
                &params(size[1]),
            )
            .map_err(|e| e.to_string());
    }
    let tallest = encoder.bands.iter().map(|b| b[1]).max().unwrap_or(1);
    let want = [size[0], tallest];
    if strip.as_ref().is_none_or(|s| s.extent != want) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Volt UI GPU strip"),
            size: wgpu::Extent3d {
                width: want[0],
                height: want[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        *strip = Some(StripTarget {
            texture,
            extent: want,
            viewport: size,
        });
    }
    let target_strip = strip.as_mut().unwrap();
    target_strip.viewport = size;
    let texture = &target_strip.texture;
    let view = texture.create_view(&Default::default());
    let mut shifted = vello::Scene::new();
    for &[y, height] in &encoder.bands {
        shifted.reset();
        shifted.append(
            &encoder.scene,
            Some(vello::kurbo::Affine::translate((0., -f64::from(y)))),
        );
        renderer
            .render_to_texture(device, queue, &shifted, &view, &params(height))
            .map_err(|e| e.to_string())?;
        // Queue order keeps this copy ahead of the next strip's render.
        let mut commands = device.create_command_encoder(&Default::default());
        commands.copy_texture_to_texture(
            texture.as_image_copy(),
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: size[0],
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([commands.finish()]);
    }
    Ok(())
}
/// The pipeline that copies Vello's straight-alpha output to the surface,
/// encoded for the surface's alpha mode.
fn present_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    backend: wgpu::Backend,
    alpha: wgpu::CompositeAlphaMode,
) -> wgpu::RenderPipeline {
    let post = present_straight_alpha(backend, alpha);
    if std::env::var_os("VOLT_UI_TRACE").is_some() {
        eprintln!(
            "VOLT_UI_SURFACE alpha_mode={alpha:?} pixel_encoding={}",
            if post { "straight" } else { "premultiplied" }
        );
    }
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(shader_source(post).into()),
    });
    let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&pipe_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
pub enum PresentStatus {
    Presented,
    Retry,
    /// The device was lost or hit an uncaptured error; recreate the presenter.
    Lost,
}
pub struct GpuPresenter {
    instance: wgpu::Instance,
    #[cfg(feature = "native")]
    window: Option<Arc<Window>>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    texture: Option<wgpu::Texture>,
    /// True only while the presentation texture matches the painter's last
    /// software framebuffer. A GPU draw invalidates incremental upload reuse.
    software_texture_valid: bool,
    bind_group: Option<wgpu::BindGroup>,
    /// Reusable strip target for frames rendered in horizontal bands.
    strip: Option<StripTarget>,
    renderer: Option<vello::Renderer>,
    allow_software: bool,
    encoder: GpuSceneEncoder,
    textures: TextureImages,
    lost: Arc<AtomicBool>,
    /// What the surface supports, for switching opacity in place.
    alpha_modes: Vec<wgpu::CompositeAlphaMode>,
    /// Only native Linux X11 windows may degrade missing alpha to opaque GPU
    /// presentation. Platform-owned mobile/web surfaces keep their contract.
    allow_opaque_alpha: bool,
    backend: wgpu::Backend,
    pub adapter_name: String,
}
// iOS Metal can advertise 15 inter-stage variables rather than WebGPU's
// default 16. Our present shader needs only one; never request an unsupported
// varying limit. Other desktop/compute limits retain their existing defaults.
fn supports_gpu_drawing(flags: wgpu::DownlevelFlags) -> bool {
    flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::INDIRECT_EXECUTION)
}
fn gpu_drawing_for_adapter(
    flags: wgpu::DownlevelFlags,
    kind: wgpu::DeviceType,
    allow_software: bool,
) -> bool {
    supports_gpu_drawing(flags) && !(allow_software && kind == wgpu::DeviceType::Cpu)
}
fn surface_limits(available: wgpu::Limits) -> wgpu::Limits {
    let mut requested = wgpu::Limits::default().using_resolution(available.clone());
    requested.max_inter_stage_shader_variables = requested
        .max_inter_stage_shader_variables
        .min(available.max_inter_stage_shader_variables);
    requested
}
fn software_upload_region(
    damage: super::raster::Damage,
    fresh_texture: bool,
    software_texture_valid: bool,
    [w, h]: [u32; 2],
) -> Option<[u32; 4]> {
    match damage {
        _ if fresh_texture || !software_texture_valid => Some([0, 0, w, h]),
        super::raster::Damage::None => None,
        super::raster::Damage::Rect(r) => Some(r),
        super::raster::Damage::Full => Some([0, 0, w, h]),
    }
}
#[cfg(test)]
mod platform_limits_tests {
    #[test]
    fn fallback_upload_does_not_reuse_pixels_overwritten_by_gpu() {
        use super::{super::raster::Damage, software_upload_region};
        let size = [400, 200];
        assert_eq!(
            software_upload_region(Damage::None, false, true, size),
            None
        );
        // Software A, then GPU B, then software A again: software damage is
        // None, but the shared texture still needs all of A uploaded again.
        assert_eq!(
            software_upload_region(Damage::None, false, false, size),
            Some([0, 0, 400, 200])
        );
        let partial = [10, 20, 30, 40];
        assert_eq!(
            software_upload_region(Damage::Rect(partial), false, true, size),
            Some(partial)
        );
        assert_eq!(
            software_upload_region(Damage::Rect(partial), false, false, size),
            Some([0, 0, 400, 200])
        );
        assert_eq!(
            software_upload_region(Damage::None, true, true, size),
            Some([0, 0, 400, 200])
        );
    }
    #[test]
    fn cpu_adapter_fallback_is_explicit_and_hardware_gpu_policy_is_unchanged() {
        use super::*;
        let flags =
            wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::INDIRECT_EXECUTION;
        assert!(!gpu_drawing_for_adapter(flags, wgpu::DeviceType::Cpu, true));
        assert!(gpu_drawing_for_adapter(flags, wgpu::DeviceType::Cpu, false));
        for kind in [
            wgpu::DeviceType::IntegratedGpu,
            wgpu::DeviceType::DiscreteGpu,
        ] {
            assert!(gpu_drawing_for_adapter(flags, kind, true));
            assert!(gpu_drawing_for_adapter(flags, kind, false));
        }
        assert!(!gpu_drawing_for_adapter(
            wgpu::DownlevelFlags::empty(),
            wgpu::DeviceType::IntegratedGpu,
            false
        ));
    }

    #[test]
    fn opaque_desktop_policy_and_inherited_android_surfaces_are_supported() {
        use super::{opaque_alpha_mode, wgpu::CompositeAlphaMode::*};
        assert_eq!(opaque_alpha_mode(&[Inherit]), Some(Inherit));
        assert_eq!(opaque_alpha_mode(&[Inherit, Opaque]), Some(Opaque));
        assert_eq!(opaque_alpha_mode(&[PreMultiplied]), None);
        assert_eq!(opaque_alpha_mode(&[]), None);
    }
    #[test]
    fn simulator_without_indirect_execution_cannot_claim_gpu_drawing() {
        use super::*;
        assert!(!supports_gpu_drawing(wgpu::DownlevelFlags::COMPUTE_SHADERS));
        assert!(supports_gpu_drawing(
            wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::INDIRECT_EXECUTION
        ));
    }
    #[test]
    fn ios_varying_limit_does_not_change_desktop_compute_limits() {
        let caps = super::wgpu::Limits {
            max_inter_stage_shader_variables: 15,
            ..Default::default()
        };
        let got = super::surface_limits(caps);
        assert_eq!(got.max_inter_stage_shader_variables, 15);
        assert_eq!(
            got.max_compute_invocations_per_workgroup,
            super::wgpu::Limits::default().max_compute_invocations_per_workgroup
        );
        assert_eq!(
            super::surface_limits(super::wgpu::Limits::default()),
            super::wgpu::Limits::default()
        );
    }
}
impl GpuPresenter {
    /// Present to a platform-owned surface. The surface owner must outlive this
    /// renderer; safe wgpu surface creation carries that ownership automatically.
    pub fn from_surface(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        transparent: bool,
    ) -> Result<Self, String> {
        Self::on_surface(
            #[cfg(feature = "native")]
            None,
            transparent,
            false,
            instance,
            surface,
        )
    }

    /// Explicit prototype fallback for adapters such as the iOS Simulator that
    /// lack indirect compute execution. Draws in software and uploads the frame;
    /// presentation still uses the supplied GPU surface. Never imply GPU drawing.
    pub fn from_surface_with_software_fallback(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        transparent: bool,
    ) -> Result<Self, String> {
        Self::on_surface(
            #[cfg(feature = "native")]
            None,
            transparent,
            true,
            instance,
            surface,
        )
    }
    /// Whether scene rasterization uses Vello compute, not just GPU presentation.
    pub fn uses_gpu_drawing(&self) -> bool {
        self.renderer.is_some()
    }

    #[cfg(feature = "native")]
    pub fn new(window: Arc<Window>, transparent: bool) -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        Self::on_surface(Some(window), transparent, false, instance, surface)
    }
    /// A fresh device and renderer drawing to this presenter's surface, after
    /// the device was lost. On macOS every new surface adds a Metal layer to
    /// the window that outlives it, frozen on its last frame and visible
    /// through any transparency, so a window keeps its one surface.
    pub fn recreate(self, transparent: bool) -> Result<Self, String> {
        let Self {
            instance,
            #[cfg(feature = "native")]
            window,
            surface,
            allow_software,
            ..
        } = self;
        Self::on_surface(
            #[cfg(feature = "native")]
            window,
            transparent,
            allow_software,
            instance,
            surface,
        )
    }
    fn on_surface(
        #[cfg(feature = "native")] window: Option<Arc<Window>>,
        transparent: bool,
        allow_software: bool,
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
    ) -> Result<Self, String> {
        pollster::block_on(Self::on_surface_async(
            #[cfg(feature = "native")]
            window,
            transparent,
            allow_software,
            instance,
            surface,
        ))
    }
    /// Initialize without blocking the host event loop. Browser hosts must use
    /// this entry point: adapter/device requests are JavaScript promises.
    /// Native synchronous constructors retain their existing policy.
    pub async fn from_surface_async(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        transparent: bool,
    ) -> Result<Self, String> {
        Self::on_surface_async(
            #[cfg(feature = "native")]
            None,
            transparent,
            false,
            instance,
            surface,
        )
        .await
    }
    async fn on_surface_async(
        #[cfg(feature = "native")] window: Option<Arc<Window>>,
        transparent: bool,
        allow_software: bool,
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
    ) -> Result<Self, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        // An explicitly permitted fallback should not run compute rasterization
        // on a software Vulkan CPU adapter. Physical GPU policy stays unchanged.
        let gpu_drawing = gpu_drawing_for_adapter(
            adapter.get_downlevel_capabilities().flags,
            info.device_type,
            allow_software,
        );
        if !gpu_drawing && !allow_software {
            return Err("GPU drawing requires compute shaders and indirect execution; this adapter does not advertise both".into());
        }
        let caps = surface.get_capabilities(&adapter);
        let allow_opaque_alpha = {
            #[cfg(feature = "native")]
            {
                native_x11_surface(window.as_deref())
            }
            #[cfg(not(feature = "native"))]
            {
                false
            }
        };
        let alpha = negotiated_alpha_mode(&caps.alpha_modes, transparent, allow_opaque_alpha)?;
        if transparent && !alpha_is_transparent(alpha) {
            eprintln!("Volt UI: X11 surface has no transparent alpha mode; retaining GPU drawing with an opaque rectangular window (custom controls remain available)");
        }
        let adapter_name = format!("{} / {:?}", info.name, info.backend);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .ok_or("compositor does not advertise an 8-bit non-sRGB surface")?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Volt UI Vello GPU renderer"),
                required_limits: surface_limits(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let lost = watch_device(&device);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: alpha,
            view_formats: vec![],
            // Auto keeps wgpu's historical non-HDR choice; the presentation
            // shader below encodes alpha for this surface explicitly.
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline = present_pipeline(&device, &layout, format, info.backend, alpha);
        let renderer = if gpu_drawing {
            Some(
                vello::Renderer::new(
                    &device,
                    vello::RendererOptions {
                        use_cpu: false,
                        antialiasing_support: vello::AaSupport::area_only(),
                        ..Default::default()
                    },
                )
                .map_err(|e| e.to_string())?,
            )
        } else {
            eprintln!("Volt UI: adapter uses CPU rendering or lacks Vello compute/indirect support; explicit software drawing + {:?} presentation fallback active", info.backend);
            None
        };
        Ok(Self {
            instance,
            #[cfg(feature = "native")]
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            layout,
            texture: None,
            software_texture_valid: false,
            bind_group: None,
            strip: None,
            renderer,
            allow_software,
            encoder: GpuSceneEncoder::default(),
            textures: TextureImages::default(),
            lost,
            alpha_modes: caps.alpha_modes,
            allow_opaque_alpha,
            backend: info.backend,
            adapter_name,
        })
    }
    /// Actual negotiated surface alpha, not the application's requested policy.
    #[cfg(feature = "native-gpu")]
    pub(crate) fn is_transparent(&self) -> bool {
        alpha_is_transparent(self.config.alpha_mode)
    }
    /// Switch between an opaque and a transparent window by reconfiguring
    /// the surface in place; see [`GpuPresenter::recreate`] for why a new
    /// surface is never made for this. Native Linux X11 windows without alpha
    /// support stay on the opaque GPU surface rather than failing the switch.
    pub fn set_transparent(&mut self, transparent: bool) -> Result<(), String> {
        let alpha = negotiated_alpha_mode(&self.alpha_modes, transparent, self.allow_opaque_alpha)?;
        if transparent && !alpha_is_transparent(alpha) {
            eprintln!("Volt UI: X11 surface has no transparent alpha mode; retaining GPU drawing with an opaque rectangular window (custom controls remain available)");
        }
        if alpha == self.config.alpha_mode {
            return Ok(());
        }
        self.config.alpha_mode = alpha;
        self.pipeline = present_pipeline(
            &self.device,
            &self.layout,
            self.config.format,
            self.backend,
            alpha,
        );
        // The next frame reconfigures the surface with the new alpha mode.
        self.texture = None;
        self.bind_group = None;
        Ok(())
    }
    /// Encode with GPU-resident images from this presenter's registry.
    fn encode(
        &mut self,
        batches: &[PaintBatch<Shape, Glyph>],
        painter: &mut RasterPainter,
    ) -> Result<(), String> {
        let Some(renderer) = self.renderer.as_mut() else {
            return Ok(());
        };
        encode_frame(
            &mut self.encoder,
            &mut self.textures,
            &self.device,
            &self.queue,
            renderer,
            batches,
            painter,
        )
    }
    fn configure_surface(&self) -> Result<(), String> {
        // Android surfaces can reject a stale extent while the Java view is
        // being laid out. Capture that validation before attempting to acquire
        // a frame from an unconfigured swapchain. Other hosts are unchanged.
        #[cfg(target_os = "android")]
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.surface.configure(&self.device, &self.config);
        #[cfg(target_os = "android")]
        if let Some(error) = pollster::block_on(scope.pop()) {
            return Err(format!("Android surface configuration failed: {error}"));
        }
        Ok(())
    }
    pub fn present(
        &mut self,
        batches: &[PaintBatch<Shape, Glyph>],
        painter: &mut RasterPainter,
        background: [f32; 4],
    ) -> Result<PresentStatus, String> {
        if self.lost.load(Ordering::Relaxed) {
            return Ok(PresentStatus::Lost);
        }
        self.encode(batches, painter)?;
        let viewport = painter.gpu_viewport();
        let w = viewport.width as u32;
        let h = viewport.height as u32;
        if w > self.device.limits().max_texture_dimension_2d
            || h > self.device.limits().max_texture_dimension_2d
        {
            return Err("window dimensions exceed GPU texture limits".into());
        }
        let fresh_texture =
            self.texture.is_none() || self.config.width != w || self.config.height != h;
        if fresh_texture {
            self.config.width = w;
            self.config.height = h;
            self.configure_surface()?;
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            self.bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            }));
            self.texture = Some(texture);
        }
        let texture = self.texture.as_ref().unwrap();
        let framebuffer_upload_bytes = match self
            .renderer
            .as_mut()
            .filter(|_| self.encoder.stats().over_budget.is_none())
        {
            None => {
                if let Some(reason) = self.encoder.stats().over_budget {
                    report_fallback_once(reason);
                }
                // Repaint and upload only what changed since the last frame:
                // a row sliding under the finger is a strip, not the screen.
                // The texture keeps the rest. A new texture needs it all.
                // On every core: a full-screen repaint (a scroll) is a
                // phone-sized frame of CPU work each refresh.
                let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(6));
                let (pixmap, damage) =
                    painter.rasterize_incremental_parallel(batches, background, threads)?;
                let region = software_upload_region(
                    damage,
                    fresh_texture,
                    self.software_texture_valid,
                    [w, h],
                );
                self.software_texture_valid = true;
                match region.filter(|[x0, y0, x1, y1]| x1 > x0 && y1 > y0) {
                    None => 0,
                    Some([x0, y0, x1, y1]) => {
                        let (rw, rh) = (x1 - x0, y1 - y0);
                        let stride = w as usize * 4;
                        let mut bytes = Vec::with_capacity(rw as usize * rh as usize * 4);
                        for row in y0..y1 {
                            let start = row as usize * stride + x0 as usize * 4;
                            bytes.extend_from_slice(&pixmap.data()[start..start + rw as usize * 4]);
                        }
                        let bytes = unpremultiply(&bytes);
                        self.queue.write_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture,
                                mip_level: 0,
                                origin: wgpu::Origin3d { x: x0, y: y0, z: 0 },
                                aspect: wgpu::TextureAspect::All,
                            },
                            &bytes,
                            wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(rw * 4),
                                rows_per_image: Some(rh),
                            },
                            wgpu::Extent3d {
                                width: rw,
                                height: rh,
                                depth_or_array_layers: 1,
                            },
                        );
                        bytes.len()
                    }
                }
            }
            Some(renderer) => {
                // Invalidate before rendering: even a failed GPU submission
                // must not leave the next fallback trusting stale provenance.
                self.software_texture_valid = false;
                render_frame(
                    &self.device,
                    &self.queue,
                    renderer,
                    &self.encoder,
                    texture,
                    [w, h],
                    background,
                    &mut self.strip,
                )?;
                0
            }
        };
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.configure_surface()?;
                return Ok(PresentStatus::Retry);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                // Only a lost surface is replaced (it leaves its layer behind
                // on macOS; see `recreate`).
                #[cfg(feature = "native")]
                if let Some(window) = &self.window {
                    self.surface = self
                        .instance
                        .create_surface(window.clone())
                        .map_err(|e| e.to_string())?;
                }
                // Embedded UIKit surfaces keep their layer; reconfigure in place.

                self.configure_surface()?;
                return Ok(PresentStatus::Retry);
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(PresentStatus::Retry)
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("GPU surface validation error".into())
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, self.bind_group.as_ref().unwrap(), &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        #[cfg(feature = "native")]
        if let Some(window) = &self.window {
            window.pre_present_notify();
        }
        self.queue.present(frame);
        if self.lost.load(Ordering::Relaxed) {
            return Ok(PresentStatus::Lost);
        }
        if std::env::var_os("VOLT_UI_TRACE").is_some() {
            let stats = self.encoder.stats();
            eprintln!("VOLT_UI_GPU backend=vello adapter={} shapes={} glyphs={} layers={} spill_slots={} bands={} lines_est={} segments_est={} software_frame={:?} resource_bytes={} framebuffer_upload_bytes={}",self.adapter_name,stats.shapes,stats.glyphs,stats.layers,stats.spill_slots,stats.bands,stats.lines_estimate,stats.segments_estimate,stats.over_budget.or(if self.renderer.is_none() { Some("adapter capabilities") } else { None }),stats.resource_bytes,framebuffer_upload_bytes);
        }
        Ok(PresentStatus::Presented)
    }
}

/// Persistent real GPU renderer for explicit headless snapshots/verification.
/// Readback waits for GPU completion and copies pixels to CPU; native windows
/// do not use this path. Its timing is not native presentation or photon latency.
pub struct GpuOffscreenRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: vello::Renderer,
    encoder: GpuSceneEncoder,
    textures: TextureImages,
    lost: Arc<AtomicBool>,
    target: Option<(wgpu::Texture, wgpu::Buffer, [u32; 2])>,
    strip: Option<StripTarget>,
    pub adapter_name: String,
}
impl GpuOffscreenRenderer {
    #[cfg(test)]
    pub(crate) fn resident_image_bytes(&self) -> usize {
        self.textures.bytes
    }
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Volt UI offscreen GPU"),
            required_limits: surface_limits(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let lost = watch_device(&device);
        let renderer = vello::Renderer::new(
            &device,
            vello::RendererOptions {
                use_cpu: false,
                antialiasing_support: vello::AaSupport::area_only(),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
        Ok(Self {
            device,
            queue,
            renderer,
            encoder: GpuSceneEncoder::default(),
            textures: TextureImages::default(),
            lost,
            target: None,
            strip: None,
            adapter_name: format!("{} / {:?}", info.name, info.backend),
        })
    }
    /// CPU-rendered full-window pixels uploaded by this adapter (always zero).
    /// This does not count Vello's scene/asset uploads or GPU memory traffic.
    pub fn framebuffer_upload_bytes(&self) -> usize {
        self.encoder.stats().framebuffer_upload_bytes
    }
    /// Estimated Vello blend-spill slots used by the latest frame. Frames above
    /// the renderer's fixed budget are drawn in software instead of dropped.
    pub fn last_spill_slots(&self) -> u32 {
        self.encoder.stats().spill_slots
    }
    /// The Vello buffer the latest frame would have overflowed (that frame was
    /// then drawn in software), or `None` when it rendered on the GPU.
    pub fn last_over_budget(&self) -> Option<&'static str> {
        self.encoder.stats().over_budget
    }
    /// Estimated (lines, segments) of the latest frame against the
    /// 2,097,152 capacity; frames over it draw in software.
    pub fn last_path_estimate(&self) -> (u64, u64) {
        let s = self.encoder.stats();
        (s.lines_estimate, s.segments_estimate)
    }
    /// Horizontal strips the latest GPU frame was rendered in (1 = one pass).
    pub fn last_bands(&self) -> usize {
        self.encoder.stats().bands
    }
    /// New CPU-side cached glyph/image bytes constructed in the latest render.
    /// Not a measurement of actual GPU transfers or total GPU memory.
    pub fn resource_bytes(&self) -> usize {
        self.encoder.stats().resource_bytes
    }
    pub fn render(
        &mut self,
        painter: &mut RasterPainter,
        batches: &[PaintBatch<Shape, Glyph>],
        background: [f32; 4],
    ) -> Result<tiny_skia::Pixmap, String> {
        if background
            .iter()
            .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
        {
            return Err("invalid GPU background".into());
        }
        if self.lost.load(Ordering::Relaxed) {
            return Err("GPU device lost".into());
        }
        encode_frame(
            &mut self.encoder,
            &mut self.textures,
            &self.device,
            &self.queue,
            &mut self.renderer,
            batches,
            painter,
        )?;
        if let Some(reason) = self.encoder.stats().over_budget {
            report_fallback_once(reason);
            return painter.rasterize(batches, background);
        }
        let vp = painter.gpu_viewport();
        let size = [vp.width as u32, vp.height as u32];
        if size.contains(&0)
            || size
                .iter()
                .any(|v| *v > self.device.limits().max_texture_dimension_2d)
        {
            return Err("invalid GPU dimensions".into());
        }
        let stride = (size[0] * 4).div_ceil(256) * 256;
        if self.target.as_ref().is_none_or(|t| t.2 != size) {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Volt UI GPU snapshot"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Volt UI explicit readback"),
                size: u64::from(stride) * u64::from(size[1]),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            self.target = Some((texture, buffer, size));
        }
        let (texture, buffer, _) = self.target.as_ref().unwrap();
        render_frame(
            &self.device,
            &self.queue,
            &mut self.renderer,
            &self.encoder,
            texture,
            size,
            background,
            &mut self.strip,
        )?;
        let mut commands = self.device.create_command_encoder(&Default::default());
        commands.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size[1]),
                },
            },
            wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([commands.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        recv.recv_timeout(std::time::Duration::from_secs(30))
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let mut result =
            tiny_skia::Pixmap::new(size[0], size[1]).ok_or("invalid GPU snapshot size")?;
        {
            let data = buffer
                .slice(..)
                .get_mapped_range()
                .map_err(|e| e.to_string())?;
            for (dst, src) in result
                .data_mut()
                .chunks_exact_mut(size[0] as usize * 4)
                .zip(data.chunks_exact(stride as usize))
            {
                dst.copy_from_slice(&src[..dst.len()]);
                // tiny-skia Pixmap (and PNG saving) require premultiplied RGBA;
                // Vello's render target is straight RGBA. Only explicit
                // verification readback does this CPU conversion.
                for p in dst.as_chunks_mut::<4>().0.iter_mut() {
                    for i in 0..3 {
                        p[i] = ((u16::from(p[i]) * u16::from(p[3]) + 127) / 255) as u8;
                    }
                }
            }
        }
        buffer.unmap();
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an actual GPU; validates transient texture release"]
    fn returning_from_banded_rendering_releases_the_strip_without_changing_pixels() {
        use crate::{Rect, Viewport};
        let mut gpu = GpuOffscreenRenderer::new().unwrap();
        let mut painter = RasterPainter::new(Viewport::new(64., 64., 1.).unwrap());
        let batches = [PaintBatch {
            clip: Rect::new(0., 0., 64., 64.).unwrap(),
            shapes: vec![Shape::Rectangle([0., 0., 64., 64.], [0., 0., 1., 1.])],
            glyphs: vec![],
        }];
        let first = gpu.render(&mut painter, &batches, [0.; 4]).unwrap();
        gpu.encoder.bands = vec![[0, 32], [32, 32]];
        render_frame(
            &gpu.device,
            &gpu.queue,
            &mut gpu.renderer,
            &gpu.encoder,
            &gpu.target.as_ref().unwrap().0,
            [64, 64],
            [0.; 4],
            &mut gpu.strip,
        )
        .unwrap();
        assert_eq!(gpu.strip.as_ref().unwrap().extent, [64, 32]);
        let second = gpu.render(&mut painter, &batches, [0.; 4]).unwrap();
        assert!(
            gpu.strip.is_some(),
            "same-size animation must keep its warm target"
        );
        assert_eq!(first.data(), second.data());
        painter.set_viewport(Viewport::new(32., 32., 1.).unwrap());
        let resized = gpu.render(&mut painter, &batches, [0.; 4]).unwrap();
        assert!(gpu.strip.is_none(), "obsolete band target remains resident");
        assert!(resized
            .pixels()
            .iter()
            .all(|p| p.blue() == 255 && p.alpha() == 255));
    }

    #[test]
    #[ignore = "requires an actual GPU; validates unmounted image residency"]
    fn gpu_images_release_when_only_the_cache_owns_them_but_live_images_stay_warm() {
        use crate::{graphics::Image, Rect, Viewport};
        let mut gpu = GpuOffscreenRenderer::new().unwrap();
        let mut painter = RasterPainter::new(Viewport::new(64., 64., 1.).unwrap());
        let image = Image::from_rgba(1024, 1024, vec![255; 1024 * 1024 * 4]).unwrap();
        {
            let batches = [PaintBatch {
                clip: Rect::new(0., 0., 64., 64.).unwrap(),
                shapes: vec![Shape::Image(
                    [0., 0., 64., 64.],
                    image.clone().background(),
                    1.,
                )],
                glyphs: vec![],
            }];
            gpu.render(&mut painter, &batches, [0.; 4]).unwrap();
        }
        let empty: [PaintBatch<Shape, Glyph>; 0] = [];
        gpu.render(&mut painter, &empty, [0., 0., 1., 1.]).unwrap();
        assert_eq!(
            gpu.resident_image_bytes(),
            4 * 1024 * 1024,
            "an application-owned image must remain warm even off-screen"
        );
        drop(image);
        let pixels = gpu.render(&mut painter, &empty, [0., 0., 1., 1.]).unwrap();
        assert_eq!(
            gpu.resident_image_bytes(),
            0,
            "a cache-only image cannot be reused and must release GPU residency"
        );
        assert!(pixels
            .pixels()
            .iter()
            .all(|p| p.blue() == 255 && p.alpha() == 255));
    }

    #[test]
    fn opaque_image_staging_borrows_pixels_and_alpha_conversion_is_exact() {
        let opaque = [255, 128, 64, 255, 0, 0, 0, 0];
        let result = unpremultiply(&opaque);
        assert_eq!(
            result.as_ptr(),
            opaque.as_ptr(),
            "unchanged RGBA must not allocate a staging copy"
        );
        assert_eq!(&*result, &opaque);
        assert_eq!(&*unpremultiply(&[128, 64, 0, 128]), &[255, 128, 0, 128]);
    }
    #[test]
    #[ignore = "timing report; not a performance threshold"]
    fn opaque_upload_staging_timing() {
        use std::{hint::black_box, time::Instant};
        let data = [255, 128, 64, 255].repeat(2048 * 2048);
        let old = |data: &[u8]| {
            let mut out = data.to_vec();
            for p in out.as_chunks_mut::<4>().0.iter_mut() {
                let a = u16::from(p[3]);
                if a != 0 && a != 255 {
                    for c in &mut p[..3] {
                        *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
            out
        };
        black_box(old(black_box(&data)));
        black_box(unpremultiply(black_box(&data)));
        let iterations = 30;
        let start = Instant::now();
        for _ in 0..iterations {
            black_box(old(black_box(&data)));
        }
        let before = start.elapsed().as_secs_f64() * 1000. / f64::from(iterations);
        let start = Instant::now();
        for _ in 0..iterations {
            black_box(unpremultiply(black_box(&data)));
        }
        let after = start.elapsed().as_secs_f64() * 1000. / f64::from(iterations);
        println!("opaque 2048x2048 staging (16 MiB), {iterations} iterations: before={before:.3}ms after={after:.3}ms; temporary copied bytes 16777216 -> 0");
    }
    #[test]
    fn image_preflight_bounds_bytes_dimensions_and_deduplicates_handles() {
        let a = (1, 4096, 4096, 64 * 1024 * 1024);
        assert_eq!(admit_images([a, a].into_iter(), 8192).unwrap().len(), 1);
        assert_eq!(
            admit_images([a, (2, 4096, 4096, 64 * 1024 * 1024)].into_iter(), 8192),
            Err("image residency")
        );
        assert_eq!(
            admit_images([(1, 8193, 1, 8193 * 4)].into_iter(), 8192),
            Err("image dimensions")
        );
        assert_eq!(
            admit_images([(1, 4096, 1, 4096 * 4)].into_iter(), 2048),
            Err("image dimensions")
        );
        assert_eq!(
            admit_images(
                [(1, 8192, 1, 8192 * 4), (2, 1, 8192, 8192 * 4)].into_iter(),
                8192
            ),
            Err("image atlas packing")
        );
        assert_eq!(
            admit_images([(1, 1, 1, usize::MAX), (2, 1, 1, 4)].into_iter(), 8192),
            Err("image residency")
        );
    }
    #[test]
    fn premultiplied_and_straight_alpha_shaders_parse_and_validate() {
        for post in [false, true] {
            let module = wgpu::naga::front::wgsl::parse_str(&shader_source(post)).unwrap();
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
        }
    }
    #[test]
    fn metal_surface_encoding_compensates_for_pinned_wgpu_alpha_advertisement() {
        use wgpu::{Backend, CompositeAlphaMode::*};
        // Our pinned Metal HAL only calls setOpaque(false) for PostMultiplied:
        // it does not turn CAMetalLayer into a straight-alpha compositor.
        assert!(!present_straight_alpha(Backend::Metal, PostMultiplied));
        assert!(!present_straight_alpha(Backend::Metal, PreMultiplied));
        assert!(!present_straight_alpha(Backend::Metal, Opaque));
        for backend in [
            Backend::Vulkan,
            Backend::Dx12,
            Backend::Gl,
            Backend::BrowserWebGpu,
        ] {
            assert!(present_straight_alpha(backend, PostMultiplied));
            assert!(!present_straight_alpha(backend, PreMultiplied));
            assert!(!present_straight_alpha(backend, Opaque));
        }
    }
    #[test]
    #[ignore = "requires real GPU; checks presentation shader pixels, not the OS compositor"]
    fn actual_gpu_present_shader_encodes_metal_and_straight_compositors() {
        let gpu = GpuOffscreenRenderer::new().expect("GPU required");
        let device = &gpu.device;
        let extent = wgpu::Extent3d {
            width: 3,
            height: 1,
            depth_or_array_layers: 1,
        };
        let make_texture = |usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("presentation alpha regression"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage,
                view_formats: &[],
            })
        };
        let input =
            make_texture(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let straight = [255, 255, 255, 26, 0, 128, 255, 128, 12, 34, 56, 255];
        gpu.queue.write_texture(
            input.as_image_copy(),
            &straight,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(12),
                rows_per_image: Some(1),
            },
            extent,
        );
        let output =
            make_texture(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        for (backend, alpha, expected) in [
            (
                wgpu::Backend::Metal,
                wgpu::CompositeAlphaMode::PostMultiplied,
                [26, 26, 26, 26, 0, 64, 128, 128, 12, 34, 56, 255],
            ),
            (
                wgpu::Backend::Metal,
                wgpu::CompositeAlphaMode::PreMultiplied,
                [26, 26, 26, 26, 0, 64, 128, 128, 12, 34, 56, 255],
            ),
            (
                wgpu::Backend::Vulkan,
                wgpu::CompositeAlphaMode::PostMultiplied,
                straight,
            ),
        ] {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(
                    shader_source(present_straight_alpha(backend, alpha)).into(),
                ),
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &input.create_view(&Default::default()),
                    ),
                }],
            });
            let mut commands = device.create_command_encoder(&Default::default());
            {
                let view = output.create_view(&Default::default());
                let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
            }
            commands.copy_texture_to_buffer(
                output.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: Some(1),
                    },
                },
                extent,
            );
            gpu.queue.submit([commands.finish()]);
            let (send, receive) = std::sync::mpsc::channel();
            readback
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let _ = send.send(result);
                });
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            receive
                .recv_timeout(std::time::Duration::from_secs(30))
                .unwrap()
                .unwrap();
            {
                let pixels = readback.slice(..).get_mapped_range().unwrap();
                for (a, b) in pixels[..12].iter().zip(expected) {
                    assert!(
                        a.abs_diff(b) <= 1,
                        "{backend:?}/{alpha:?}: {:?} != {expected:?}",
                        &pixels[..12]
                    );
                }
            }
            readback.unmap();
        }
    }
    #[test]
    fn transparent_modes_are_explicit_and_prefer_premultiplied() {
        use wgpu::CompositeAlphaMode::*;
        assert_eq!(
            alpha_mode(&[Opaque, PostMultiplied, PreMultiplied]),
            Some(PreMultiplied)
        );
        assert_eq!(alpha_mode(&[Opaque, PostMultiplied]), Some(PostMultiplied));
        assert_eq!(alpha_mode(&[Opaque, Auto, Inherit]), None);
    }

    #[test]
    fn x11_opaque_only_surfaces_keep_gpu_chrome_without_claiming_alpha() {
        use wgpu::CompositeAlphaMode::*;
        for (modes, expected) in [
            (vec![Opaque], Opaque),
            (vec![Inherit], Inherit),
            (vec![Inherit, Opaque], Opaque),
        ] {
            assert_eq!(negotiated_alpha_mode(&modes, true, true), Ok(expected));
            assert_eq!(negotiated_alpha_mode(&modes, false, true), Ok(expected));
            assert!(!alpha_is_transparent(expected));
            // Platform-owned mobile/web surfaces and other native backends
            // retain the strict transparent-surface contract.
            assert!(negotiated_alpha_mode(&modes, true, false).is_err());
        }
        assert_eq!(
            negotiated_alpha_mode(&[Opaque, PostMultiplied, PreMultiplied], true, true),
            Ok(PreMultiplied)
        );
        assert!(negotiated_alpha_mode(&[], true, true).is_err());
        assert!(negotiated_alpha_mode(&[Auto], true, true).is_err());
        assert!(negotiated_alpha_mode(&[PreMultiplied], false, true).is_err());
        for alpha in [PreMultiplied, PostMultiplied] {
            assert_eq!(
                negotiated_alpha_mode(&[Opaque, alpha], true, true),
                Ok(alpha)
            );
            assert!(alpha_is_transparent(alpha));
        }
    }
}
