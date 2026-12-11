//! Panels of text the layer draws over the frame it presents: the settings
//! menu (`larp_hle::settings`) in the middle, the performance panel
//! ([`perf`]) in the top left corner, the pipelines' progress
//! (`crate::pipeline`) in the middle of the top, and LARP Winner's
//! performance dashboard ([`dash`]) in the top right corner, each shown and
//! hidden on its own.
//! Drawn on the host side, at the output size, after the title's frame is
//! copied into the swap chain's buffer.
//!
//! A panel is drawn into pixels on the processor once per change of its
//! content, on either path a picture reaches the swap chain by
//! (`Host::present`, and frame generation's own presents). With none
//! shown, the present reads one flag and nothing else is done; nothing runs
//! on the recording threads.
//!
//! LARP Winner: a panel is see-through unless the menu's "Panel opacity"
//! is solid. Its background lets the frame through by the picked share;
//! what is drawn on it (text, bars, lines) is solid, and the background
//! close around text is made more solid so that text reads over a bright
//! frame. The see-through picture goes into a texture of the panel's own
//! and each present while it shows draws that over the back buffer, blended
//! by its alpha (`crate::planes::record_panel`). A solid panel, and any
//! panel where the host refuses the blend or `LARP_PANEL_BLEND=0`, is as
//! GIMZZY has it: an upload buffer copied into the back buffer
//! (`CopyTextureRegion`).

pub(crate) mod dash;
mod font;
pub mod perf;
mod picture;

/// Release shown by the in-game panels and their dialogs.
pub const RELEASE_VERSION: &str = "V4.5.2";

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The colour of a span of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Heading,
    Text,
    Dim,
    /// A value as it stands.
    Value,
    /// A value fixed elsewhere (by the environment).
    Fixed,
    /// "Takes effect at once".
    Now,
    /// "Takes effect at the next start".
    Later,
    /// A colour of its own (the performance panel's memory pools).
    Rgb([u8; 3]),
}

/// What a row is, which sets its height and its background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Band {
    Plain,
    /// The panel's title row.
    Title,
    /// The row the cursor is on.
    Selected,
    /// A thin row with a line across.
    Rule,
    /// A bar graph across the row, oldest bar first, the newest against
    /// the right margin: each bar's height (255 the row's) and colour.
    /// Its spans are not drawn.
    Bars(Vec<(u8, Tone)>),
    /// A row of two lines' height whose first span is drawn at twice the
    /// size (each of its characters takes two columns); the other spans
    /// stand on its baseline.
    Head,
    /// A thin bar across the row, `thick` pixels high before scaling, a
    /// pixel below the row's top: a dim track, the parts laid on it from
    /// the left (each's length in 65,535ths of the track, and its colour),
    /// and a light mark across the row's height at `mark` (the same
    /// scale). The row is three pixels higher than the bar. Its spans are
    /// not drawn.
    Meter { parts: Vec<(u16, [u8; 3])>, mark: Option<u16>, thick: u8 },
    /// GIMZZY: a row of tab names, a filled pill under the one `width` columns from `column`.
    Tabs { column: u16, width: u16 },
    /// GIMZZY: a title row with a button's pill `width` columns from `column`, filled when `lit`.
    Header { column: u16, width: u16, lit: bool },
}

/// Text at a column of the panel's grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub column: u16,
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub band: Band,
    pub spans: Vec<Span>,
}

/// A panel: rows of spans on a grid `columns` characters wide (what is
/// past the edge is cut).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub columns: u16,
    pub rows: Vec<Row>,
}

/// A place a panel is drawn at, each with a panel of its own: the middle
/// of the output (the menu's, [`show`]), its top left corner
/// ([`show_in_corner`]), the middle of its top ([`show_at_top`]) and its
/// top right corner (LARP Winner's dashboard, [`show_at_right`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Middle = 0,
    Corner = 1,
    Top = 2,
    Right = 3,
}

const PLACES: [Place; 4] = [Place::Middle, Place::Corner, Place::Top, Place::Right];

/// A place's panel: whether it shows, and the panel with its number (one
/// more at each show, over all places).
struct Slot {
    shown: AtomicBool,
    panel: Mutex<Option<(u64, Panel)>>,
}

static SLOTS: [Slot; 4] = [const { Slot { shown: AtomicBool::new(false), panel: Mutex::new(None) } }; 4];
/// Whether any panel shows: the one thing the present reads while none does.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// Held while a place's flag and [`SHOWN`] change together, so that one
/// place hiding does not clear [`SHOWN`] while the other is being shown.
static CHANGING: Mutex<()> = Mutex::new(());
static NUMBER: AtomicU64 = AtomicU64::new(0);

fn put(place: Place, panel: Panel) {
    let slot = &SLOTS[place as usize];
    let number = NUMBER.fetch_add(1, Ordering::Relaxed) + 1;
    *slot.panel.lock().unwrap_or_else(|e| e.into_inner()) = Some((number, panel));
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    slot.shown.store(true, Ordering::Release);
    SHOWN.store(true, Ordering::Release);
}

fn take_away(place: Place) {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    SLOTS[place as usize].shown.store(false, Ordering::Release);
    SHOWN.store(SLOTS.iter().any(|s| s.shown.load(Ordering::Acquire)), Ordering::Release);
}

/// Shows `panel` in the middle from the next present on, in place of the
/// one shown there.
pub fn show(panel: Panel) {
    put(Place::Middle, panel);
}

/// Shows no panel in the middle from the next present on.
pub fn hide() {
    take_away(Place::Middle);
}

/// Shows `panel` in the top left corner from the next present on, in place
/// of the one shown there.
pub(crate) fn show_in_corner(panel: Panel) {
    put(Place::Corner, panel);
}

/// Shows no panel in the corner from the next present on.
pub(crate) fn hide_corner() {
    take_away(Place::Corner);
}

/// Shows `panel` in the middle of the top from the next present on, in
/// place of the one shown there.
pub(crate) fn show_at_top(panel: Panel) {
    put(Place::Top, panel);
}

/// Shows no panel at the top from the next present on.
pub(crate) fn hide_top() {
    take_away(Place::Top);
}

/// LARP Winner: shows `panel` in the top right corner from the next present
/// on, in place of the one shown there.
pub(crate) fn show_at_right(panel: Panel) {
    put(Place::Right, panel);
}

/// Shows no panel in the top right corner from the next present on.
pub(crate) fn hide_right() {
    take_away(Place::Right);
}

/// LARP Winner: the look a corner's panel (left or right) is drawn with in an
/// output `width` x `height`: the corner's at `scale`, or at the next
/// eighth below it at which the panel fits with `inset` pixels (before
/// scaling) around it, down to a half; none if it does not fit at a half.
/// The dashboard is tall: at a small output or a large text scale it is
/// drawn smaller rather than not at all.
fn right_look(panel: &Panel, scale: f32, inset: u32, width: u32, height: u32) -> Option<Look> {
    const LEAST: f32 = 0.5;
    let mut scale = scale.max(LEAST);
    loop {
        let look = Look::corner(scale);
        let (w, h) = size(panel, &look);
        if look.px(w + 2 * inset) <= width && look.px(h + 2 * inset) <= height {
            return Some(look);
        }
        if scale <= LEAST {
            return None;
        }
        scale = (scale - 0.125).max(LEAST);
    }
}

/// Whether a panel is to be drawn.
pub(crate) fn shown() -> bool {
    SHOWN.load(Ordering::Acquire)
}

/// A cell of the grid before scaling: the smoothed glyph (10 x 18) and a
/// pixel of space on either side and below it.
const CELL_W: u32 = 12;
const GLYPH_H: u32 = 18;
/// Rows' heights before scaling, and the panel's margin.
const ROW_H: u32 = 26;
const TITLE_H: u32 = 46;
const TABS_H: u32 = 38;
const RULE_H: u32 = 12;
const MARGIN: u32 = 20;

/// How a panel is drawn: the scale of its pixels, and its spacing before
/// scaling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// Pixels of the picture for one before scaling; need not be whole.
    scale: f32,
    /// Around the rows, and between the panel's sides and its text.
    margin: u32,
    /// A plain row's height.
    row: u32,
    /// A line around the panel.
    border: bool,
}

impl Look {
    /// The settings menu's, at a whole scale.
    fn menu(scale: u32) -> Look {
        Look { scale: scale as f32, margin: MARGIN, row: ROW_H, border: true }
    }

    /// The corner panel's: closer set, with no line around it.
    fn corner(scale: f32) -> Look {
        Look { scale, margin: 12, row: 22, border: false }
    }

    /// A length before scaling, in the picture's pixels.
    fn px(&self, v: u32) -> u32 {
        (v as f32 * self.scale).round() as u32
    }
}

/// The picked background and colour, as indices into [`BACKGROUNDS`] and
/// [`ACCENTS`]; the menu, the compiling panel and F9 are all painted with them.
/// (LARP Winner: on a see-through panel the corners are round as well, and a
/// corner's panel has a faint line around it: [`RADIUS`], [`HAIRLINE`].)
static THEME: [std::sync::atomic::AtomicUsize; 3] = [const { std::sync::atomic::AtomicUsize::new(0) }; 3];

/// LARP Winner: how solid a panel's background is, of 255, by the picked
/// opacity (the third look): 70 % unless another is picked, then solid,
/// 85 %, 55 %, 40 % and 25 %.
const OPACITY: [u8; 6] = [178, 255, 217, 140, 102, 64];
/// LARP Winner: how solid the background right at a glyph is made, of 255,
/// where the picked opacity is less: text keeps a darker edge to read by.
const EDGE: u8 = 236;
/// LARP Winner: a see-through panel's corners' radius before scaling, and
/// how much lighter than its background the faint line around a panel that
/// has no other is.
const RADIUS: u32 = 10;
const HAIRLINE: u8 = 56;

/// LARP Winner: how solid panels' backgrounds are now, of 255 (255: solid,
/// nothing blended). `LARP_PANEL_BLEND=0` keeps them solid whatever is
/// picked.
fn opacity() -> u8 {
    static BLEND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*BLEND.get_or_init(|| std::env::var("LARP_PANEL_BLEND").map_or(true, |v| v.trim() != "0")) {
        return 255;
    }
    OPACITY[picked(2).min(OPACITY.len() - 1)]
}

/// A colour weighted by an alpha of 255, with the alpha: a see-through
/// picture's texel.
fn weigh(colour: [u8; 3], alpha: u8) -> [u8; 4] {
    let of = |c: u8| ((u16::from(c) * u16::from(alpha) + 127) / 255) as u8;
    [of(colour[0]), of(colour[1]), of(colour[2]), alpha]
}

/// dark, black, navy, purple, green, red, gray.
const BACKGROUNDS: [[u8; 3]; 7] =
    [[15, 16, 21], [0, 0, 0], [10, 18, 40], [24, 12, 36], [10, 26, 18], [34, 10, 14], [36, 38, 42]];
