//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

/// larp-winner `LARP_ANISOTROPY=<2..16>` (off unless set): samplers the title made anisotropic
/// filter at this level at least (the console build asks for 2x to 8x). Sharper ground and
/// road textures at flat angles; samplers that are not anisotropic stay as they are.
pub(crate) fn anisotropy_floor() -> Option<u32> {
    static FLOOR: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *FLOOR.get_or_init(|| {
        let floor = parse_floor(std::env::var("LARP_ANISOTROPY").ok().as_deref());
        if let Some(n) = floor {
            tracing::info!("samplers: anisotropic ones filter at {n}x at least (LARP_ANISOTROPY)");
        }
        floor
    })
}

fn parse_floor(text: Option<&str>) -> Option<u32> {
    let n: u32 = text?.trim().trim_end_matches(['x', 'X']).parse().ok()?;
    (2..=16).contains(&n).then_some(n)
}

/// The level a sampler filters at on the host: the title's `level`, raised to `floor` when the
/// sampler is anisotropic (`anisotropic`: its filter says so and its level is over 1).
pub(crate) fn raised(level: u32, anisotropic: bool, floor: Option<u32>) -> u32 {
    match floor {
        Some(n) if anisotropic && level > 1 => level.max(n).min(16),
        _ => level,
    }
}

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let aniso = self.mag >= 2 || self.min >= 2;
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let filter = if aniso {
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if aniso {
                raised(self.anisotropy.clamp(1, 16), true, anisotropy_floor())
            } else {
                1
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// The host's LOD bias for a console sampler's two: the title puts its upscaler's bias in the
/// second (-1.58 at 2/3 scale, -2 at half), which was dropped, so textures were soft under an
/// upscaler. The second is held to the console field's range and the sum to the host's; a second
/// that is not a number adds nothing. (As larp-frontier 6d88d32, after mythical.)
fn level_bias(first: f32, second: f32) -> f32 {
    let second = if second.is_nan() { 0.0 } else { second.clamp(-2.0, 1.9375) };
    if second == 0.0 {
        return first;
    }
    (first + second).clamp(-16.0, 15.99)
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: level_bias(f(11), f(12)),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

#[cfg(test)]
mod anisotropy_tests {
    use super::{parse_floor, raised};

    #[test]
    fn the_switch_reads_a_level_from_2_to_16() {
        assert_eq!(parse_floor(None), None);
        assert_eq!(parse_floor(Some("16")), Some(16));
        assert_eq!(parse_floor(Some(" 8x ")), Some(8));
        for bad in ["", "0", "1", "17", "on", "-4"] {
            assert_eq!(parse_floor(Some(bad)), None, "{bad}");
        }
    }

    #[test]
    fn only_anisotropic_samplers_are_raised_and_never_lowered() {
        assert_eq!(raised(4, true, None), 4);
        assert_eq!(raised(4, true, Some(16)), 16);
        assert_eq!(raised(2, true, Some(8)), 8);
        assert_eq!(raised(16, true, Some(8)), 16);
        // A linear or point sampler (level 1, or a filter that is not anisotropic) stays.
        assert_eq!(raised(1, true, Some(16)), 1);
        assert_eq!(raised(4, false, Some(16)), 4);
    }
}

#[cfg(test)]
mod bias_tests {
    use super::level_bias;

    #[test]
    fn the_second_bias_is_added_within_its_range() {
        assert_eq!(level_bias(0.0, 0.0), 0.0);
        assert_eq!(level_bias(-0.5, -1.58), -0.5 - 1.58);
        assert_eq!(level_bias(0.0, -9.0), -2.0);
        assert_eq!(level_bias(0.0, 9.0), 1.9375);
        assert_eq!(level_bias(1.0, f32::NAN), 1.0);
        assert_eq!(level_bias(-15.5, -2.0), -16.0);
    }
}
