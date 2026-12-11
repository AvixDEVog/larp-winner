//! The display planes of a present, drawn into the window's back buffer.
//!
//! The title hands the display one or two planes with each present
//! (`frame_end`): its back buffer, and, where its video settings ask for a
//! user interface of its own size (its Series S preset does), a second
//! back buffer that its HUD phase draws the whole interface into: start
//! screen, menus, map, HUD (`pass_rphase_hud_postfx_q`; with one plane it
//! draws the interface into a target of its own and lays that over its
//! back buffer itself). Each plane covers the whole screen (the placement
//! it passes is the constant 0, 0, 1, 1) whatever its size, and the
//! console's display lays them over each other.
//!
//! Here the window's back buffer is the screen: every plane is drawn over
//! all of it, stretched if it is of another size, the base plane as it is
//! and each other one, in the order the title gives them, blended over what
//! is there by its alpha. The blend takes the plane's colours as already
//! weighted by its alpha (one, one minus alpha): that is what blending
//! interface elements into a cleared target leaves in it.
//!
//! The base is the first plane, except under an HDR output mode with two
//! planes: there `frame_end` gives the interface first (sRGB, 8 bits) and
//! the scene second (HDR10 colour space, 10 bits), and the scene is the
//! base, the interface blended over it (`queue::base_plane`).
//!
//! Not read in the title: the blend its own one-plane path uses for the
//! same picture.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

