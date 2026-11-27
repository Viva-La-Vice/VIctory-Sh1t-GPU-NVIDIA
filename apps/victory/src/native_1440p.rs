//! A 2560x1440 SDR display for the supported Series X retail image (GTA VI
//! 1.0.2.1): the title presents at 3840x2160 on Series X, its scene drawn at
//! 2560x1440 and scaled up by its own temporal pass. With 1440p asked for
//! (`VICTORY_NATIVE_1440P=1`, or `VICTORY_RENDER_1080P=1` for a 1920x1080
//! scene scaled to 1440p), the image's SDR display mode, the scanout
//! reservation, the temporal scene scale and the Settings viewport load are
//! patched before it is mapped: the title then makes a 1440p output, and no
//! 4K pass runs.
//!
//! Ported from DexNom's fork (DexNom/VIctory, `apps/victory/src/native_1440p.rs`,
//! GPL-3.0-or-later), its native 1440p part only. Every field is checked
//! against the stock bytes first: another build is refused, not patched.

use anyhow::{Context, Result, ensure};
use victory_formats::texture::{Dimension, Swizzle, Texture, TextureDesc};
use victory_hle::streamline::Mode;
use victory_loader::PreparedImage;

const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
pub(super) const WIDTH: u32 = 2560;
pub(super) const HEIGHT: u32 = 1440;
/// The Series S profile the renderer 6 experiment keeps: 1280x720 drawn into
/// a 1920x1080 output. The title's own temporal pass does the scaling.
pub(super) const SERIES_S_RENDER_WIDTH: u32 = 1280;
pub(super) const SERIES_S_RENDER_HEIGHT: u32 = 720;
pub(super) const SERIES_S_OUTPUT_WIDTH: u32 = 1920;
pub(super) const SERIES_S_OUTPUT_HEIGHT: u32 = 1080;
const SDR_MODE: u32 = 0x0615_c100;
const STOCK_SDR_MODE: [u8; 16] = [0, 15, 0, 0, 112, 8, 0, 0, 60, 0, 0, 0, 1, 0, 0, 0];
const SCANOUT_RESERVATION: u32 = 0x0247_ad4a;
const TEMPORAL_SCALE: u32 = 0x028f_1e7e;
const UI_VIEWPORT_LOAD: u32 = 0x0580_48d4;

/// Patches `image` for a 2560x1440 output; the scene is drawn at 2560x1440,
/// or at 1920x1080 with `render_1080p`. Returns the scene's size.
pub(super) fn prepare(image: &mut PreparedImage, render_1080p: bool) -> Result<(u32, u32)> {
    ensure!(
        image.original_hash.to_hex().as_str() == RETAIL_BUILD,
        "1440p output is only known for the retail build {RETAIL_BUILD}"
    );

    let mode = field::<16>(image, SDR_MODE)?;
    ensure!(*mode == STOCK_SDR_MODE, "unexpected Series X SDR mode");
    mode[..4].copy_from_slice(&WIDTH.to_le_bytes());
    mode[4..8].copy_from_slice(&HEIGHT.to_le_bytes());

    // Two 64 KiB-aligned, tiled RGBA8 scanout buffers. The reservation is
    // rounded to 2 MiB, matching the title's allocation check.
    let texture = Texture::new(&TextureDesc {
        dimension: Dimension::Tex2d,
        width: WIDTH,
        height: HEIGHT,
        depth_or_array: 1,
        mips: 1,
        format: 28,
        samples: 1,
        swizzle: Swizzle::SW_64KB_D_X,
    })
    .map_err(|error| anyhow::anyhow!("1440p scanout layout: {error:?}"))?;
    let pool_size =
        u32::try_from((texture.size.next_multiple_of(64 * 1024) * 2).next_multiple_of(2 << 20))?;
    let reservation = field::<5>(image, SCANOUT_RESERVATION)?;
    ensure!(*reservation == [0xb9, 0, 0, 0, 4], "unexpected Series X scanout reservation");
    reservation[1..].copy_from_slice(&pool_size.to_le_bytes());

    let scale = field::<4>(image, TEMPORAL_SCALE)?;
    ensure!(*scale == (2.0f32 / 3.0).to_le_bytes(), "unexpected Series X temporal scene scale");
    let (render_width, render_height) = if render_1080p { (1920, 1080) } else { (WIDTH, HEIGHT) };
    *scale = (render_width as f32 / WIDTH as f32).to_le_bytes();

    // Settings lays out its preview panels with a viewport setter of its
    // own that loads the legacy UI size (3840x2160) even when a 1440p UI
    // surface was made: it reads the selected SDR mode instead.
    let viewport = field::<8>(image, UI_VIEWPORT_LOAD)?;
    ensure!(
        *viewport == [0xc5, 0xfb, 0x10, 0x0d, 0x10, 0xf0, 0x13, 0x05],
        "unexpected Settings viewport size load"
    );
    let displacement = (SDR_MODE as i32) - (UI_VIEWPORT_LOAD as i32 + 8);
    viewport[4..].copy_from_slice(&displacement.to_le_bytes());
    Ok((render_width, render_height))
}