/// LARP Winner: ice (its own, the one unless another is picked), then
/// GIMZZY's: blue, cyan, green, red, orange, purple, white, and magenta
/// (GIMZZY's own first colour, kept as a choice).
const ACCENTS: [[u8; 3]; 9] = [
    [64, 196, 255], [40, 120, 240], [0, 180, 200], [40, 180, 90],
    [220, 50, 50], [240, 130, 20], [150, 80, 230], [190, 195, 205],
    [224, 22, 128],
];

/// The background choice that is the user's own picture.
const PICTURE: usize = BACKGROUNDS.len();
/// That picture, while it is the choice; read again each time it is chosen.
static IMAGE: Mutex<Option<picture::Image>> = Mutex::new(None);

/// Sets the background (`which` 0), the colour (1) or the opacity (2, an
/// index into [`OPACITY`]) of every panel.
/// Choosing the picture in the menu opens a window to browse for it.
pub fn set_theme(which: usize, index: usize) {
    let Some(slot) = THEME.get(which) else { return };
    if slot.swap(index, Ordering::Relaxed) == index || which != 0 {
        return;
    }
    let image = if index == PICTURE { picture::load() } else { None };
    *IMAGE.lock().unwrap_or_else(|e| e.into_inner()) = image;
    // Not at the start, where no menu shows.
    if index == PICTURE && SLOTS[Place::Middle as usize].shown.load(Ordering::Acquire) {
        browse();
    }
}

/// The browse window on a thread of its own: the game goes on meanwhile.
fn browse() {
    static OPEN: AtomicBool = AtomicBool::new(false);
    if OPEN.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        if picture::browse().is_some() && picked(0) == PICTURE {
            let image = picture::load();
            *IMAGE.lock().unwrap_or_else(|e| e.into_inner()) = image;
            // The menu drawn again, now with the picture.
            let panel = SLOTS[Place::Middle as usize].panel.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some((_, panel)) = panel.filter(|_| SLOTS[Place::Middle as usize].shown.load(Ordering::Acquire)) {
                show(panel);
            }
        }
        OPEN.store(false, Ordering::Release);
    });
}

fn picked(which: usize) -> usize {
    THEME[which].load(std::sync::atomic::Ordering::Relaxed)
}

/// The background, `by` steps lighter.
fn shade(by: u8) -> [u8; 3] {
    BACKGROUNDS.get(picked(0)).unwrap_or(&BACKGROUNDS[0]).map(|c| c.saturating_add(by))
}

fn accent() -> [u8; 3] {
    ACCENTS[picked(1).min(ACCENTS.len() - 1)]
}

const MARK: [u8; 3] = [238, 241, 246];

fn tone(tone: Tone) -> [u8; 3] {
    match tone {
        Tone::Heading => [238, 241, 246],
        Tone::Text => [214, 220, 230],
        Tone::Dim => [128, 138, 152],
        // The picked colour, half way to white, so it reads on the background.
        Tone::Value => accent().map(|c| c / 2 + 127),
        Tone::Fixed => [228, 182, 100],
        Tone::Now => [132, 204, 148],
        Tone::Later => [212, 170, 112],
        Tone::Rgb(colour) => colour,
    }
}

/// LARP Winner: a span's colour on a background `solid` of 255: [`tone`],
/// but dim text is lighter the more the background lets through (towards
/// plain text's colour, nine tenths of the way from 40 % down): over a
/// bright frame the dim grey would not read.
fn ink(of: Tone, solid: u8) -> [u8; 3] {
    if of != Tone::Dim || solid == 255 {
        return tone(of);
    }
    let (dim, text) = (tone(Tone::Dim), tone(Tone::Text));
    let by = (u16::from(255 - solid) * 3 / 2).min(230);
    std::array::from_fn(|n| (u16::from(dim[n]) + (u16::from(text[n]) - u16::from(dim[n])) * by / 255) as u8)
}

fn row_height(band: &Band, look: &Look) -> u32 {
    match band {
        Band::Title | Band::Header { .. } => TITLE_H,
        Band::Rule => RULE_H,
        Band::Tabs { .. } => TABS_H,
        Band::Bars(_) | Band::Head => 2 * look.row,
        Band::Meter { thick, .. } => u32::from(*thick) + 3,
        Band::Plain | Band::Selected => look.row,
    }
}

/// Where the first row starts before scaling: a title row against the
/// border, any other a margin below it.
fn top(panel: &Panel, look: &Look) -> u32 {
    if panel.rows.first().is_some_and(|r| matches!(r.band, Band::Title | Band::Header { .. })) { 1 } else { look.margin }
}

/// The panel's size in pixels before scaling.
fn size(panel: &Panel, look: &Look) -> (u32, u32) {
    let width = 2 * look.margin + u32::from(panel.columns) * CELL_W;
    let height = top(panel, look) + look.margin + panel.rows.iter().map(|r| row_height(&r.band, look)).sum::<u32>();
    (width, height)
}

/// The largest whole scale at which the menu's panel fits the output, from
/// one for each 1080 rows of it; 0 if it does not fit at 1.
fn scale(panel: &Panel, width: u32, height: u32) -> u32 {
    let (w, h) = size(panel, &Look::menu(1));
    let mut s = (height / 1080).max(1);
    while s > 0 && (w * s > width || h * s > height) {
        s -= 1;
    }
    s
}

/// A panel drawn: `width` x `height` pixels, RGB, rows top to bottom.
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<[u8; 3]>,
    /// LARP Winner: the same panel see-through, where it was asked for:
    /// for each pixel its display colour weighted by its alpha, and the
    /// alpha (R, G, B, A). `pixels` is this laid over nothing but its own
    /// background made solid.
    pub(crate) glass: Option<Vec<[u8; 4]>>,
}

/// LARP Winner: what a glyph covers of the picture's pixels at one size:
/// for each pixel of its cell, rows top to bottom, the share of the pixel
/// that set pixels of the smoothed glyph ([`font::glyph`]) cover, 0 to 1,
/// when one pixel of the glyph is `k` of the picture's. It does not depend
/// on where the glyph stands, so it is kept by character and size
/// ([`MASKS`]). Past its `width` or `height` the cover is 0.
struct Mask {
    width: u32,
    height: u32,
    cover: Vec<f32>,
    /// LARP Winner: `cover` in 255ths, for the see-through picture.
    cover8: Vec<u8>,
    /// LARP Winner: how far [`Mask::edge`] reaches past the cell on each
    /// side, in the picture's pixels.
    pad: u32,
    /// LARP Winner: for each pixel of the cell and `pad` around it (rows of
    /// `width + 2 * pad`), how close it is to the glyph, 0 to 255: the
    /// cover of the pixels within `pad` of it, each less by its distance. A
    /// see-through panel's background is made more solid by it.
    edge: Vec<u8>,
}

impl Mask {
    fn of(c: char, k: f32) -> Mask {
        let glyph = font::glyph(c);
        // A pixel that begins at or past the glyph's far edge covers none.
        let past = |pixels: usize| (pixels as f32 * k).ceil().max(0.0) as u32 + 1;
        let (width, height) = (past(glyph[0].len()), past(glyph.len()));
        let mut cover = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            let (v0, v1) = (y as f32 / k, (y + 1) as f32 / k);
            for x in 0..width {
                let (u0, u1) = (x as f32 / k, (x + 1) as f32 / k);
                cover.push(Mask::cover_at(&glyph, u0, u1, v0, v1));
            }
        }
        // Two of the glyph's pixels around it, in the picture's.
        let pad = (2.0 * k).ceil().clamp(1.0, 8.0) as u32;
        let (wide, tall) = (width + 2 * pad, height + 2 * pad);
        let reach = pad as i32;
        let mut edge = vec![0u8; (wide * tall) as usize];
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                let c = cover[(y * width as i32 + x) as usize];
                if c <= 0.0 {
                    continue;
                }
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let near = c * (1.0 - ((dx * dx + dy * dy) as f32).sqrt() / (pad + 2) as f32).max(0.0);
                        let at = ((y + dy + reach) * wide as i32 + x + dx + reach) as usize;
                        edge[at] = edge[at].max((near * 255.0).round() as u8);
                    }
                }
            }
        }
        let cover8 = cover.iter().map(|&c| (c * 255.0).round() as u8).collect();
        Mask { width, height, cover, cover8, pad, edge }
    }

    /// The share of the picture's pixel that spans `u0..u1` by `v0..v1`
    /// of the glyph's pixels which its set pixels cover.
    fn cover_at(glyph: &[[bool; 2 * font::WIDTH]; 2 * font::HEIGHT], u0: f32, u1: f32, v0: f32, v1: f32) -> f32 {
        let mut cover = 0.0f32;
        for gy in (v0 as usize)..glyph.len().min(v1.ceil() as usize) {
            let tall = v1.min(gy as f32 + 1.0) - v0.max(gy as f32);
            for gx in (u0 as usize)..glyph[gy].len().min(u1.ceil() as usize) {
                if glyph[gy][gx] {
                    cover += tall * (u1.min(gx as f32 + 1.0) - u0.max(gx as f32));
                }
            }
        }
        (cover / ((u1 - u0) * (v1 - v0))).clamp(0.0, 1.0)
    }
}

/// The masks made so far, by character and the bits of the size. A run
/// draws at a few sizes (the output's, the monitor's text scale); past
/// [`MASKS_MOST`] they are let go and made again as asked for.
static MASKS: Mutex<std::collections::BTreeMap<(char, u32), Mask>> = Mutex::new(std::collections::BTreeMap::new());
const MASKS_MOST: usize = 2048;

#[cfg(test)]
mod mask_tests {
    use super::*;