const SOURCE: &str = r#"
Texture2D<float4> plane : register(t0);
SamplerState stretch : register(s0);
cbuffer Params : register(b0) {
    float exposure_mul;
    float paper_white_nits;
    uint flags;
};
struct Corner {
    float4 at : SV_Position;
    float2 uv : TEXCOORD0;
};
Corner corner(uint i : SV_VertexID) {
    Corner c;
    c.uv = float2(float(i & 1), float(i >> 1)) * 2.0;
    c.at = float4(c.uv.x * 2.0 - 1.0, 1.0 - c.uv.y * 2.0, 0.0, 1.0);
    return c;
}
float3 pq_to_linear(float3 pq) {
    float3 p = pow(max(pq, 0.0), 1.0 / 78.84375);
    float3 num = max(p - 0.8359375, 0.0);
    float3 den = max(18.8515625 - 18.6875 * p, 1e-6);
    return pow(num / den, 1.0 / 0.1593017578125) * 10000.0;
}
float3 linear_to_pq(float3 nits) {
    float3 y = saturate(nits / 10000.0);
    float3 p = pow(y, 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p), 78.84375);
}
float4 encode_output(float4 col) {
    // flags & 2: SDR UI plane over HDR10 PQ back buffer (un-premultiply before sRGB->PQ, then re-premultiply)
    if ((flags & 2u) != 0u) {
        float alpha = saturate(col.a);
        float3 straight = col.rgb / max(alpha, 1e-4);
        float3 lin709 = pow(saturate(straight), 2.2);
        float3 lin2020 = float3(
            0.6274039 * lin709.r + 0.3292830 * lin709.g + 0.0433131 * lin709.b,
            0.0690973 * lin709.r + 0.9195404 * lin709.g + 0.0113623 * lin709.b,
            0.0163914 * lin709.r + 0.0880133 * lin709.g + 0.8955953 * lin709.b
        );
        col.rgb = linear_to_pq(lin2020 * paper_white_nits) * alpha;
        col.a = alpha;
        return col;
    }
    if (exposure_mul != 1.0) {
        if ((flags & 1u) != 0u) {
            col.rgb = linear_to_pq(pq_to_linear(col.rgb) * exposure_mul);
        } else {
            float3 lin = pow(max(col.rgb, 0.0), 2.2) * exposure_mul;
            col.rgb = pow(saturate(lin), 1.0 / 2.2);
        }
    }
    return col;
}
float4 texel(Corner c) : SV_Target {
    float4 col = plane.Sample(stretch, c.uv);
    // flags & 4: speckle filter, never on a blended plane: lone bright or dark pixels, against
    // the 8 around them, and specks two or three pixels wide, against the ring two pixels out.
    if ((flags & 4u) != 0u) {
        uint w, h;
        plane.GetDimensions(w, h);
        float2 px = 1.0 / float2(max(w, 1u), max(h, 1u));
        float3 luma = float3(0.299, 0.587, 0.114);
        float3 mx = 0, mn = 1e9, sum = 0;
        // larp-winner: the brightest of the 8 by luma, a colour that is in the picture. A bright
        // speck used to become `mx`, each channel's greatest of the 8 taken apart: where the 8
        // differ in hue (an edge, glints on water) that is a colour none of them has, a coloured
        // fringe. Which pixels count as specks is as before.
        float3 brightest = 0;
        float lb = -1.0;
        [unroll] for (int i = 0; i < 9; i++) {
            if (i == 4) continue;
            float3 t = plane.SampleLevel(stretch, c.uv + float2(i % 3 - 1, i / 3 - 1) * px, 0).rgb;
            mx = max(mx, t);
            mn = min(mn, t);
            sum += t;
            float lt = dot(t, luma);
            if (lt > lb) {
                lb = lt;
                brightest = t;
            }
        }
        float lc = dot(col.rgb, luma);
        float ln = dot(mn, luma);
        if (lc > dot(mx, luma) * 1.8 + 0.12) col.rgb = brightest;
        else if (lc < ln * 0.35 && ln > 0.08) col.rgb = sum / 8.0;
        else {
            float3 rmx = 0, rsum = 0;
            [unroll] for (int j = 0; j < 25; j++) {
                int dx = j % 5 - 2, dy = j / 5 - 2;
                if (max(abs(dx), abs(dy)) != 2) continue;
                float3 t = plane.SampleLevel(stretch, c.uv + float2(dx, dy) * px, 0).rgb;
                rmx = max(rmx, t);
                rsum += t;
            }
            if (lc > dot(rmx, luma) * 1.6 + 0.10) col.rgb = rsum / 16.0;
        }
    }
    return encode_output(col);
}
// A plane larger than the target: each target pixel is the average of the
// plane's texels under its footprint, each weighted by how much of it is
// covered (an area filter). The footprint in texels is the uv's step from
// one target pixel to the next times the plane's size (uv runs 0..1 over
// the target).
float4 area(Corner c) : SV_Target {
    uint w, h;
    plane.GetDimensions(w, h);
    float2 size = float2(w, h);
    float2 step = float2(abs(ddx(c.uv.x)), abs(ddy(c.uv.y))) * size;
    float2 lo = c.uv * size - 0.5 * step;
    float2 hi = lo + step;
    int2 first = int2(floor(lo));
    int2 last = min(int2(ceil(hi)) - 1, first + 7);
    int2 most = int2(w, h) - 1;
    float4 sum = 0.0;
    float total = 0.0;
    [loop] for (int y = first.y; y <= last.y; ++y) {
        float wy = max(min(hi.y, y + 1.0) - max(lo.y, float(y)), 0.0);
        [loop] for (int x = first.x; x <= last.x; ++x) {
            float wx = max(min(hi.x, x + 1.0) - max(lo.x, float(x)), 0.0);
            float k = wx * wy;
            sum += k * plane.Load(int3(clamp(int2(x, y), int2(0, 0), most), 0));
            total += k;
        }
    }
    return encode_output(sum / max(total, 1e-6));
}
// LARP Winner: one of the layer's own panels (`crate::overlay`), drawn over
// its place in the target texel for texel. The panel's texels are display
// colours (sRGB) already weighted by their alpha. flags & 3: 0 the target
// takes display values as they are; 1 an HDR10 target (BT.2020 in PQ, white
// at paper white, as `crate::hdr::pq_word` has it); 2 a float target
// (linear).
float4 panel(Corner c) : SV_Target {
    float4 col = plane.Sample(stretch, c.uv);
    uint mode = flags & 3u;
    if (mode == 0u) return col;
    float alpha = saturate(col.a);
    float3 straight = saturate(col.rgb / max(alpha, 1e-4));
    if (mode == 1u) {
        float3 lin709 = pow(straight, 2.2);
        float3 lin2020 = float3(
            0.6274039 * lin709.r + 0.3292830 * lin709.g + 0.0433131 * lin709.b,
            0.0690973 * lin709.r + 0.9195404 * lin709.g + 0.0113623 * lin709.b,
            0.0163914 * lin709.r + 0.0880133 * lin709.g + 0.8955953 * lin709.b
        );
        return float4(linear_to_pq(lin2020 * paper_white_nits) * alpha, alpha);
    }
    float3 low = straight / 12.92;
    float3 high = pow((straight + 0.055) / 1.055, 2.4);
    float3 lin = float3(
        straight.r <= 0.04045 ? low.r : high.r,
        straight.g <= 0.04045 ? low.g : high.g,
        straight.b <= 0.04045 ? low.b : high.b
    );
    return float4(lin * alpha, alpha);
}
"#;