/// The title's renderer selection: `mov eax, 6; cmovne eax, ecx` (the
/// title's own temporal pass, or on Series S with the upscaler there the
/// FidelityFX path, 7).
const RENDERER_SELECTION: u32 = 0x007e_9421;
const STOCK_RENDERER_SELECTION: [u8; 8] = [0xb8, 6, 0, 0, 0, 0x0f, 0x45, 0xc1];
/// The FidelityFX path's render size: the console check's result (Series S)
/// is noted as the FidelityFX quality mode and picks the scaled branch
/// (`movzx eax, al; mov [r14+0x90], eax; test al, al; jne`), whose scale
/// multiplies the output size.
const UPSCALER_SIZING: u32 = 0x028e_f69a;
const STOCK_UPSCALER_SIZING: [u8; 14] = [0x0f, 0xb6, 0xc0, 0x41, 0x89, 0x86, 0x90, 0, 0, 0, 0x84, 0xc0, 0x75, 0x0a];
/// The native branch's load of 1.0, and the scaled branch's of the scale.
const NATIVE_LOAD: u32 = 0x028e_f6a8;
const STOCK_NATIVE_LOAD: [u8; 10] = [0xc5, 0xfa, 0x10, 0x05, 0x28, 0x78, 0x6d, 0x03, 0xeb, 0x08];
const SCALED_LOAD: u32 = 0x028e_f6b2;
const STOCK_SCALED_LOAD: [u8; 8] = [0xc5, 0xfa, 0x10, 0x05, 0xa2, 0xe2, 0x86, 0x03];
/// The scale the scaled branch loads (shared with other code: not written).
const UPSCALER_SCALE: u32 = 0x0615_d95c;

/// Makes the title render through its FidelityFX upscaler path (renderer 7,
/// as Series S does) with the scene at `mode`'s scale of the output, so that
/// DLSS can take its upscale dispatches over (`victory_hle::modules::fidelityfx`).
/// On Series X the stock title uses its own temporal pass instead and never
/// loads its upscaler. The FidelityFX quality mode the title notes is
/// `mode`'s; the temporal scene scale (the title's own pass, and
/// `prepare`'s 1440p patch) is set to the same scale, as the stock Series X
/// image pairs them (2/3 each). Every patched instruction is checked against
/// the stock bytes first; nothing is written if one differs.
///
/// From DexNom's fork (DexNom/VIctory, `apps/victory/src/native_1440p.rs`,
/// `prepare_fsr_4k`, GPL-3.0-or-later), there for a 4K output; kept here
/// with the 1440p one.
pub(super) fn prepare_upscaler(image: &mut PreparedImage, mode: Mode) -> Result<()> {
    ensure!(
        image.original_hash.to_hex().as_str() == RETAIL_BUILD,
        "the upscaler path is only known for the retail build {RETAIL_BUILD}"
    );
    ensure!(*field::<8>(image, RENDERER_SELECTION)? == STOCK_RENDERER_SELECTION, "unexpected renderer selection");
    ensure!(*field::<14>(image, UPSCALER_SIZING)? == STOCK_UPSCALER_SIZING, "unexpected upscaler render size selection");
    ensure!(*field::<10>(image, NATIVE_LOAD)? == STOCK_NATIVE_LOAD, "unexpected upscaler native scale load");
    ensure!(*field::<8>(image, SCALED_LOAD)? == STOCK_SCALED_LOAD, "unexpected upscaler scaled load");
    ensure!(*field::<4>(image, UPSCALER_SCALE)? == (2.0f32 / 3.0).to_le_bytes(), "unexpected upscaler scale");
    let temporal = f32::from_le_bytes(*field::<4>(image, TEMPORAL_SCALE)?);
    ensure!(
        temporal == 2.0 / 3.0 || temporal == 1.0,
        "unexpected temporal scene scale {temporal} (stock 2/3, or 1 with the 1440p output)"
    );
    // Renderer 7 every time it is asked (the console check has run).
    *field::<8>(image, RENDERER_SELECTION)? = [0xb8, 7, 0, 0, 0, 0x90, 0x90, 0x90];
    // `mov eax, mode; mov [r14+0x90], eax; jmp scaled`.
    *field::<14>(image, UPSCALER_SIZING)? = [0xb8, mode.ffx_mode(), 0, 0, 0, 0x41, 0x89, 0x86, 0x90, 0, 0, 0, 0xeb, 0x0a];
    if mode != Mode::Quality {
        // The jump leaves the native branch unreached: its load's operand
        // becomes a literal of ours, which the scaled branch loads.
        let literal = NATIVE_LOAD + 4;
        *field::<4>(image, literal)? = mode.scale().to_le_bytes();
        let displacement = literal as i32 - (SCALED_LOAD as i32 + 8);
        *field::<4>(image, SCALED_LOAD + 4)? = displacement.to_le_bytes();
    }
    *field::<4>(image, TEMPORAL_SCALE)? = mode.scale().to_le_bytes();
    Ok(())
}