    thread_local! {
        /// Set, [`raster`] works out each pixel's cover where it stands.
        pub(super) static EACH_PIXEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    #[test]
    fn at_its_own_size_a_mask_is_the_glyph() {
        for c in ['A', 'g', '%', '0', '|', '~'] {
            let (glyph, mask) = (font::glyph(c), Mask::of(c, 1.0));
            assert_eq!((mask.width, mask.height), (11, 19));
            for y in 0..mask.height as usize {
                for x in 0..mask.width as usize {
                    let set = glyph.get(y).and_then(|row| row.get(x)).copied().unwrap_or(false);
                    assert_eq!(mask.cover[y * mask.width as usize + x], if set { 1.0 } else { 0.0 }, "{c} at {x},{y}");
                }
            }
            // At twice the size each of the glyph's pixels is four.
            let twice = Mask::of(c, 2.0);
            for y in 0..36usize {
                for x in 0..20usize {
                    let set = glyph[y / 2][x / 2];
                    assert_eq!(twice.cover[y * twice.width as usize + x], if set { 1.0 } else { 0.0 }, "{c} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn kept_masks_draw_the_same_pixels_as_working_each_out() {
        // Every character the font has, small and as a head's large first
        // span, in a panel with each kind of row; at every scale a panel
        // is drawn at, with and without the menu's spacing.
        let all: String = (0x20u8..0x7F).map(char::from).collect();
        let (first, second) = all.split_at(46);
        let text = |text: &str, tone: Tone| Span { column: 0, text: text.to_string(), tone };
        let panel = Panel {
            columns: 50,
            rows: vec![
                Row { band: Band::Title, spans: vec![text("Title", Tone::Heading)] },
                Row { band: Band::Plain, spans: vec![text(first, Tone::Text)] },
                Row { band: Band::Selected, spans: vec![text(second, Tone::Value)] },
                Row { band: Band::Rule, spans: Vec::new() },
                Row { band: Band::Head, spans: vec![text("0123456789", Tone::Heading), text("          Wg%@#", Tone::Dim)] },
                Row { band: Band::Head, spans: vec![text("AaBbGgQqYy{}[]|", Tone::Rgb([40, 200, 90])), Span { column: 47, text: "edge".to_string(), tone: Tone::Fixed }] },
                Row { band: Band::Bars(vec![(255, Tone::Value), (40, Tone::Fixed)]), spans: Vec::new() },
                Row { band: Band::Meter { parts: vec![(30_000, [1, 2, 3])], mark: Some(9), thick: 4 }, spans: Vec::new() },
                Row { band: Band::Plain, spans: vec![Span { column: 44, text: "past the edge".to_string(), tone: Tone::Now }] },
            ],
        };
        let mut looks: Vec<Look> = (4..=32).map(|eighths| Look::corner(eighths as f32 / 8.0)).collect();
        looks.extend([Look::menu(1), Look::menu(2), Look::menu(3), Look::corner(0.9), Look::corner(1.3333)]);
        for look in looks {
            let kept = raster(&panel, look);
            EACH_PIXEL.with(|each| each.set(true));
            let each = raster(&panel, look);
            EACH_PIXEL.with(|each| each.set(false));
            assert_eq!((kept.width, kept.height), (each.width, each.height));
            let differ = kept.pixels.iter().zip(&each.pixels).filter(|(a, b)| a != b).count();
            assert_eq!(differ, 0, "{differ} pixels differ at {look:?}");
            // And there is text in it: the test compares something.
            assert!(kept.pixels.iter().any(|&p| p == tone(Tone::Text)), "no text drawn at {look:?}");
        }
    }
}

/// A rectangle with corners of radius `r`, filled a row at a time.
fn rounded(fill: &mut impl FnMut(u32, u32, u32, u32, [u8; 3]), x0: u32, y0: u32, x1: u32, y1: u32, r: u32, colour: [u8; 3]) {
    let r = r.min(y1.saturating_sub(y0) / 2).min(x1.saturating_sub(x0) / 2);
    for y in y0..y1 {
        let from_edge = (y - y0).min(y1 - 1 - y);
        let inset = if from_edge < r {
            let d = (r - from_edge) as f32 - 0.5;
            (r as f32 - (r as f32 * r as f32 - d * d).max(0.0).sqrt()).round() as u32
        } else {
            0
        };
        fill(x0 + inset, y, x1 - inset, y + 1, colour);
    }
}

/// Draws `panel` as `look` has it. An edge is its place before scaling
/// times the look's scale, rounded to a pixel. A glyph's pixels are laid
/// over the picture by how much of each of the picture's they cover, so
/// text keeps its shape at a scale that is not whole; at a whole scale
/// every pixel is covered wholly or not at all.
fn raster(panel: &Panel, look: Look) -> Picture {
    raster_at(panel, look, opacity())
}

/// [`raster`] with the background `solid` of 255: under 255 the picture has
/// its see-through form too ([`Picture::glass`]), and dim text is lighter
/// ([`ink`]); `pixels` is then that picture over its own background made
/// solid. At 255 it is the panel as GIMZZY draws it.
fn raster_at(panel: &Panel, look: Look, solid: u8) -> Picture {
    let (w, h) = size(panel, &look);
    let px = |v: u32| look.px(v);
    let (width, height) = (px(w).max(1), px(h).max(1));
    let one = px(1).max(1);
    let mut pixels = vec![shade(0); (width * height) as usize];
    let mut pictured = false;
    if let Some(image) = IMAGE.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
    {
        pictured = true;
        for (at, pixel) in pixels.iter_mut().enumerate() {
            let under = image.fit(at as u32 % width, at as u32 / width, width, height);
            // Low bits dropped: fewer colours for the HDR encoder to work out.
            *pixel = std::array::from_fn(|n| ((u16::from(under[n]) * 45 + u16::from(pixel[n]) * 55) / 100) as u8 & 0xFC);
        }
    }
    // LARP Winner: the see-through picture, made beside the solid one: the
    // background by the picked share, what is drawn on it solid.
    let mut glass: Option<Vec<[u8; 4]>> = (solid < 255).then(|| {
        if pictured { pixels.iter().map(|&c| weigh(c, solid)).collect() } else { vec![weigh(shade(0), solid); pixels.len()] }
    });
    // Set while what is filled is background of another shade (a title's
    // band, the selected row): as see-through as the background is.
    let surface = std::cell::Cell::new(false);
    let mut fill = |x0: u32, y0: u32, x1: u32, y1: u32, colour: [u8; 3]| {
        let (x0, x1) = (x0.min(width), x1.min(width));
        for y in y0..y1.min(height) {
            let row = (y * width) as usize;
            if x0 < x1 {
                pixels[row + x0 as usize..row + x1 as usize].fill(colour);
                if let Some(glass) = glass.as_mut() {
                    let texel = if surface.get() { weigh(colour, solid) } else { weigh(colour, 255) };
                    glass[row + x0 as usize..row + x1 as usize].fill(texel);
                }
            }
        }
    };
    if look.border {
        fill(0, 0, width, one, shade(30));
        fill(0, height - one, width, height, shade(30));
        fill(0, 0, one, height, shade(30));
        fill(width - one, 0, width, height, shade(30));
    }
    let mut y = top(panel, &look);
    // Text, drawn once the bands are down: column, top before scaling, the
    // glyphs' size (1, or 2 for a head row's first span), text, colour.
    let mut texts: Vec<(u32, u32, u32, &str, [u8; 3])> = Vec::new();
    for row in &panel.rows {
        let rh = row_height(&row.band, &look);
        let (y0, y1) = (px(y), px(y + rh));
        match &row.band {
            Band::Title => {
                surface.set(true);
                fill(one, y0, width - one, y1, shade(9));
                surface.set(false);
                fill(one, y0, width - one, y0 + px(3), accent());
            }
            Band::Header { column, width: columns, lit } => {
                surface.set(true);
                fill(one, y0, width - one, y1, shade(9));
                surface.set(false);
                fill(one, y0, width - one, y0 + px(3), accent());
                let left = px(look.margin + u32::from(*column) * CELL_W);
                let right = px(look.margin + u32::from(*column + *columns) * CELL_W);
                rounded(&mut fill, left, px(y + 10), right, px(y + rh - 7), px(9), if *lit { accent() } else { shade(30) });
            }
            Band::Tabs { column, width: columns } => {
                let left = px(look.margin + u32::from(*column) * CELL_W);
                let right = px(look.margin + u32::from(*column + *columns) * CELL_W);
                rounded(&mut fill, left, px(y + 5), right, px(y + rh - 5), px(9), accent());
            }
            Band::Selected => {
                let (left, right) = (px(look.margin / 2), width - px(look.margin / 2));
                surface.set(true);
                rounded(&mut fill, left, y0, right, y1, px(7), shade(22));
                surface.set(false);
                fill(left, y0 + px(5), left + px(4), y1 - px(5), accent());
            }
            Band::Rule => {
                let line = px(y + rh / 2);
                fill(px(look.margin), line, width - px(look.margin), line + one, shade(21));
            }
            Band::Bars(bars) => {
                // A baseline, and the bars standing on it in slots of three
                // (two of bar, one of gap) before scaling.
                let (left, right) = (look.margin, w - look.margin);
                let base = y + rh - 1;
                fill(px(left), px(base), px(right), y1, shade(21));
                let shown = bars.len().min(((right - left) / 3) as usize);
                let mut x = right - shown as u32 * 3;
                for &(tall, tone_of) in &bars[bars.len() - shown..] {
                    let bar = (u32::from(tall) * (rh - 2) / 255).max(u32::from(tall > 0));
                    fill(px(x), px(base - bar), px(x + 2), px(base), tone(tone_of));
                    x += 3;
                }
                y += rh;
                continue;
            }
            Band::Meter { parts, mark, thick } => {
                let (left, right) = (px(look.margin), px(w - look.margin));
                let (top, bottom) = (px(y + 1), px(y + 1 + u32::from(*thick)));
                let bottom = bottom.max(top + 1);
                fill(left, top, right, bottom, shade(21));
                let along = |at: u64| left + (at * u64::from(right - left) / u64::from(u16::MAX)) as u32;
                let mut at = 0u64;
                for &(len, colour) in parts {
                    let next = (at + u64::from(len)).min(u64::from(u16::MAX));
                    fill(along(at), top, along(next), bottom, colour);
                    at = next;
                }
                if let Some(mark) = mark {
                    let x = along(u64::from(*mark)).min(right - one);
                    fill(x, y0, x + one, y1, MARK);
                }
                y += rh;
                continue;
            }
            Band::Plain | Band::Head => {}
        }
        // Glyphs sit in the middle of their row. In a head row the first
        // span's are twice the size and the others stand on its baseline (a
        // glyph's is 14 of its 18 rows down).
        let head = row.band == Band::Head;
        let first = y + rh.saturating_sub(GLYPH_H * if head { 2 } else { 1 }) / 2;
        for (n, span) in row.spans.iter().enumerate() {
            let (big, at) = match (head, n) {
                (true, 0) => (2, first),
                (true, _) => (1, first + 14),
                (false, _) => (1, first),
            };
            texts.push((u32::from(span.column), at, big, span.text.as_str(), ink(span.tone, solid)));
        }
        y += rh;
    }
    let mut masks = MASKS.lock().unwrap_or_else(|e| e.into_inner());
    if masks.len() > MASKS_MOST {
        masks.clear();
    }
    // Each glyph's place: its left and top before scaling, its size, the
    // character and its colour.
    let mut glyphs: Vec<(u32, u32, u32, char, [u8; 3])> = Vec::new();
    for (column, top, big, text, colour) in texts {
        for (i, c) in text.chars().enumerate() {
            let column = column + i as u32 * big;
            if column + big > u32::from(panel.columns) {
                break;
            }
            if c == ' ' {
                continue;
            }
            // LARP Winner: the glyph's cover of the picture's pixels at this
            // size, worked out once and kept ([`Mask`]): a panel has over a
            // thousand glyphs and is drawn anew several times a second.
            let k = look.scale * big as f32;
            masks.entry((c, k.to_bits())).or_insert_with(|| Mask::of(c, k));
            glyphs.push((look.margin + column * CELL_W + big, top, big, c, colour));
        }
    }
    // LARP Winner: a see-through background is made more solid close around
    // each glyph, before the glyphs are laid down (`pixels` still holds the
    // background's own colour there; what is solid already stays).
    if let Some(glass) = glass.as_mut().filter(|_| solid < EDGE) {
        // The plain background at each alpha, worked out once: most of what
        // is made more solid is that.
        let plain = shade(0);
        let plains: [[u8; 4]; 256] = std::array::from_fn(|alpha| weigh(plain, alpha as u8));
        for &(left, top, big, c, _) in &glyphs {
            let Some(mask) = masks.get(&(c, (look.scale * big as f32).to_bits())) else { continue };
            let wide = (mask.width + 2 * mask.pad) as usize;
            let tall = mask.edge.len() / wide;
            // The edge's left and top in the picture, which they may be before.
            let (x0, y0) = (i64::from(px(left)) - i64::from(mask.pad), i64::from(px(top)) - i64::from(mask.pad));
            let (first, past) = ((-x0).max(0) as usize, (i64::from(width) - x0).clamp(0, wide as i64) as usize);
            if first >= past {
                continue;
            }
            for ey in (-y0).max(0) as usize..(i64::from(height) - y0).clamp(0, tall as i64) as usize {
                let edges = &mask.edge[ey * wide + first..ey * wide + past];
                let at = (y0 + ey as i64) as usize * width as usize + (x0 + first as i64) as usize;
                let (texels, unders) = (&mut glass[at..at + edges.len()], &pixels[at..at + edges.len()]);
                for ((texel, &near), &under) in texels.iter_mut().zip(edges).zip(unders) {
                    // (Where two glyphs' edges meet, the second starts from what the first left.)
                    if near != 0 && texel[3] < EDGE {
                        let to = texel[3] + ((u16::from(EDGE - texel[3]) * u16::from(near) + 127) / 255) as u8;
                        *texel = if under == plain { plains[usize::from(to)] } else { weigh(under, to) };
                    }
                }
            }
        }
    }
    {
        for (left, top, big, c, colour) in glyphs {
            // The picture's pixels for one of the glyph's.
            let k = look.scale * big as f32;
            let Some(mask) = masks.get(&(c, k.to_bits())) else { continue };
            let (x0, y0) = (px(left), px(top));
            // The tests' other way to the same pixels: each pixel's cover
            // worked out where it stands, as before the masks were kept.
            #[cfg(test)]
            if mask_tests::EACH_PIXEL.with(|each| each.get()) {
                let glyph = font::glyph(c);
                let x1 = px(left + glyph[0].len() as u32 * big).min(width);
                let y1 = px(top + GLYPH_H * big).min(height);
                for y in y0..y1 {
                    let (v0, v1) = ((y - y0) as f32 / k, (y + 1 - y0) as f32 / k);
                    for x in x0..x1 {
                        let (u0, u1) = ((x - x0) as f32 / k, (x + 1 - x0) as f32 / k);
                        let cover = Mask::cover_at(&glyph, u0, u1, v0, v1);
                        if cover > 0.0 {
                            let at = (y * width + x) as usize;
                            let under = pixels[at];
                            pixels[at] = std::array::from_fn(|n| {
                                (f32::from(under[n]) + (f32::from(colour[n]) - f32::from(under[n])) * cover).round() as u8
                            });
                        }
                    }
                }
                continue;
            }
            let x1 = px(left + (2 * font::WIDTH) as u32 * big).min(width).min(x0 + mask.width);
            let y1 = px(top + GLYPH_H * big).min(height).min(y0 + mask.height);
            for y in y0..y1 {
                let covers = &mask.cover[((y - y0) * mask.width) as usize..][..mask.width as usize];
                for x in x0..x1 {
                    let cover = covers[(x - x0) as usize];
                    if cover > 0.0 {
                        let at = (y * width + x) as usize;
                        let under = pixels[at];
                        pixels[at] = std::array::from_fn(|n| {
                            (f32::from(under[n]) + (f32::from(colour[n]) - f32::from(under[n])) * cover).round() as u8
                        });
                        if let Some(glass) = glass.as_mut() {
                            // The glyph, solid, over what is there by its cover, in 255ths.
                            let by = i32::from(mask.cover8[((y - y0) * mask.width + x - x0) as usize]);
                            let (under, over) = (glass[at], [colour[0], colour[1], colour[2], 255]);
                            glass[at] = std::array::from_fn(|n| {
                                (i32::from(under[n]) + ((i32::from(over[n]) - i32::from(under[n])) * by + 127).div_euclid(255)) as u8
                            });
                        }
                    }
                }
            }
        }
    }
    // LARP Winner: a see-through panel's corners are round, and one with no
    // line around it has a faint one, as see-through as its background:
    // against a dark frame its edge would not show. (The solid picture is
    // left as it is: a panel copied onto the frame is GIMZZY's rectangle.)
    if let Some(glass) = glass.as_mut() {
        let mix = |a: [u8; 4], b: [u8; 4], by: f32| -> [u8; 4] {
            std::array::from_fn(|n| (f32::from(a[n]) + (f32::from(b[n]) - f32::from(a[n])) * by + 0.5) as u8)
        };
        let line = if look.border { weigh(shade(30), 255) } else { weigh(shade(HAIRLINE), solid) };
        if !look.border {
            let (across, down) = (one.min(width), one.min(height));
            for (x0, y0, x1, y1) in [(0, 0, width, down), (0, height - down, width, height), (0, 0, across, height), (width - across, 0, width, height)] {
                for y in y0..y1 {
                    glass[(y * width + x0) as usize..(y * width + x1) as usize].fill(line);
                }
            }
        }
        let r = px(RADIUS).min(width / 2).min(height / 2);
        let (radius, thick) = (r as f32, one as f32);
        for cy in 0..r {
            for cx in 0..r {
                // How far this pixel's middle is from the corner's arc's.
                let (dx, dy) = (radius - cx as f32 - 0.5, radius - cy as f32 - 0.5);
                let d = (dx * dx + dy * dy).sqrt();
                // On the line that follows the arc, and past the arc.
                let on = (d - (radius - thick) + 0.5).clamp(0.0, 1.0);
                if on <= 0.0 {
                    continue;
                }
                let out = (d - radius + 0.5).clamp(0.0, 1.0);
                for (x, y) in [(cx, cy), (width - 1 - cx, cy), (cx, height - 1 - cy), (width - 1 - cx, height - 1 - cy)] {
                    let at = (y * width + x) as usize;
                    glass[at] = mix(mix(glass[at], line, on), [0; 4], out);
                }
            }
        }
    }
    Picture {
        width,
        height,
        pixels,
        glass,
    }
}

/// How a back buffer's texel is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Texel {
    Rgba8,
    Bgra8,
    Rgb10a2,
    /// Four half floats; the colours are made linear.
    Rgba16f,
}

impl Texel {
    pub(crate) fn bytes(self) -> usize {
        if self == Texel::Rgba16f { 8 } else { 4 }
    }
}

/// An f32 in [0, 1] as an IEEE half (normal values and zero only).
fn half(v: f32) -> u16 {
    if v <= 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    ((exp as u16) << 10) | ((bits >> 13) & 0x3FF) as u16
}

/// Writes `picture` into `to`, rows `pitch` bytes apart, as `texel`s.
/// The colours are display values: stored as they are in the eight- and
/// ten-bit formats (which the title's frame fills with display values),
/// made linear for the float one, and PQ at paper white in ten bits on an
/// HDR10 output.
///
/// # Safety
/// `to` must be writable for `pitch * picture.height` bytes, and `pitch`
/// at least `picture.width * texel.bytes()`.
pub(crate) unsafe fn encode(picture: &Picture, texel: Texel, to: *mut u8, pitch: usize) {
    // A ten-bit back buffer in HDR10 holds PQ: the panel at paper white, not at 10,000 nits.
    let pq = (texel == Texel::Rgb10a2 && crate::hdr::hdr_active()).then(crate::hdr::paper_white);
    // SAFETY: caller upholds `to` and `pitch` bounds.
    unsafe { encode_with_pq(picture, texel, pq, to, pitch) };
}

/// [`encode`] with explicit HDR10 PQ paper white (`Some(nits)` for `Rgb10a2` on HDR10).
///
/// # Safety
/// Same as [`encode`].
unsafe fn encode_with_pq(picture: &Picture, texel: Texel, pq: Option<f32>, to: *mut u8, pitch: usize) {
    // Cache [r, g, b] -> PQ word so panel redraws (a few dozen unique colours across
    // hundreds of thousands of pixels at 4K) avoid millions of `f64::powf` calls on the
    // present thread while holding `dlssfg::PRESENTING`.
    let mut pq_cache = if pq.is_some() {
        std::collections::HashMap::with_capacity(256)
    } else {
        std::collections::HashMap::new()
    };
    let mut last_rgb = [0u8; 3];
    let mut last_pq = pq.map_or(0, |white| crate::hdr::pq_word(last_rgb, white));
    if pq.is_some() {
        pq_cache.insert(last_rgb, last_pq);
    }
    let linear = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let linear_half = (texel == Texel::Rgba16f)
        .then(|| std::array::from_fn::<u16, 256, _>(|v| half(linear(v as u8))));
    let half_one = half(1.0);
    for y in 0..picture.height as usize {
        let row = &picture.pixels[y * picture.width as usize..(y + 1) * picture.width as usize];
        // SAFETY: inside the caller's rows.
        let out = unsafe { to.add(y * pitch) };
        for (x, &[r, g, b]) in row.iter().enumerate() {
            // SAFETY: as above; `x` is below the width.
            unsafe {
                match texel {
                    Texel::Rgba8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([r, g, b, 255]),
                    Texel::Bgra8 => out
                        .add(4 * x)
                        .cast::<[u8; 4]>()
                        .write_unaligned([b, g, r, 255]),
                    Texel::Rgb10a2 => {
                        let ten = |v: u8| u32::from(v) * 1023 / 255;
                        let v = match pq {
                            Some(white) => {
                                let rgb = [r, g, b];
                                if rgb == last_rgb {
                                    last_pq
                                } else {
                                    let w = *pq_cache
                                        .entry(rgb)
                                        .or_insert_with(|| crate::hdr::pq_word(rgb, white));
                                    last_rgb = rgb;
                                    last_pq = w;
                                    w
                                }
                            }
                            None => ten(r) | ten(g) << 10 | ten(b) << 20 | 3 << 30,
                        };
                        out.add(4 * x).cast::<u32>().write_unaligned(v);
                    }
                    Texel::Rgba16f => {
                        let lut = linear_half.as_ref().unwrap();
                        let v = [
                            lut[usize::from(r)],
                            lut[usize::from(g)],
                            lut[usize::from(b)],
                            half_one,
                        ];
                        out.add(8 * x).cast::<[u16; 4]>().write_unaligned(v);
                    }
                }
            }
        }
    }
}

/// LARP Winner: writes a see-through picture's texels (`glass`, `width` to
/// a row) into `to`, rows `pitch` bytes apart, as R8G8B8A8: display colours
/// weighted by their alpha, which the draw's shader makes the target's.
///
/// # Safety
/// `to` must be writable for `pitch` bytes for each row of `glass`, and
/// `pitch` at least `4 * width`.
pub(crate) unsafe fn encode_glass(glass: &[[u8; 4]], width: u32, to: *mut u8, pitch: usize) {
    for (y, row) in glass.chunks_exact(width as usize).enumerate() {
        // SAFETY: inside the caller's rows; a texel is four bytes.
        unsafe { std::ptr::copy_nonoverlapping(row.as_ptr().cast::<u8>(), to.add(y * pitch), row.len() * 4) };
    }
}

/// The panel to draw at `place`: its number, its picture and the look it
/// was drawn with (`look_of` gives it, or none if the panel does not fit),
/// unless it is the one numbered `drawn`. Drawn outside the place's lock,
/// which [`show`] takes, its background `solid` of 255.
fn picture(place: Place, drawn: u64, solid: u8, look_of: impl FnOnce(&Panel) -> Option<Look>) -> Option<(u64, Picture, Look)> {
    let (number, panel) = {
        let panel = SLOTS[place as usize].panel.lock().unwrap_or_else(|e| e.into_inner());
        let (number, panel) = panel.as_ref()?;
        if *number == drawn {
            return None;
        }
        (*number, panel.clone())
    };
    let look = look_of(&panel)?;
    Some((number, raster_at(&panel, look, solid), look))
}

pub(crate) use copy::record;

/// GIMZZY: where the middle panel was last copied: its left and top in the back buffer, its scale,
/// and the back buffer's size. For the mouse on its button.
static PLACED_AT: Mutex<Option<(u32, u32, f32, u32, u32)>> = Mutex::new(None);

/// Whether the point `(x, y)` of a window's client area of `client` size is on the button of the
/// panel in the middle (a [`Band::Header`] row, the panel's first).
/// LARP Winner: names what counts the log's warnings and errors, for the
/// dashboard's rendering view (the application makes the log, not this
/// crate).
pub fn log_counts_from(counts: fn() -> [u64; 2]) {
    dash::log_counts_from(counts);
}

pub fn on_header_button(x: i32, y: i32, client: (i32, i32)) -> bool {
    let Some(placed) = *PLACED_AT.lock().unwrap_or_else(|e| e.into_inner()) else { return false };
    let panel = SLOTS[Place::Middle as usize].panel.lock().unwrap_or_else(|e| e.into_inner());
    let Some((_, panel)) = panel.as_ref() else { return false };
    let Some(Band::Header { column, width, .. }) = panel.rows.first().map(|r| &r.band) else { return false };
    button_hit(placed, (*column, *width), (x, y), client)
}

fn button_hit(placed: (u32, u32, f32, u32, u32), button: (u16, u16), at: (i32, i32), client: (i32, i32)) -> bool {
    let (left, top, scale, back_w, back_h) = placed;
    if client.0 <= 0 || client.1 <= 0 || scale <= 0.0 {
        return false;
    }
    // The window's point in the back buffer, then in the panel before scaling.
    let u = (at.0 as f32 * back_w as f32 / client.0 as f32 - left as f32) / scale;
    let v = (at.1 as f32 * back_h as f32 / client.1 as f32 - top as f32) / scale;
    let from = (MARGIN + u32::from(button.0) * CELL_W) as f32;
    let to = from + (u32::from(button.1) * CELL_W) as f32;
    // The title row starts a pixel down; the pill stands inside it.
    (from..to).contains(&u) && (11.0..(1 + TITLE_H - 7) as f32).contains(&v)
}

#[cfg(test)]
mod button_tests {
    use super::*;

    #[test]
    fn a_click_is_found_through_the_windows_stretch() {
        // A panel at (500, 200) of a 2560x1440 picture at scale 1, in a 1280x720 window.
        let placed = (500, 200, 1.0, 2560, 1440);
        let button = (16, 13);
        let middle = ((500 + MARGIN + 22 * CELL_W) as i32 / 2, (200 + 24) / 2);
        assert!(button_hit(placed, button, middle, (1280, 720)));
        assert!(!button_hit(placed, button, (middle.0 - 100, middle.1), (1280, 720)));
        assert!(!button_hit(placed, button, (middle.0, middle.1 + 40), (1280, 720)));
    }
}

/// The drawn panel into the back buffer (D3D12): copied, or where it is
/// see-through drawn over it.
mod copy {
    use std::sync::Mutex;

    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    use super::{Look, PLACES, Panel, Place, SLOTS, Texel, encode, encode_glass, picture, right_look, scale, size};
    use crate::host::transition;
    use crate::planes::PanelColours;

    /// A place's drawn panel: an upload buffer laid out as a texture of the
    /// back buffer's format, for one output, and the number of the panel in
    /// it. A changed panel is drawn into a new buffer; the one before lives
    /// on with the lists that copy from it.
    struct Drawn {
        output: (u32, u32, i32),
        /// LARP Winner: how solid its background was drawn, of 255; 255
        /// where it is copied.
        solid: u8,
        buffer: Option<(ID3D12Resource, D3D12_PLACED_SUBRESOURCE_FOOTPRINT)>,
        /// LARP Winner: the see-through panel, where it is drawn, not copied.
        glass: Option<Glass>,
        number: u64,
        /// How far the picture stands in from the output's edges (the
        /// corner's panel).
        inset: u32,
        /// The scale it was drawn at.
        scale: f32,
    }

    /// LARP Winner: a see-through panel's texture, R8G8B8A8 of the panel's
    /// size: display colours weighted by their alpha. Between lists it
    /// rests readable by pixel shaders; a list that fills it takes it to a
    /// copy's destination and back.
    pub(super) struct Glass {
        pub(super) texture: ID3D12Resource,
        pub(super) width: u32,
        pub(super) height: u32,
    }

    impl Glass {
        pub(super) fn new(device: &ID3D12Device, width: u32, height: u32) -> windows::core::Result<Glass> {
            let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: u64::from(width),
                Height: height,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            let mut texture: Option<ID3D12Resource> = None;
            // SAFETY: plain object creation; the descriptions live through the call.
            unsafe {
                device.CreateCommittedResource(
                    &heap,
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                    None,
                    &mut texture,
                )?;
            }
            Ok(Glass { texture: texture.ok_or_else(windows::core::Error::empty)?, width, height })
        }

        /// Records into `list` the filling of the texture from `buffer`,
        /// which holds its texels at `footprint` ([`encode_glass`]).
        ///
        /// # Safety
        /// `list` is open; the texture rests readable; the caller keeps
        /// `buffer` and the texture until the list has run.
        pub(super) unsafe fn fill(
            &self,
            list: &ID3D12GraphicsCommandList,
            buffer: &ID3D12Resource,
            footprint: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
        ) {
            let (readable, written) = (D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST);
            let from = D3D12_TEXTURE_COPY_LOCATION {
                // SAFETY: a borrowed pointer the location never releases.
                pResource: unsafe { std::mem::transmute_copy(buffer) },
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *footprint },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                // SAFETY: as above.
                pResource: unsafe { std::mem::transmute_copy(&self.texture) },
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            // SAFETY: the caller's; the footprint is the texture's size.
            unsafe {
                list.ResourceBarrier(&[transition(&self.texture, readable, written)]);
                list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
                list.ResourceBarrier(&[transition(&self.texture, written, readable)]);
            }
        }

        /// Records into `list` the draw of the texture over `back` at `at`,
        /// blended by its alpha. `back` comes and is left a copy's
        /// destination; `target` is a view of it as a render target of
        /// `format`. False if nothing was drawn (the host has no pipeline).
        ///
        /// # Safety
        /// `list` is open; `back` is a copy's destination and holds the
        /// texture's size at `at`; the caller keeps the texture until the
        /// list has run.
        pub(super) unsafe fn draw(
            &self,
            device: &ID3D12Device,
            list: &ID3D12GraphicsCommandList,
            back: &ID3D12Resource,
            target: D3D12_CPU_DESCRIPTOR_HANDLE,
            format: DXGI_FORMAT,
            at: [u32; 2],
            colours: PanelColours,
        ) -> bool {
            let (copied, drawn) = (D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_RENDER_TARGET);
            // SAFETY: the caller's.
            unsafe {
                list.ResourceBarrier(&[transition(back, copied, drawn)]);
                let drew =
                    crate::planes::record_panel(device, list, target, format, &self.texture, at, [self.width, self.height], colours);
                list.ResourceBarrier(&[transition(back, drawn, copied)]);
                drew
            }
        }
    }

    /// LARP Winner: set once the host refused a see-through panel's
    /// texture: panels are solid from then on.
    static NO_GLASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Between the corner's panel and the output's edges, before scaling.
    const CORNER_INSET: u32 = 16;

    /// The scale the corner's panel is drawn at: the monitor's scale for
    /// text (its DPI over 96) times how much the picture is stretched into
    /// the window, so that the panel is as large on the screen as the
    /// system's setting asks of text. At 96 DPI it is 3/4: the font's lines
    /// are 18 pixels, a little above the system's own text. In eighths, so
    /// that the panel's edges fall the same from one drawing to the next.
    fn corner_scale(back_height: u32) -> f32 {
        const AT_96_DPI: f32 = 0.75;
        let (dpi, client_height) = crate::host::shown_dpi().unwrap_or((96, back_height));
        let stretch = if client_height > 0 { back_height as f32 / client_height as f32 } else { 1.0 };
        ((dpi as f32 / 96.0 * AT_96_DPI * stretch * 8.0).round() / 8.0).clamp(0.5, 4.0)
    }

    static DRAWN: [Mutex<Option<Drawn>>; 4] = [const { Mutex::new(None) }; 4];

    fn texel(format: DXGI_FORMAT) -> Option<Texel> {
        Some(match format {
            DXGI_FORMAT_R8G8B8A8_UNORM => Texel::Rgba8,
            DXGI_FORMAT_B8G8R8A8_UNORM => Texel::Bgra8,
            DXGI_FORMAT_R10G10B10A2_UNORM => Texel::Rgb10a2,
            DXGI_FORMAT_R16G16B16A16_FLOAT => Texel::Rgba16f,
            _ => return None,
        })
    }

    /// Records into `list` the copies of the panels shown into `back` (in
    /// the copy-destination state, `width` x `height` of `format`), drawing
    /// a panel first if it changed. Returns the buffers copied from, which
    /// the caller keeps until the list has run; `None` if nothing was
    /// recorded.
    pub(crate) fn record(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Option<Vec<ID3D12Resource>> {
        let texel = texel(format)?;
        let mut kept: Vec<ID3D12Resource> = Vec::new();
        for &place in PLACES.iter().filter(|&&place| SLOTS[place as usize].shown.load(std::sync::atomic::Ordering::Acquire)) {
            record_one(host, list, back, format, texel, width, height, place, &mut kept);
        }
        (!kept.is_empty()).then_some(kept)
    }

    /// [`record`] for the panel at `place`: what the list reads is put into
    /// `kept`, which the caller keeps until the list has run.
    #[allow(clippy::too_many_arguments)]
    fn record_one(
        host: &crate::host::Host,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        format: DXGI_FORMAT,
        texel: Texel,
        width: u32,
        height: u32,
        place: Place,
        kept: &mut Vec<ID3D12Resource>,
    ) -> Option<()> {
        let mut drawn = DRAWN[place as usize].lock().unwrap_or_else(|e| e.into_inner());
        let output = (width, height, format.0);
        // LARP Winner: see-through where it is picked and the host can blend
        // a panel over this output; else solid, copied as before.
        let picked = super::opacity();
        let solid = if picked < 255
            && !NO_GLASS.load(std::sync::atomic::Ordering::Relaxed)
            && crate::planes::panel_ready(&host.device, format)
        {
            picked
        } else {
            255
        };
        if let Some(old) = drawn.take_if(|d| d.output != output || d.solid != solid) {
            // A list still on its way may read what it was drawn from.
            kept.extend(old.buffer.map(|b| b.0));
            kept.extend(old.glass.map(|g| g.texture));
        }
        let d = drawn.get_or_insert_with(|| Drawn { output, solid, buffer: None, glass: None, number: 0, inset: 0, scale: 0.0 });
        let look_of = |panel: &Panel| match place {
            Place::Middle => {
                let s = scale(panel, width, height);
                (s > 0).then(|| Look::menu(s))
            }
            Place::Top => {
                let look = Look::corner(corner_scale(height));
                let (w, h) = size(panel, &look);
                (look.px(w + 2 * CORNER_INSET) <= width && look.px(h + 2 * CORNER_INSET) <= height).then_some(look)
            }
            // LARP Winner: the dashboard is tall, and is in the left corner
            // unless GIMZZY's panel has it: drawn smaller where it would not fit.
            Place::Corner | Place::Right => right_look(panel, corner_scale(height), CORNER_INSET, width, height),
        };
        let began = std::time::Instant::now();
        if let Some((number, picture, look)) = picture(place, d.number, solid, look_of) {
            // LARP Winner: the see-through picture's texture, the one there
            // if it has the picture's size, else a new one.
            let glass = picture.glass.as_deref().and_then(|texels| {
                let fits = |g: &Glass| (g.width, g.height) == (picture.width, picture.height);
                let glass = match d.glass.take_if(|g| fits(g)) {
                    Some(glass) => Some(glass),
                    None => match Glass::new(&host.device, picture.width, picture.height) {
                        Ok(glass) => Some(glass),
                        Err(e) => {
                            tracing::warn!(error = %e, "the layer's panels: no texture for a see-through one, they are shown solid");
                            NO_GLASS.store(true, std::sync::atomic::Ordering::Relaxed);
                            None
                        }
                    },
                };
                glass.map(|glass| (glass, texels))
            });
            // (The one before, of another size, until the lists that draw it have run.)
            kept.extend(d.glass.take().map(|g| g.texture));
            let bytes = if glass.is_some() { 4 } else { texel.bytes() as u64 };
            let pitch = (picture.width as u64 * bytes).next_multiple_of(u64::from(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT));
            let Some((resource, data)) = host.upload_buffer(crate::hostmem::Pool::Upload, pitch * u64::from(picture.height)) else {
                // The texture is kept for the next present's try.
                d.glass = glass.map(|g| g.0);
                return None;
            };
            let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: if glass.is_some() { DXGI_FORMAT_R8G8B8A8_UNORM } else { format },
                    Width: picture.width,
                    Height: picture.height,
                    Depth: 1,
                    RowPitch: pitch as u32,
                },
            };
            match glass {
                Some((glass, texels)) => {
                    // SAFETY: the new buffer, mapped, is `pitch` bytes a row
                    // for the picture's rows, and nothing reads it yet; an
                    // open list; the texture rests readable; both are kept
                    // until the list has run.
                    unsafe {
                        encode_glass(texels, picture.width, data, pitch as usize);
                        glass.fill(list, &resource, &footprint);
                    }
                    kept.push(resource);
                    kept.extend(d.buffer.take().map(|b| b.0));
                    d.glass = Some(glass);
                }
                None => {
                    // SAFETY: the new buffer, mapped, is `pitch` bytes a row for the
                    // picture's rows, and nothing reads it yet.
                    unsafe { encode(&picture, texel, data, pitch as usize) };
                    d.buffer = Some((resource, footprint));
                }
            }
            d.number = number;
            d.scale = look.scale;
            d.inset = if place == Place::Middle { 0 } else { look.px(CORNER_INSET) };
            // The dashboard's own cost: it is at the right where GIMZZY's panel has the corner.
            if place == if super::perf::classic() { Place::Right } else { Place::Corner } {
                super::dash::drawn_in(began.elapsed());
            }
        }
        let (wide, tall) = match (&d.glass, &d.buffer) {
            (Some(glass), _) => (glass.width, glass.height),
            (None, Some((_, footprint))) => (footprint.Footprint.Width, footprint.Footprint.Height),
            (None, None) => return None,
        };
        let inset = d.inset;
        if wide + inset > width || tall + inset > height {
            return None;
        }
        let (x, y) = match place {
            Place::Middle => ((width - wide) / 2, (height - tall) / 2),
            Place::Corner => (inset, inset),
            Place::Top => ((width - wide) / 2, inset),
            Place::Right => (width - wide - inset, inset),
        };
        if place == Place::Middle {
            *super::PLACED_AT.lock().unwrap_or_else(|e| e.into_inner()) = Some((x, y, d.scale, width, height));
        }
        if let Some(glass) = d.glass.as_ref() {
            // As `encode` has the colours for the copy: PQ at paper white in
            // ten bits on an HDR10 output, linear in the float format, else
            // display values as they are.
            let colours = match texel {
                Texel::Rgb10a2 if crate::hdr::hdr_active() => PanelColours::Hdr10(crate::hdr::paper_white()),
                Texel::Rgba16f => PanelColours::Linear,
                _ => PanelColours::Display,
            };
            let target = host.rtv(0, Some(back), None);
            // SAFETY: an open list; the back buffer is a copy destination
            // and holds the panel at (x, y); the texture is kept until the
            // list has run.
            unsafe { glass.draw(&host.device, list, back, target, format, [x, y], colours) };
            kept.push(glass.texture.clone());
            return Some(());
        }
        let (buffer, footprint) = d.buffer.as_ref()?;
        let from = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(buffer) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: *footprint },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(back) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        // SAFETY: an open list; the back buffer is a copy destination and
        // holds the footprint at (x, y); the caller keeps the buffer until
        // the list has run.
        unsafe { list.CopyTextureRegion(&to, x, y, 0, &from, None) };
        kept.push(buffer.clone());
        Some(())
    }

    /// LARP Winner: the see-through panel's own lists run for real, on the
    /// system's software device (WARP), with no game and no card of the
    /// PC's: the texture is filled, drawn over a target in each back buffer
    /// format, and the target read back.
    #[cfg(test)]
    mod tests {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
        use windows::Win32::Graphics::Direct3D12::*;
        use windows::Win32::Graphics::Dxgi::Common::*;
        use windows::Win32::Graphics::Dxgi::*;
        use windows::core::Interface;

        use super::super::{Picture, Texel, encode_glass, encode_with_pq, weigh};
        use super::{Glass, PanelColours, texel, transition};

        struct Rig {
            device: ID3D12Device,
            queue: ID3D12CommandQueue,
            allocator: ID3D12CommandAllocator,
            list: ID3D12GraphicsCommandList,
            fence: ID3D12Fence,
            done: u64,
        }

        impl Rig {
            /// None where the system has no software device.
            fn new() -> Option<Rig> {
                // SAFETY: plain object creation.
                unsafe {
                    // The debug layer where the system has it: a list that
                    // uses a resource in a wrong state is then an error.
                    let mut layer: Option<ID3D12Debug> = None;
                    if D3D12GetDebugInterface(&mut layer).is_ok() {
                        layer.iter().for_each(|l| l.EnableDebugLayer());
                    }
                    let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
                    let adapter: IDXGIAdapter = factory.EnumWarpAdapter().ok()?;
                    let mut device: Option<ID3D12Device> = None;
                    D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).ok()?;
                    let device = device?;
                    let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
                    let queue: ID3D12CommandQueue =
                        device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() }).ok()?;
                    let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).ok()?;
                    let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, kind, &allocator, None).ok()?;
                    let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).ok()?;
                    Some(Rig { device, queue, allocator, list, fence, done: 0 })
                }
            }

            /// Runs what the list holds, to its end, and opens it again.
            fn run(&mut self) {
                // SAFETY: our own list, queue and fence.
                unsafe {
                    self.list.Close().expect("the list closes");
                    self.queue.ExecuteCommandLists(&[Some(self.list.cast().expect("a list"))]);
                    self.done += 1;
                    self.queue.Signal(&self.fence, self.done).expect("a signal");
                    let began = std::time::Instant::now();
                    while self.fence.GetCompletedValue() < self.done {
                        assert!(began.elapsed().as_secs() < 30, "the list did not finish");
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    self.allocator.Reset().expect("the allocator resets");
                    self.list.Reset(&self.allocator, None).expect("the list opens");
                }
            }

            /// A buffer of `size` bytes in a heap of `kind`, mapped.
            fn buffer(&self, kind: D3D12_HEAP_TYPE, size: u64) -> (ID3D12Resource, *mut u8) {
                let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: size,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    ..Default::default()
                };
                let mut buffer: Option<ID3D12Resource> = None;
                let mut data = std::ptr::null_mut();
                // SAFETY: plain creation and mapping.
                unsafe {
                    self.device
                        .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut buffer)
                        .expect("a buffer");
                    let buffer = buffer.expect("a buffer");
                    buffer.Map(0, None, Some(&mut data)).expect("mapped");
                    (buffer, data.cast())
                }
            }

            /// What the debug layer holds against the lists run so far.
            fn errors(&self) -> Vec<String> {
                let Ok(queue) = self.device.cast::<ID3D12InfoQueue>() else { return Vec::new() };
                let mut errors = Vec::new();
                // SAFETY: each message read into a buffer of the size the queue reports.
                unsafe {
                    for i in 0..queue.GetNumStoredMessages() {
                        let mut size = 0;
                        if queue.GetMessage(i, None, &mut size).is_err() || size == 0 {
                            continue;
                        }
                        let mut buffer = vec![0u64; size.div_ceil(8)];
                        let message = buffer.as_mut_ptr().cast::<D3D12_MESSAGE>();
                        if queue.GetMessage(i, Some(message), &mut size).is_ok() {
                            let m = &*message;
                            if m.Severity.0 <= D3D12_MESSAGE_SEVERITY_ERROR.0 {
                                let text = std::slice::from_raw_parts(m.pDescription, m.DescriptionByteLength);
                                errors.push(String::from_utf8_lossy(text).trim_end_matches('\0').to_string());
                            }
                        }
                    }
                }
                errors
            }
        }

        const TARGET: (u32, u32) = (40, 20);
        const PANEL: (u32, u32) = (8, 4);
        /// What the target holds before a panel is drawn: a display colour.
        const UNDER: [u8; 3] = [200, 120, 40];

        /// An IEEE half as an f32 (normal values and zero).
        fn unhalf(h: u16) -> f32 {
            let (exp, frac) = (i32::from(h >> 10 & 0x1F), f32::from(h & 0x3FF) / 1024.0);
            if exp == 0 { 0.0 } else { (1.0 + frac) * 2f32.powi(exp - 15) }
        }

        /// A read back texel of `texel`'s layout as red, green and blue, 0 to 1 (or linear light).
        fn colour_of(bytes: &[u8], layout: Texel) -> [f32; 3] {
            match layout {
                Texel::Rgba8 => [bytes[0], bytes[1], bytes[2]].map(|v| f32::from(v) / 255.0),
                Texel::Bgra8 => [bytes[2], bytes[1], bytes[0]].map(|v| f32::from(v) / 255.0),
                Texel::Rgb10a2 => {
                    let v = u32::from_le_bytes(bytes[..4].try_into().unwrap());
                    [v & 1023, v >> 10 & 1023, v >> 20 & 1023].map(|c| c as f32 / 1023.0)
                }
                Texel::Rgba16f => [0, 2, 4].map(|at| unhalf(u16::from_le_bytes([bytes[at], bytes[at + 1]]))),
            }
        }

        /// What the panel's shader makes of a see-through texel: its colour
        /// in the target's terms, weighted by its alpha, and the alpha.
        fn source(texel: [u8; 4], colours: PanelColours) -> ([f32; 3], f32) {
            let alpha = f32::from(texel[3]) / 255.0;
            let weighted = [texel[0], texel[1], texel[2]].map(|v| f32::from(v) / 255.0);
            let straight = weighted.map(|v| (v / alpha.max(1e-4)).clamp(0.0, 1.0));
            let colour = match colours {
                PanelColours::Display => return (weighted, alpha),
                PanelColours::Hdr10(white) => {
                    let lin = straight.map(|v| f64::from(v).powf(2.2));
                    let rows = [
                        [0.6274039, 0.3292830, 0.0433131],
                        [0.0690973, 0.9195404, 0.0113623],
                        [0.0163914, 0.0880133, 0.8955953],
                    ];
                    rows.map(|row| crate::hdr::pq_encode((row[0] * lin[0] + row[1] * lin[1] + row[2] * lin[2]) * f64::from(white)) as f32)
                }
                PanelColours::Linear => straight.map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }),
            };
            (colour.map(|c| c * alpha), alpha)
        }

        /// Texels of every kind: solid, the background's shares, nothing,
        /// and a glyph's edge between two of them.
        fn texels(turn: u8) -> Vec<[u8; 4]> {
            let colours: [[u8; 3]; 4] = [[238, 241, 246], [15, 16, 21], [239, 138, 191], [228, 182, 100]];
            let alphas: [u8; 8] = [255, 153, 0, 224, 51, 204, 102, 1];
            (0..PANEL.0 * PANEL.1)
                .map(|i| {
                    let (x, y) = (i % PANEL.0, i / PANEL.0);
                    weigh(colours[((x + y + u32::from(turn)) % 4) as usize], alphas[((x + 3 * y + u32::from(turn)) % 8) as usize])
                })
                .collect()
        }

        fn check(rig: &mut Rig, format: DXGI_FORMAT, colours: PanelColours) {
            let layout = texel(format).expect("a back buffer format");
            let name = format!("{format:?} {colours:?}");
            // SAFETY: plain creation; lists of our own; buffers of the sizes written and read.
            unsafe {
                // The target, a copy's destination as a back buffer comes, filled with one colour.
                let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Width: u64::from(TARGET.0),
                    Height: TARGET.1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                    ..Default::default()
                };
                let mut target: Option<ID3D12Resource> = None;
                rig.device
                    .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut target)
                    .expect("a target");
                let target = target.expect("a target");
                let views: ID3D12DescriptorHeap = rig
                    .device
                    .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                        Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                        NumDescriptors: 1,
                        ..Default::default()
                    })
                    .expect("a heap");
                let view = views.GetCPUDescriptorHandleForHeapStart();
                rig.device.CreateRenderTargetView(&target, None, view);
                let pitch = (TARGET.0 as usize * layout.bytes()).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as usize);
                let (under, data) = rig.buffer(D3D12_HEAP_TYPE_UPLOAD, (pitch * TARGET.1 as usize) as u64);
                let plain =
                    Picture { width: TARGET.0, height: TARGET.1, pixels: vec![UNDER; (TARGET.0 * TARGET.1) as usize], glass: None };
                encode_with_pq(&plain, layout, None, data, pitch);
                let placed = |format: DXGI_FORMAT, (width, height): (u32, u32), pitch: usize| D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: width, Height: height, Depth: 1, RowPitch: pitch as u32 },
                };
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&under),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: placed(format, TARGET, pitch) },
                };
                let to = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&target),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                };
                rig.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
                // What the target holds there, in its own terms.
                let mut under_bytes = vec![0u8; pitch];
                std::ptr::copy_nonoverlapping(data, under_bytes.as_mut_ptr(), pitch);
                let under_colour = colour_of(&under_bytes, layout);

                // The panel: made, filled and drawn; then filled anew in a
                // list of its own and drawn elsewhere, as a later present does.
                let glass = Glass::new(&rig.device, PANEL.0, PANEL.1).expect("a texture");
                let glass_pitch = (PANEL.0 as usize * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as usize);
                let places = [[5u32, 3u32], [27, 13]];
                let mut kept = Vec::new();
                for (turn, at) in places.into_iter().enumerate() {
                    let (buffer, data) = rig.buffer(D3D12_HEAP_TYPE_UPLOAD, (glass_pitch * PANEL.1 as usize) as u64);
                    encode_glass(&texels(turn as u8), PANEL.0, data, glass_pitch);
                    glass.fill(&rig.list, &buffer, &placed(DXGI_FORMAT_R8G8B8A8_UNORM, PANEL, glass_pitch));
                    assert!(glass.draw(&rig.device, &rig.list, &target, view, format, at, colours), "{name}: nothing was drawn");
                    kept.push(buffer);
                    rig.run();
                }
                // Read back.
                rig.list.ResourceBarrier(&[transition(&target, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
                let (read, footprint) = crate::capture::read_back(&rig.device, &rig.list, &target).expect("a read back");
                rig.list.ResourceBarrier(&[transition(&target, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
                rig.run();
                let mut data = std::ptr::null_mut();
                read.Map(0, None, Some(&mut data)).expect("mapped");
                let rows = footprint.Footprint.RowPitch as usize;
                let bytes = std::slice::from_raw_parts(data.cast::<u8>(), rows * TARGET.1 as usize);
                // A step of the format and the rounding of a blend on it;
                // for the float format, of the halves and the powers.
                let near = match layout {
                    Texel::Rgba8 | Texel::Bgra8 => 1.6 / 255.0,
                    Texel::Rgb10a2 => 2.5 / 1023.0,
                    Texel::Rgba16f => 3e-3,
                };
                for y in 0..TARGET.1 {
                    for x in 0..TARGET.0 {
                        let got = colour_of(&bytes[y as usize * rows + x as usize * layout.bytes()..], layout);
                        let inside = places
                            .iter()
                            .position(|at| (at[0]..at[0] + PANEL.0).contains(&x) && (at[1]..at[1] + PANEL.1).contains(&y));
                        let want = match inside {
                            None => under_colour,
                            Some(turn) => {
                                let (px, py) = (x - places[turn][0], y - places[turn][1]);
                                let (weighted, alpha) = source(texels(turn as u8)[(py * PANEL.0 + px) as usize], colours);
                                std::array::from_fn(|n| weighted[n] + under_colour[n] * (1.0 - alpha))
                            }
                        };
                        for n in 0..3 {
                            assert!(
                                (got[n] - want[n]).abs() <= near,
                                "{name}: at {x},{y} channel {n} is {} for {} (panel texel {inside:?})",
                                got[n],
                                want[n]
                            );
                        }
                    }
                }
                read.Unmap(0, None);
                drop(kept);
            }
        }

        #[test]
        fn a_see_through_panel_is_blended_over_the_target_texel_for_texel() {
            let Some(mut rig) = Rig::new() else {
                eprintln!("no software device on this system: the panel's draw was not run");
                return;
            };
            let layer = rig.device.cast::<ID3D12InfoQueue>().is_ok();
            for (format, colours) in [
                (DXGI_FORMAT_R8G8B8A8_UNORM, PanelColours::Display),
                (DXGI_FORMAT_B8G8R8A8_UNORM, PanelColours::Display),
                (DXGI_FORMAT_R10G10B10A2_UNORM, PanelColours::Display),
                (DXGI_FORMAT_R10G10B10A2_UNORM, PanelColours::Hdr10(203.0)),
                (DXGI_FORMAT_R16G16B16A16_FLOAT, PanelColours::Linear),
            ] {
                check(&mut rig, format, colours);
            }
            let errors = rig.errors();
            assert!(errors.is_empty(), "the debug layer: {errors:#?}");
            println!("five formats drawn and read back on the software device; the debug layer was {}", if layer { "on, with no error" } else { "not there" });
        }

        /// On an HDR10 output a solid texel is the word the copy writes
        /// ([`crate::hdr::pq_word`]), to within two steps of ten bits.
        #[test]
        fn the_shaders_hdr10_is_the_copys() {
            for colour in [[238u8, 241, 246], [15, 16, 21], [239, 138, 191], [128, 138, 152], [0, 0, 0], [255, 255, 255]] {
                let word = crate::hdr::pq_word(colour, 203.0);
                let copied = [word & 1023, word >> 10 & 1023, word >> 20 & 1023].map(|c| c as f32 / 1023.0);
                let (drawn, alpha) = source(weigh(colour, 255), PanelColours::Hdr10(203.0));
                assert_eq!(alpha, 1.0);
                for n in 0..3 {
                    assert!((drawn[n] - copied[n]).abs() <= 2.0 / 1023.0, "{colour:?}: {drawn:?} for {copied:?}");
                }
            }
        }
    }
}

/// LARP Winner: the see-through picture beside the solid one.
#[cfg(test)]
mod glass_tests {
    /// Whether a pixel is on a see-through panel's outline: its line, or
    /// the squares its round corners are in.
    fn outline(look: Look, width: u32, height: u32, at: usize) -> bool {
        let (x, y) = (at as u32 % width, at as u32 / width);
        let (r, one) = (look.px(RADIUS), look.px(1).max(1));
        let (from_side, from_end) = (x.min(width - 1 - x), y.min(height - 1 - y));
        from_side < one || from_end < one || (from_side < r && from_end < r)
    }

    use super::*;

    fn span(column: u16, text: &str, tone: Tone) -> Span {
        Span { column, text: text.to_string(), tone }
    }

    /// Rows of every kind that stand on the background itself.
    fn plain() -> Panel {
        Panel {
            columns: 30,
            rows: vec![
                Row { band: Band::Plain, spans: vec![span(0, "frames", Tone::Dim), span(24, "61 fps", Tone::Value)] },
                Row { band: Band::Rule, spans: Vec::new() },
                Row { band: Band::Head, spans: vec![span(0, "61", Tone::Heading), span(5, "fps", Tone::Dim)] },
                Row { band: Band::Bars(vec![(200, Tone::Value), (90, Tone::Fixed)]), spans: Vec::new() },
                Row { band: Band::Meter { parts: vec![(30_000, [86, 156, 255])], mark: Some(50_000), thick: 4 }, spans: Vec::new() },
                Row { band: Band::Plain, spans: Vec::new() },
                Row { band: Band::Plain, spans: Vec::new() },
            ],
        }
    }

    /// With the bands that are background of another shade.
    fn menu() -> Panel {
        let mut panel = plain();
        panel.rows.insert(0, Row { band: Band::Title, spans: vec![span(0, "SETTINGS", Tone::Heading)] });
        panel.rows.push(Row { band: Band::Selected, spans: vec![span(1, "Panel opacity", Tone::Text), span(24, "70%", Tone::Now)] });
        panel
    }

    #[test]
    fn a_weighted_colour_is_the_colour_by_its_alpha() {
        assert_eq!(weigh([255, 128, 0], 255), [255, 128, 0, 255]);
        assert_eq!(weigh([255, 128, 0], 0), [0, 0, 0, 0]);
        assert_eq!(weigh([255, 100, 15], 153), [153, 60, 9, 153]);
    }

    #[test]
    fn the_solid_picture_differs_only_where_dim_text_is_lighter() {
        // A panel with no dim text is the same picture at every opacity; a
        // solid one has no see-through form.
        let mut bright = menu();
        for row in &mut bright.rows {
            row.spans.retain(|s| s.tone != Tone::Dim);
        }
        for look in [Look::corner(0.75), Look::corner(1.5), Look::menu(1), Look::menu(2)] {
            let solid = raster_at(&bright, look, 255);
            assert!(solid.glass.is_none());
            for share in [204, 153, 102, 51] {
                let glass = raster_at(&bright, look, share);
                assert_eq!(glass.pixels, solid.pixels, "{look:?} at {share}");
                assert_eq!(glass.glass.as_ref().map(Vec::len), Some(solid.pixels.len()));
            }
            assert_ne!(raster_at(&menu(), look, 153).pixels, raster_at(&menu(), look, 255).pixels);
        }
    }

    #[test]
    fn a_see_through_panels_corners_are_round() {
        for (look, share) in [(Look::corner(0.75), 178u8), (Look::corner(1.0), 102), (Look::corner(2.0), 178), (Look::menu(1), 178), (Look::menu(2), 64)] {
            let picture = raster_at(&plain(), look, share);
            let glass = picture.glass.as_ref().unwrap();
            let (w, h) = (picture.width, picture.height);
            let at = |x: u32, y: u32| glass[(y * w + x) as usize];
            // The very corners show nothing of the panel, all four alike.
            for corner in [at(0, 0), at(w - 1, 0), at(0, h - 1), at(w - 1, h - 1)] {
                assert_eq!(corner, [0; 4], "{look:?}");
            }
            // The four corners mirror each other.
            let r = look.px(RADIUS);
            for y in 0..r {
                for x in 0..r {
                    let first = at(x, y);
                    assert!(first == at(w - 1 - x, y) && first == at(x, h - 1 - y) && first == at(w - 1 - x, h - 1 - y), "{look:?} {x},{y}");
                    assert!(first[..3].iter().all(|&c| c <= first[3]));
                }
            }
            // The line around it: a menu's own, solid; a corner panel's faint
            // one, as see-through as the background, and lighter than it.
            let side = at(0, h / 2);
            if look.border {
                assert_eq!(side, weigh(shade(30), 255));
            } else {
                assert_eq!(side, weigh(shade(HAIRLINE), share));
                assert_eq!(at(w / 2, 0), side);
                assert_eq!(at(w / 2, h - 1), side);
            }
            // Where the arc meets the sides the line goes on: on the diagonal
            // there is a texel of it between nothing and the background.
            let diagonal: Vec<[u8; 4]> = (0..r).map(|n| at(n, n)).collect();
            let lined = diagonal.iter().any(|t| t[3] > 0 && *t != weigh(shade(0), share));
            assert!(diagonal[0] == [0; 4] && lined && diagonal[r as usize - 1] == weigh(shade(0), share), "{look:?}: {diagonal:?}");
            // The solid picture has no round corners: it is copied as a rectangle.
            assert_eq!(raster_at(&plain(), look, 255).pixels[0], if look.border { shade(30) } else { shade(0) });
        }
    }

    #[test]
    fn dim_text_is_lighter_the_more_shows_through() {
        assert_eq!(ink(Tone::Dim, 255), tone(Tone::Dim));
        let lightness = |c: [u8; 3]| c.iter().map(|&v| u32::from(v)).sum::<u32>();
        let mut before = lightness(tone(Tone::Dim));
        for share in [230u8, 204, 178, 140, 102] {
            let now = lightness(ink(Tone::Dim, share));
            assert!(now > before && now < lightness(tone(Tone::Text)), "at {share}: {now} after {before}");
            before = now;
        }
        assert_eq!(ink(Tone::Dim, 64), ink(Tone::Dim, 0));
        // The other tones are as they are.
        for other in [Tone::Heading, Tone::Text, Tone::Value, Tone::Fixed, Tone::Now, Tone::Later, Tone::Rgb([1, 2, 3])] {
            assert_eq!(ink(other, 51), tone(other));
        }
    }

    #[test]
    fn see_through_over_its_own_background_is_the_solid_picture() {
        // Text, lines and bars on the plain background: laid over that
        // background made solid, the see-through picture is the solid one,
        // to the rounding of its eight-bit steps (the colour's, the alpha's
        // and the cover's).
        let under = shade(0);
        for look in [Look::corner(0.75), Look::corner(1.0), Look::menu(2)] {
            for share in [204u8, 153, 102, 51] {
                let picture = raster_at(&plain(), look, share);
                let glass = picture.glass.as_ref().unwrap();
                for (at, (texel, solid)) in glass.iter().zip(&picture.pixels).enumerate() {
                    // (But on its outline, which only the see-through picture has.)
                    if outline(look, picture.width, picture.height, at) {
                        continue;
                    }
                    for n in 0..3 {
                        let over = f32::from(texel[n]) + f32::from(under[n]) * (1.0 - f32::from(texel[3]) / 255.0);
                        assert!((over - f32::from(solid[n])).abs() <= 2.5, "{look:?} at {share}: pixel {at} is {texel:?} for {solid:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_background_lets_through_and_what_is_on_it_does_not() {
        let look = Look::corner(1.0);
        for share in [204u8, 153, 102, 51] {
            for panel in [plain(), menu()] {
                let picture = raster_at(&panel, look, share);
                let glass = picture.glass.as_ref().unwrap();
                // No texel's colour is more than its alpha lets it be.
                assert!(glass.iter().all(|t| t[..3].iter().all(|&c| c <= t[3])));
                // No texel is more see-through than was picked, but where the corners are round.
                let (w, h) = (picture.width, picture.height);
                assert!(glass.iter().enumerate().all(|(at, t)| t[3] >= share || outline(look, w, h, at)));
                // In the margin at the left, over the round corner at the bottom,
                // nothing is drawn and no glyph is near: the background by the picked share.
                let empty = glass[(look.px(look.margin / 4) + w * (h - look.px(RADIUS) - 2)) as usize];
                assert_eq!(empty, weigh(shade(0), share), "an empty place at {share}");
                // The text is solid where a glyph covers a pixel wholly, and
                // the background right beside it more solid than far from it.
                let solid = glass.iter().filter(|t| t[3] == 255).count();
                let edge = glass.iter().filter(|t| t[3] > share && t[3] < 255).count();
                assert!(solid > 200 && edge > 200, "{solid} solid, {edge} at an edge");
            }
        }
        // At or over the edge's own share no background is made more solid:
        // every texel that is not solid has a glyph's own edge on it.
        let picture = raster_at(&plain(), look, 240);
        let under = weigh(shade(0), 240);
        let (w, h) = (picture.width, picture.height);
        let glass = picture.glass.unwrap();
        assert!(glass.iter().enumerate().all(|(at, t)| *t == under || t[3] == 255 || t[..3] != under[..3] || outline(look, w, h, at)));
    }

    #[test]
    fn a_title_and_the_selected_row_are_background_too() {
        let look = Look::menu(1);
        let picture = raster_at(&menu(), look, 153);
        let glass = picture.glass.as_ref().unwrap();
        let at = |x: u32, y: u32| (y * picture.width + x) as usize;
        // In the title's band, past its text and under its accent line.
        let title = at(picture.width - 30, 30);
        assert_eq!(picture.pixels[title], shade(9));
        assert_eq!(glass[title], weigh(shade(9), 153));
        // The accent line over it is solid.
        assert_eq!(glass[at(picture.width - 30, 2)], weigh(accent(), 255));
        // The border is solid.
        assert_eq!(glass[at(0, picture.height / 2)], weigh(shade(30), 255));
    }

    #[test]
    fn an_edge_reaches_two_of_the_glyphs_pixels() {
        for (k, pad) in [(0.5f32, 1u32), (0.75, 2), (1.0, 2), (2.0, 4), (4.0, 8), (9.0, 8)] {
            let mask = Mask::of('H', k);
            assert_eq!(mask.pad, pad, "at {k}");
            assert_eq!(mask.edge.len(), ((mask.width + 2 * pad) * (mask.height + 2 * pad)) as usize);
            // Where the glyph covers a pixel the edge is that cover; it is never more than 1.
            let wide = (mask.width + 2 * pad) as usize;
            for y in 0..mask.height as usize {
                for x in 0..mask.width as usize {
                    let (cover, edge) = (mask.cover[y * mask.width as usize + x], mask.edge[(y + pad as usize) * wide + x + pad as usize]);
                    assert!(f32::from(edge) >= (cover * 255.0).floor(), "{k}: {x},{y} {edge} {cover}");
                }
            }
            // A blank has none.
            assert!(Mask::of(' ', k).edge.iter().all(|&e| e == 0));
        }
    }
}

#[cfg(test)]
mod hdr_encode_tests {
    use super::*;

    #[test]
    fn hdr10_pq_encode_cache_matches_pq_word_exactly() {
        let palette = [
            [0, 0, 0],
            [18, 20, 24],
            [255, 255, 255],
            [255, 180, 40],
            [80, 200, 120],
            [220, 60, 60],
        ];
        let width = 32u32;
        let height = 8u32;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let idx = if x < 16 { (y as usize) % palette.len() } else { ((x + y) as usize) % palette.len() };
                pixels.push(palette[idx]);
            }
        }
        let pic = Picture { width, height, pixels, glass: None };
        let pitch = (width as usize * 4).next_multiple_of(256);
        let mut buf = vec![0u8; pitch * height as usize];
        let white = 150.0f32;
        // SAFETY: `buf` is `pitch * height` bytes and `pitch >= width * 4`.
        unsafe { encode_with_pq(&pic, Texel::Rgb10a2, Some(white), buf.as_mut_ptr(), pitch) };
        for y in 0..height as usize {
            for x in 0..width as usize {
                let off = y * pitch + x * 4;
                let got = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
                let want = crate::hdr::pq_word(pic.pixels[y * width as usize + x], white);
                assert_eq!(got, want, "mismatch at ({x}, {y})");
            }
        }
    }
}