/// Live exposure offset in EV (`LARP_EXPOSURE`, -2.0 to +2.0, 0.0 = off), stored as f32 bits.
static EXPOSURE_EV: AtomicU32 = AtomicU32::new(0);

/// Sets the live exposure offset in EV (clamped to `-2.0..=2.0`, 0.0 = off).
pub fn ask_exposure(ev: f64) {
    let clamped = if ev.is_finite() { (ev as f32).clamp(-2.0, 2.0) } else { 0.0 };
    EXPOSURE_EV.store(clamped.to_bits(), Ordering::Relaxed);
}

/// Current exposure offset in EV.
pub fn exposure_ev() -> f32 {
    f32::from_bits(EXPOSURE_EV.load(Ordering::Relaxed))
}

/// GIMZZY: the speckle filter, from the F10 menu.
static SPECKLE: AtomicBool = AtomicBool::new(false);

/// Turns the speckle filter (lone bright or dark pixels cleaned) on or off.
pub fn ask_speckle(on: bool) {
    SPECKLE.store(on, Ordering::Relaxed);
}

fn speckle_active() -> bool {
    SPECKLE.load(Ordering::Relaxed)
}

/// Whether the first plane must be drawn, not copied: an exposure offset or the speckle filter.
pub(crate) fn exposure_active() -> bool {
    exposure_ev().abs() > 1e-4 || speckle_active()
}

/// Status string for the F10 settings menu.
pub fn exposure_status() -> String {
    let ev = exposure_ev();
    if ev.abs() <= 1e-4 {
        String::new()
    } else {
        format!("Active: {ev:+.2} EV ({:.2}x linear brightness).", ev.exp2())
    }
}

/// Views of planes, in a heap of ours used as a ring: a view lasts until
/// its list has run, and a present records one for each plane it draws.
const VIEWS: u32 = 64;

/// What the planes are drawn with: the heap of their views, the root
/// signature, and a pipeline for each back buffer format, blending or not
/// (`None`: the host refused).
struct Pass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    root: ID3D12RootSignature,
    /// By target format, blending, and area filter (else the stretch).
    made: Mutex<Vec<(i32, bool, bool, Option<ID3D12PipelineState>)>>,
    /// LARP Winner: by target format, the pipelines that blend one of the
    /// layer's panels over the target ([`record_panel`]).
    panels: Mutex<Vec<(i32, Option<ID3D12PipelineState>)>>,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass(device: &ID3D12Device) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| match Pass::new(device) {
        Ok(pass) => Some(pass),
        Err(e) => {
            tracing::warn!(error = %e, "present planes: nothing to draw them with, only the first is shown, if it has the window's size");
            None
        }
    })
    .as_ref()
}

impl Pass {
    fn new(device: &ID3D12Device) -> windows::core::Result<Pass> {
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        let range = D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
        };
        let params = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 1, pDescriptorRanges: &range },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: 3,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        // SAFETY: the description points at the live parameter, range and
        // sampler; the blob's bytes are used before it is dropped; plain
        // heap creation and queries.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: VIEWS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            Ok(Pass {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                root,
                made: Mutex::default(),
                panels: Mutex::default(),
            })
        }
    }

    /// The pipeline that draws into a target of `format`, blending over it
    /// (`blend`) or not, with the area filter (`area`, for a plane larger
    /// than the target) or the stretch.
    fn pipeline(&self, device: &ID3D12Device, format: DXGI_FORMAT, blend: bool, area: bool) -> Option<ID3D12PipelineState> {
        let mut made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, _, _, pipeline)) = made.iter().find(|m| (m.0, m.1, m.2) == (format.0, blend, area)) {
            return pipeline.clone();
        }
        let pipeline = match self.make(device, format, blend, if area { windows::core::s!("area") } else { windows::core::s!("texel") }) {
            Ok(pipeline) => Some(pipeline),
            Err(e) => {
                tracing::warn!(error = %e, format = format.0, blend, area, "present planes: no pipeline to draw one, it is not shown");
                None
            }
        };
        made.push((format.0, blend, area, pipeline.clone()));
        pipeline
    }

    /// LARP Winner: the pipeline that blends a panel over a target of
    /// `format`; none where the host refused it (said once).
    fn panel_pipeline(&self, device: &ID3D12Device, format: DXGI_FORMAT) -> Option<ID3D12PipelineState> {
        let mut made = self.panels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, pipeline)) = made.iter().find(|m| m.0 == format.0) {
            return pipeline.clone();
        }
        let pipeline = match self.make(device, format, true, windows::core::s!("panel")) {
            Ok(pipeline) => Some(pipeline),
            Err(e) => {
                tracing::warn!(error = %e, format = format.0, "the layer's panels: no pipeline to blend them with, they are shown solid");
                None
            }
        };
        made.push((format.0, pipeline.clone()));
        pipeline
    }

    /// The pipeline of the pixel shader `entry` for a target of `format`.
    fn make(&self, device: &ID3D12Device, format: DXGI_FORMAT, blend: bool, entry: windows::core::PCSTR) -> windows::core::Result<ID3D12PipelineState> {
        use windows::core::s;
        let vs = crate::host::compile(SOURCE, s!("corner"), s!("vs_5_1"))?;
        let ps = crate::host::compile(SOURCE, entry, s!("ps_5_1"))?;
        let code = |bytes: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: bytes.as_ptr().cast(), BytecodeLength: bytes.len() };
        let mut blending = D3D12_BLEND_DESC::default();
        blending.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: blend.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };
        let mut targets = [DXGI_FORMAT_UNKNOWN; 8];
        targets[0] = format;
        // SAFETY: the description points at live data through the call.
        unsafe {
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                VS: code(&vs[..]),
                PS: code(&ps[..]),
                BlendState: blending,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: targets,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            device.CreateGraphicsPipelineState(&desc)
        }
    }
}