/// Forces the Series S title onto renderer 6, its own temporal pass, instead
/// of the renderer 7 FidelityFX/FSR4 path it selects for itself. Only the
/// `cmovne eax, ecx` is replaced with three NOPs: the preceding `mov eax, 6`
/// stays, so the console check can no longer select 7. The temporal scene
/// scale is checked as the stock 2/3. The half-resolution option uses 1/2,
/// as tested on the 4 GB fork (Dathinel/victory-4gb#4).
/// Both sites and the build hash are checked before either write.
pub(super) fn prepare_series_s_temporal(image: &mut PreparedImage, half_resolution: bool) -> Result<(u32, u32)> {
    ensure!(
        image.original_hash.to_hex().as_str() == RETAIL_BUILD,
        "the Series S temporal renderer is only known for the retail build {RETAIL_BUILD}"
    );
    apply_series_s_temporal(image, half_resolution)
}

/// The byte work without the build check, for synthetic-image tests.
fn apply_series_s_temporal(image: &mut PreparedImage, half_resolution: bool) -> Result<(u32, u32)> {
    let selection = *field::<8>(image, RENDERER_SELECTION)?;
    ensure!(
        selection == STOCK_RENDERER_SELECTION,
        "unexpected renderer selection for the Series S temporal path"
    );
    let scale = temporal_scale();
    let found = *field::<4>(image, TEMPORAL_SCALE)?;
    ensure!(
        found == scale,
        "unexpected Series S temporal scene scale {} (stock 2/3)",
        f32::from_le_bytes(found)
    );
    // Both ranges are stock, so neither write can be half-applied.
    *field::<8>(image, RENDERER_SELECTION)? = [0xb8, 6, 0, 0, 0, 0x90, 0x90, 0x90];
    if half_resolution {
        *field::<4>(image, TEMPORAL_SCALE)? = 0.5f32.to_le_bytes();
        Ok((SERIES_S_OUTPUT_WIDTH / 2, SERIES_S_OUTPUT_HEIGHT / 2))
    } else {
        Ok((SERIES_S_RENDER_WIDTH, SERIES_S_RENDER_HEIGHT))
    }
}

fn temporal_scale() -> [u8; 4] {
    (2.0f32 / 3.0).to_le_bytes()
}