/// Records into `list`, a list of the layer's own, the draw of `plane`
/// over all of `back`: `back` a render target of `size` and `format`,
/// `plane` readable by pixel shaders and viewed as `viewed`; blended over
/// what `back` holds (`blend`) or in place of it. The draw sets the list's
/// descriptor heap, root signature, pipeline, target, viewport, scissor
/// and topology and puts none of them back. False if nothing was drawn.
pub(crate) fn record(
    host: &crate::host::Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
    plane: &ID3D12Resource,
    viewed: DXGI_FORMAT,
    blend: bool,
) -> bool {
    let Some(pass) = pass(&host.device) else { return false };
    // A plane larger than the target either way is scaled down with the
    // area filter; any other with the stretch, as always (with the window's
    // picture the size of the largest plane, as unless `LARP_PRESENT_SIZE`
    // is `output`, no plane is larger).
    // SAFETY: a live resource.
    let of = unsafe { plane.GetDesc() };
    let area = of.Width > u64::from(size[0]) || of.Height > size[1];
    let Some(pipeline) = pass.pipeline(&host.device, format, blend, area) else { return false };
    let slot = pass.next.fetch_add(1, Ordering::Relaxed) % VIEWS;
    let view = D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: viewed,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let cpu = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: pass.cpu + (slot * pass.step) as usize };
    let gpu = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu + u64::from(slot * pass.step) };
    let target = host.rtv(0, Some(back), None);
    // SAFETY: an open list; a slot of our heap; live resources and objects
    // (the pass's own live as long as the process).
    unsafe {
        host.device.CreateShaderResourceView(plane, Some(&view), cpu);
        crate::shows::wrote(cpu, Some(plane), "as a pass's view of a plane");
        list.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        list.SetGraphicsRootSignature(&pass.root);
        list.SetPipelineState(&pipeline);
        list.SetGraphicsRootDescriptorTable(0, gpu);
        let hdr = crate::hdr::hdr_active();
        let exposure_mul = if blend { 1.0f32 } else { exposure_ev().exp2() };
        let paper_white = crate::hdr::paper_white();
        let flags: u32 = if hdr && blend {
            2
        } else if hdr {
            1
        } else {
            0
        };
        let flags = flags | if !blend && speckle_active() { 4 } else { 0 };
        let constants = [exposure_mul.to_bits(), paper_white.to_bits(), flags];
        list.SetGraphicsRoot32BitConstants(1, constants.len() as u32, constants.as_ptr().cast(), 0);
        list.OMSetRenderTargets(1, Some(&target), false, None);
        list.RSSetViewports(&[D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: size[0] as f32,
            Height: size[1] as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        }]);
        list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: size[0] as i32, bottom: size[1] as i32 }]);
        list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4));
        list.DrawInstanced(3, 1, 0, 0);
    }
    true
}

/// LARP Winner: how a panel's display colours go into the target
/// ([`record_panel`]): as they are, as HDR10 (PQ at a paper white in
/// nits), or linear for a float target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PanelColours {
    Display,
    Hdr10(f32),
    Linear,
}

/// LARP Winner: whether a panel can be blended over a target of `format`
/// here: the pass and its pipeline are there (made at the first asking).
pub(crate) fn panel_ready(device: &ID3D12Device, format: DXGI_FORMAT) -> bool {
    pass(device).is_some_and(|pass| pass.panel_pipeline(device, format).is_some())
}

/// LARP Winner: records into `list` the draw of `panel`, a texture of
/// `extent` readable by pixel shaders whose texels are display colours
/// weighted by their alpha, over `extent` pixels of the target at `at`,
/// blended by that alpha. `target` is a view of the target, a render target
/// of `format`. Like [`record`] it sets the list's heap, root signature,
/// pipeline, target, viewport, scissor and topology and puts none back.
/// False if nothing was drawn.
pub(crate) fn record_panel(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    target: D3D12_CPU_DESCRIPTOR_HANDLE,
    format: DXGI_FORMAT,
    panel: &ID3D12Resource,
    at: [u32; 2],
    extent: [u32; 2],
    colours: PanelColours,
) -> bool {
    let Some(pass) = pass(device) else { return false };
    pass.record_panel(device, list, target, format, panel, at, extent, colours)
}

impl Pass {
    #[allow(clippy::too_many_arguments)]
    fn record_panel(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        target: D3D12_CPU_DESCRIPTOR_HANDLE,
        format: DXGI_FORMAT,
        panel: &ID3D12Resource,
        at: [u32; 2],
        extent: [u32; 2],
        colours: PanelColours,
    ) -> bool {
        let Some(pipeline) = self.panel_pipeline(device, format) else { return false };
        let slot = self.next.fetch_add(1, Ordering::Relaxed) % VIEWS;
        let view = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
            },
        };
        let cpu = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cpu + (slot * self.step) as usize };
        let gpu = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.gpu + u64::from(slot * self.step) };
        let (white, flags) = match colours {
            PanelColours::Display => (0.0f32, 0u32),
            PanelColours::Hdr10(white) => (white, 1),
            PanelColours::Linear => (0.0, 2),
        };
        // SAFETY: an open list; a slot of our heap; live resources and
        // objects (the pass's own live as long as it does).
        unsafe {
            device.CreateShaderResourceView(panel, Some(&view), cpu);
            crate::shows::wrote(cpu, Some(panel), "as a pass's view of a panel");
            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetGraphicsRootSignature(&self.root);
            list.SetPipelineState(&pipeline);
            list.SetGraphicsRootDescriptorTable(0, gpu);
            let constants = [1.0f32.to_bits(), white.to_bits(), flags];
            list.SetGraphicsRoot32BitConstants(1, constants.len() as u32, constants.as_ptr().cast(), 0);
            list.OMSetRenderTargets(1, Some(&target), false, None);
            // The corner shader's triangle covers the viewport, the
            // texture once across it: a texel to a pixel.
            list.RSSetViewports(&[D3D12_VIEWPORT {
                TopLeftX: at[0] as f32,
                TopLeftY: at[1] as f32,
                Width: extent[0] as f32,
                Height: extent[1] as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]);
            list.RSSetScissorRects(&[RECT {
                left: at[0] as i32,
                top: at[1] as i32,
                right: (at[0] + extent[0]) as i32,
                bottom: (at[1] + extent[1]) as i32,
            }]);
            list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4));
            list.DrawInstanced(3, 1, 0, 0);
        }
        true
    }
}

#[cfg(test)]
mod shader_tests {
    use windows::core::s;

    /// The planes' shader compiles at each entry the layer uses (the speckle filter is in `texel`).
    #[test]
    fn the_planes_shader_compiles() {
        for (entry, target) in
            [(s!("corner"), s!("vs_5_1")), (s!("texel"), s!("ps_5_1")), (s!("area"), s!("ps_5_1")), (s!("panel"), s!("ps_5_1"))]
        {
            let code = crate::host::compile(super::SOURCE, entry, target).expect("the shader compiles");
            assert!(!code.is_empty());
        }
    }

    /// A bright speck takes the brightest neighbour, not each channel's greatest taken apart.
    #[test]
    fn a_bright_speck_takes_a_neighbours_colour() {
        assert!(super::SOURCE.contains("col.rgb = brightest;"));
        assert!(!super::SOURCE.contains("col.rgb = mx;"));
    }
}