fn field<const N: usize>(image: &mut PreparedImage, rva: u32) -> Result<&mut [u8; N]> {
    let offset = image.info.rva_to_file_offset(rva).context("display profile field missing")? as usize;
    image
        .bytes
        .get_mut(offset..offset + N)
        .context("incomplete display profile field")?
        .try_into()
        .context("invalid display profile field length")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the retail executable named by `VICTORY_DISPLAY_PROFILE_TEST_IMAGE`
    /// (not part of the repository): the four fields hold what a 1440p
    /// output needs, for both scene sizes; without it, nothing is checked.
    #[test]
    fn patches_the_retail_image_for_1440p() {
        let Some(path) = std::env::var_os("VICTORY_DISPLAY_PROFILE_TEST_IMAGE") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        for (render_1080p, scene) in [(false, (2560, 1440)), (true, (1920, 1080))] {
            let mut image = victory_loader::prepare(&bytes).unwrap();
            assert_eq!(prepare(&mut image, render_1080p).unwrap(), scene);
            let mode = *field::<16>(&mut image, SDR_MODE).unwrap();
            assert_eq!(mode[..4], WIDTH.to_le_bytes());
            assert_eq!(mode[4..8], HEIGHT.to_le_bytes());
            let scale = f32::from_le_bytes(*field::<4>(&mut image, TEMPORAL_SCALE).unwrap());
            assert_eq!((WIDTH as f32 * scale) as u32, scene.0);
            let load = *field::<8>(&mut image, UI_VIEWPORT_LOAD).unwrap();
            let disp = i32::from_le_bytes(load[4..].try_into().unwrap());
            assert_eq!(UI_VIEWPORT_LOAD.wrapping_add(8).wrapping_add_signed(disp), SDR_MODE);
            // Patched once, the image is no longer the stock one: refused.
            assert!(prepare(&mut image, render_1080p).is_err());
        }
    }

    /// With the retail executable (as above): the upscaler path at each
    /// scale, alone (4K output) and after the 1440p patch; the scaled
    /// branch then loads the mode's scale and the noted mode is its
    /// FidelityFX mode.
    #[test]
    fn patches_the_upscaler_path() {
        let Some(path) = std::env::var_os("VICTORY_DISPLAY_PROFILE_TEST_IMAGE") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        for native in [false, true] {
            for mode in [Mode::Dlaa, Mode::Quality, Mode::Balanced, Mode::Performance, Mode::UltraPerformance] {
                let mut image = victory_loader::prepare(&bytes).unwrap();
                if native {
                    prepare(&mut image, false).unwrap();
                }
                prepare_upscaler(&mut image, mode).unwrap();
                assert_eq!(*field::<8>(&mut image, RENDERER_SELECTION).unwrap(), [0xb8, 7, 0, 0, 0, 0x90, 0x90, 0x90]);
                let sizing = *field::<14>(&mut image, UPSCALER_SIZING).unwrap();
                assert_eq!(sizing[1], mode.ffx_mode());
                assert_eq!(sizing[12..], [0xeb, 0x0a]);
                // The jump lands on the scaled load.
                assert_eq!(UPSCALER_SIZING + 14 + 0x0a, SCALED_LOAD);
                let disp = i32::from_le_bytes(*field::<4>(&mut image, SCALED_LOAD + 4).unwrap());
                let loaded = (SCALED_LOAD + 8).wrapping_add_signed(disp);
                assert_eq!(f32::from_le_bytes(*field::<4>(&mut image, loaded).unwrap()), mode.scale());
                assert_eq!(f32::from_le_bytes(*field::<4>(&mut image, TEMPORAL_SCALE).unwrap()), mode.scale());
                // The shared constant stays as it was.
                assert_eq!(*field::<4>(&mut image, UPSCALER_SCALE).unwrap(), (2.0f32 / 3.0).to_le_bytes());
                // Patched once, refused.
                assert!(prepare_upscaler(&mut image, mode).is_err());
            }
        }
    }

    /// Two small file-backed sections are enough for the field helper: the
    /// renderer site maps to bytes 0..8 and the scale to bytes 8..12.
    fn synthetic(selection: [u8; 8], scale: [u8; 4], hash: blake3::Hash) -> PreparedImage {
        let mut bytes = selection.to_vec();
        bytes.extend_from_slice(&scale);
        let info = victory_pe::ImageInfo {
            machine: 0x8664,
            characteristics: 0,
            timestamp: 0,
            subsystem: 2,
            dll_characteristics: 0,
            image_base: 0x1_4000_0000,
            size_of_image: 0x300_0000,
            entry_rva: 0,
            stack_reserve: 0,
            stack_commit: 0,
            sections: vec![
                victory_pe::SectionInfo {
                    name: "temporal".to_owned(),
                    rva: RENDERER_SELECTION,
                    virtual_size: 8,
                    file_offset: 0,
                    file_size: 8,
                    characteristics: 0,
                },
                victory_pe::SectionInfo {
                    name: "scale".to_owned(),
                    rva: TEMPORAL_SCALE,
                    virtual_size: 4,
                    file_offset: 8,
                    file_size: 4,
                    characteristics: 0,
                },
            ],
            imports: Vec::new(),
            delay_imports: Vec::new(),
            exports: Vec::new(),
            tls: None,
            has_relocations: false,
            has_exception_table: false,
            has_load_config: false,
            codeview: None,
        };
        PreparedImage {
            info,
            bytes,
            original_hash: hash,
        }
    }

    #[test]
    fn patches_the_series_s_temporal_path() {
        let hash = blake3::hash(b"synthetic Series S image");
        let mut image = synthetic(STOCK_RENDERER_SELECTION, temporal_scale(), hash);
        assert_eq!(
            apply_series_s_temporal(&mut image, false).unwrap(),
            (SERIES_S_RENDER_WIDTH, SERIES_S_RENDER_HEIGHT)
        );
        assert_eq!(
            *field::<8>(&mut image, RENDERER_SELECTION).unwrap(),
            [0xb8, 6, 0, 0, 0, 0x90, 0x90, 0x90]
        );
        assert_eq!(*field::<4>(&mut image, TEMPORAL_SCALE).unwrap(), temporal_scale());
        // The patched selector is no longer the stock one.
        let before = image.bytes.clone();
        assert!(apply_series_s_temporal(&mut image, false).is_err());
        assert_eq!(image.bytes, before);
    }

    #[test]
    fn series_s_temporal_rejects_a_wrong_selection_or_scale_without_writing() {
        let hash = blake3::hash(b"synthetic Series S mismatch");
        for (selection, scale) in [
            ([0xb8, 7, 0, 0, 0, 0x90, 0x90, 0x90], temporal_scale()),
            (STOCK_RENDERER_SELECTION, 1.0f32.to_le_bytes()),
        ] {
            let mut image = synthetic(selection, scale, hash);
            let before = image.bytes.clone();
            assert!(apply_series_s_temporal(&mut image, true).is_err());
            assert_eq!(image.bytes, before);
        }
    }

    #[test]
    fn series_s_temporal_rejects_an_unsupported_build_without_writing() {
        let mut image = synthetic(STOCK_RENDERER_SELECTION, temporal_scale(), blake3::hash(b"other build"));
        let before = image.bytes.clone();
        let error = prepare_series_s_temporal(&mut image, true).unwrap_err();
        assert!(error.to_string().contains(RETAIL_BUILD), "unexpected error: {error:#}");
        assert_eq!(image.bytes, before);
    }

    /// With the retail executable (as above): the real sites hold the stock
    /// bytes, the patch takes, and a second attempt is refused.
    #[test]
    fn patches_the_retail_series_s_temporal_path() {
        let Some(path) = std::env::var_os("VICTORY_DISPLAY_PROFILE_TEST_IMAGE") else {
            return;
        };
        let bytes = std::fs::read(path).unwrap();
        let mut image = victory_loader::prepare(&bytes).unwrap();
        assert_eq!(
            prepare_series_s_temporal(&mut image, false).unwrap(),
            (SERIES_S_RENDER_WIDTH, SERIES_S_RENDER_HEIGHT)
        );
        assert_eq!(
            *field::<8>(&mut image, RENDERER_SELECTION).unwrap(),
            [0xb8, 6, 0, 0, 0, 0x90, 0x90, 0x90]
        );
        assert_eq!(*field::<4>(&mut image, TEMPORAL_SCALE).unwrap(), temporal_scale());
        assert!(prepare_series_s_temporal(&mut image, false).is_err());

        let mut image = victory_loader::prepare(&bytes).unwrap();
        assert_eq!(prepare_series_s_temporal(&mut image, true).unwrap(), (960, 540));
        assert_eq!(*field::<4>(&mut image, TEMPORAL_SCALE).unwrap(), 0.5f32.to_le_bytes());
    }

    #[test]
    fn patches_half_resolution_without_changing_the_output() {
        let hash = blake3::hash(b"synthetic Series S image");
        let mut image = synthetic(STOCK_RENDERER_SELECTION, temporal_scale(), hash);
        assert_eq!(apply_series_s_temporal(&mut image, true).unwrap(), (960, 540));
        assert_eq!(*field::<4>(&mut image, TEMPORAL_SCALE).unwrap(), 0.5f32.to_le_bytes());
    }
}
