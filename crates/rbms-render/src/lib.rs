#![forbid(unsafe_code)]

pub mod bitmap_font;
pub mod cpu;
pub mod ctx;
pub mod font;
pub mod glyph_atlas;
pub mod golden;
pub mod hud;
pub mod playfield;
pub mod region;
pub mod result;
pub mod select;
pub mod skin;
pub mod skin_render;
pub mod text;
pub mod theme;
pub mod toast;

use std::sync::{Mutex, MutexGuard, PoisonError};

pub use cpu::{CpuCanvas, apply_blend, apply_tint, distance_field_fragment};
pub use ctx::{RenderCtx, with_render_ctx};
pub use font::{
    FontWeight, LAYOUT_CACHE_LIMIT, RUN_CACHE_LIMIT, TextContext, TextStyle, cache_stats, draw_text, draw_text_centered, draw_text_centered_styled,
    draw_text_right, draw_text_right_styled, draw_text_styled, end_text_frame, fit_text, fit_text_styled, glyph_atlas_stats, load_font, reset_ui_family,
    set_ui_family, system_locale, text_width, text_width_styled, with_text_context,
};
pub use glyph_atlas::{ATLAS_MAX_DIM, ATLAS_TEXTURE_KEY, AtlasEntry, GlyphAtlas, GlyphAtlasBinding};
pub use golden::{GOLDEN_UPDATE_ENV, GoldenDiff, GoldenImage, GoldenOptions, PngCodec, assert_golden_png};
pub use hud::{HudPace, HudView, render_hud, render_hud_ctx};
pub use playfield::{LaneShade, PlayfieldView, render_key_bomb, render_lane_cover, render_playfield_view};
pub use region::RegionRenderer;
pub use result::{
    KEY_LANE_KIND, LANE_KIND_COUNT, RANK_BANDS, RATE_STEPS, ResultExtras, ResultPalette, ResultView, SCRATCH_LANE_KIND, TargetView, dj_rank, dj_rank_label,
    draw_rank_bar, draw_rank_bar_stepped, ex_delta_label, lane_kind_total, rate_27, render_result, render_result_ctx, render_result_with_palette,
    render_result_with_palette_ctx,
};
pub use select::{
    CoverState, DensityView, DetailView, RecordRowView, RecordsView, SelectDetail, SelectHot, SelectModal, SelectRow, SelectView, StatCell, cover_rect,
    render_select, render_select_ctx, render_select_modal,
};
pub use skin::{Skin, SkinConfig, SkinError};
pub use skin_render::{
    BgaFrame, BpmTimeline, FrameData, FrameSeries, GaugeFrame, GaugeHistory, IndicatorHit, IndicatorScale, NoExpressions, NoteDistribution, PaceLoss,
    PacePoint, PaceSeries, RecentHits, ReferenceImage, ReferenceImages, SkinAssets, SkinFrame, SkinImage, SkinObjectKind, SkinPointer, SkinPointerButton,
    SkinScreen, SkinViewport, SongBars, TimingDot, TimingDots, TimingHistogram, parse_hex_color,
};
pub use theme::{SelectLayout, SelectLayoutConfig, Theme, ThemeConfig, select_layout, set_theme, theme};
pub use toast::{ToastLevel, ToastView, render_toasts, render_toasts_ctx, render_toasts_with_bottom_inset, toast_color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(235, 235, 235);
    pub const BLUE: Color = Color::rgb(70, 130, 230);
    pub const RED: Color = Color::rgb(230, 70, 70);
    pub const GREEN: Color = Color::rgb(70, 220, 120);
    pub const YELLOW: Color = Color::rgb(230, 210, 70);
    pub const ORANGE: Color = Color::rgb(230, 150, 60);
    /// What an early hit is written in, and the bar of the run in progress.
    pub const CYAN: Color = Color::rgb(90, 210, 230);
    pub const GRAY: Color = Color::rgb(96, 96, 96);
    pub const LANE_BG: Color = Color::rgb(18, 18, 24);
    pub const JUDGE_LINE: Color = Color::rgb(200, 40, 40);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    /// The overlap of two rectangles, or `None` when they do not meet. A rectangle with a
    /// non-positive extent meets nothing.
    pub fn intersect(&self, other: &Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

/// Highest value any 8-bit colour channel can hold. Blend factors are evaluated in this same
/// fixed-point range so `channel * factor / CHANNEL_MAX` stays in `u8`.
pub const CHANNEL_MAX: u32 = 255;

impl Color {
    /// The colour's red, green, blue and alpha as the shares of one a shader works in.
    pub fn unit_channels(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a].map(|channel| channel as f32 / CHANNEL_MAX as f32)
    }
}

/// The lock on `mutex`, whoever panicked while holding it before: nothing this crate keeps behind a
/// lock is left half written by a panic.
pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Bytes per pixel in every RGBA8 buffer this crate hands to or takes from a backend.
pub const BYTES_PER_PIXEL: usize = 4;

/// One term of a blend equation, in the OpenGL sense the reference implementation configures.
///
/// Kept as data rather than baked into either backend so the CPU reference canvas and the wgpu
/// pipelines derive their blending from the same table ([`BlendMode::factors`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendFactor {
    Zero,
    One,
    SrcAlpha,
    OneMinusSrcAlpha,
    SrcColor,
    OneMinusDstColor,
}

/// The four factors of one blend mode: `dst = src * src_factor + dst * dst_factor`, colour and
/// alpha channels weighted separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlendFactors {
    pub src_color: BlendFactor,
    pub dst_color: BlendFactor,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
}

/// How a textured quad combines with what is already on the target.
///
/// The variants are the blend states the reference implementation actually configures
/// (`Skin.java:636-645`): skin `blend` 2 is additive, 4 multiplies, 9 inverts the destination, and
/// every other integer — 0, 1, and the undefined values — leaves the default alpha blend in place.
/// Skin `blend` 3 sets a subtract equation and restores `FUNC_ADD` before the draw, so it reaches
/// the screen as an ordinary additive quad; there is deliberately no `Subtract` variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    /// `GL(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)`. Skin blend 0, 1 and anything unrecognised.
    #[default]
    Alpha,
    /// `GL(SRC_ALPHA, ONE)`. Skin blend 2 and 3.
    Add,
    /// `GL(ZERO, SRC_COLOR)`. Skin blend 4.
    Multiply,
    /// `GL(ONE_MINUS_DST_COLOR, ZERO)`. Skin blend 9.
    InvertDst,
}

impl BlendMode {
    /// The skin file's `blend` integer mapped to a mode. Unrecognised values fall back to
    /// [`BlendMode::Alpha`], which is what leaving the blend function untouched amounts to.
    pub const fn from_skin_blend(blend: i32) -> BlendMode {
        match blend {
            SKIN_BLEND_ADD | SKIN_BLEND_SUBTRACT_RESTORED => BlendMode::Add,
            SKIN_BLEND_MULTIPLY => BlendMode::Multiply,
            SKIN_BLEND_INVERT_DST => BlendMode::InvertDst,
            _ => BlendMode::Alpha,
        }
    }

    /// The blend equation's four factors.
    ///
    /// Only [`BlendMode::Alpha`] weights the target's alpha, and it does so with the `OVER` pair
    /// (`One`, `OneMinusSrcAlpha`) the GPU pipeline uses, which leaves an already-opaque target
    /// opaque. The other three modes leave alpha alone rather than letting an additive or
    /// multiplicative draw make the screen transparent.
    pub const fn factors(self) -> BlendFactors {
        match self {
            BlendMode::Alpha => BlendFactors {
                src_color: BlendFactor::SrcAlpha,
                dst_color: BlendFactor::OneMinusSrcAlpha,
                src_alpha: BlendFactor::One,
                dst_alpha: BlendFactor::OneMinusSrcAlpha,
            },
            BlendMode::Add => {
                BlendFactors { src_color: BlendFactor::SrcAlpha, dst_color: BlendFactor::One, src_alpha: BlendFactor::Zero, dst_alpha: BlendFactor::One }
            }
            BlendMode::Multiply => {
                BlendFactors { src_color: BlendFactor::Zero, dst_color: BlendFactor::SrcColor, src_alpha: BlendFactor::Zero, dst_alpha: BlendFactor::One }
            }
            BlendMode::InvertDst => BlendFactors {
                src_color: BlendFactor::OneMinusDstColor,
                dst_color: BlendFactor::Zero,
                src_alpha: BlendFactor::Zero,
                dst_alpha: BlendFactor::One,
            },
        }
    }
}

/// Skin `blend` value for additive drawing.
const SKIN_BLEND_ADD: i32 = 2;

/// Skin `blend` value that asks for subtraction but restores `FUNC_ADD` before drawing, so it is
/// additive on screen. See [`BlendMode`].
const SKIN_BLEND_SUBTRACT_RESTORED: i32 = 3;

/// Skin `blend` value for multiplicative drawing.
const SKIN_BLEND_MULTIPLY: i32 = 4;

/// Skin `blend` value that inverts the destination.
const SKIN_BLEND_INVERT_DST: i32 = 9;

/// How a texture is sampled when the quad is not drawn at its source size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextureFilter {
    /// Nearest texel. The default, and what a 1:1 blit wants.
    #[default]
    Nearest,
    /// Bilinear interpolation of the four surrounding texels, clamped at the texture edge.
    Linear,
}

/// Normalised source rectangle, `(u0, v0)` top left and `(u1, v1)` bottom right. A skin's
/// `divx`/`divy` cell is converted to one of these by the loader.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvRect {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

impl UvRect {
    /// The whole texture.
    pub const FULL: UvRect = UvRect { u0: 0.0, v0: 0.0, u1: 1.0, v1: 1.0 };

    pub const fn new(u0: f32, v0: f32, u1: f32, v1: f32) -> UvRect {
        UvRect { u0, v0, u1, v1 }
    }

    /// The rectangle covering pixels `[x, x + w) x [y, y + h)` of a `tex_w` x `tex_h` texture.
    pub fn from_pixels(x: u32, y: u32, w: u32, h: u32, tex_w: u32, tex_h: u32) -> UvRect {
        let (tw, th) = (tex_w.max(1) as f32, tex_h.max(1) as f32);
        UvRect { u0: x as f32 / tw, v0: y as f32 / th, u1: (x + w) as f32 / tw, v1: (y + h) as f32 / th }
    }
}

/// Handle to a texture a backend holds. Ids are never reused, so a handle released by one owner
/// cannot start naming another owner's texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureId(pub u32);

/// A rectangle of a texture's own pixels, `width` x `height` from `(x, y)`, the first row on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TexelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl TexelRect {
    /// Whether the rectangle has pixels in it and lies inside a texture of `size`.
    pub fn fits(&self, size: (u32, u32)) -> bool {
        let inside = |start: u32, extent: u32, edge: u32| extent > 0 && start.checked_add(extent).is_some_and(|end| end <= edge);
        inside(self.x, self.width, size.0) && inside(self.y, self.height, size.1)
    }
}

/// Everything one textured quad needs beyond the texture itself.
#[derive(Debug, Clone, Copy)]
pub struct QuadParams {
    /// Where the quad lands, in logical screen pixels.
    pub dst: Rect,
    /// Which part of the texture to read.
    pub src: UvRect,
    /// Multiplied into the sampled texel, alpha included.
    pub tint: Color,
    pub blend: BlendMode,
    pub filter: TextureFilter,
    /// Degrees, positive clockwise on screen. A skin's `angle` is counter-clockwise in a y-up
    /// space, so the loader negates it. Zero skips the rotating path entirely.
    pub angle_deg: f32,
    /// Rotation centre in pixels, relative to `dst`'s top left with y increasing downwards. A
    /// skin's `center` 0..9 is converted by [`skin_center_offset`].
    pub center: (f32, f32),
}

impl QuadParams {
    /// An unrotated, unfiltered, alpha-blended quad drawing the whole texture untinted.
    pub fn new(dst: Rect) -> QuadParams {
        QuadParams {
            dst,
            src: UvRect::FULL,
            tint: Color { r: 255, g: 255, b: 255, a: 255 },
            blend: BlendMode::Alpha,
            filter: TextureFilter::Nearest,
            angle_deg: 0.0,
            center: (0.0, 0.0),
        }
    }

    /// Whether this quad has to go through a backend's rotating path.
    pub fn is_rotated(&self) -> bool {
        self.angle_deg != 0.0
    }
}

/// Half the width of the ramp a distance field's edge is smoothed over, in the field's own units
/// (`distance_field.frag`: `const float smoothing = 1.0/16.0`).
///
/// It is a share of the field and not of the screen, so the edge of a glyph drawn large is as many
/// times wider on screen as the glyph is, and the edge of one drawn small is narrower than a pixel.
pub const DISTANCE_FIELD_SMOOTHING: f32 = 1.0 / 16.0;

/// The distance a field holds along a glyph's outline: more inside it, less outside
/// (`distance_field.frag`: `smoothstep(0.5 - smoothing, 0.5 + smoothing, distance)`).
pub const DISTANCE_FIELD_EDGE: f32 = 0.5;

/// What the reference's distance field shader is told about one run of glyphs, besides where they go:
/// its uniforms (`distance_field.frag`).
///
/// A field holds, in its alpha channel, how far each texel is from the glyph's outline:
/// [`DISTANCE_FIELD_EDGE`] on it. The shader is not the textbook one, and
/// [`distance_field_fragment`] is its arithmetic line for line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceFieldStyle {
    /// The distance the glyph is opaque from (`u_outlineDistance`): [`DISTANCE_FIELD_EDGE`] for no
    /// outline, and less for an outline reaching that much further out.
    pub outline_distance: f32,
    /// The colour of the band between `outline_distance` and the glyph's own edge (`u_outlineColor`).
    pub outline_color: Color,
    /// The colour of the shadow (`u_shadowColor`).
    pub shadow_color: Color,
    /// Half the width of the ramp the shadow's edge is smoothed over (`u_shadowSmoothing`).
    pub shadow_smoothing: f32,
    /// How far the shadow is moved, as a share of the texture: right and down for positive values
    /// (`u_shadowOffset`, which the shader subtracts from the texture coordinate).
    pub shadow_offset: (f32, f32),
}

impl DistanceFieldStyle {
    /// What a text that says nothing about its outline or its shadow is drawn with
    /// (`JsonSkin.Text`): no outline, and an outline and a shadow of white at no opacity.
    pub const PLAIN: DistanceFieldStyle = DistanceFieldStyle {
        outline_distance: DISTANCE_FIELD_EDGE,
        outline_color: Color { r: u8::MAX, g: u8::MAX, b: u8::MAX, a: 0 },
        shadow_color: Color { r: u8::MAX, g: u8::MAX, b: u8::MAX, a: 0 },
        shadow_smoothing: 0.0,
        shadow_offset: (0.0, 0.0),
    };
}

/// Everything one quad cut out of a distance field needs beyond the texture itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceFieldParams {
    /// Where the quad lands, in logical screen pixels.
    pub dst: Rect,
    /// Which part of the field to read. The shadow reads beside it, wherever that falls in the
    /// texture.
    pub src: UvRect,
    /// The colour of the glyph itself, alpha included (`v_color`).
    pub tint: Color,
    /// How what the shader writes is combined with the target.
    pub blend: BlendMode,
    pub style: DistanceFieldStyle,
}

impl DistanceFieldParams {
    /// The same quad drawn as an ordinary textured one: the field's texels multiplied by the tint.
    /// It is what a backend with no distance field path falls back to.
    pub fn as_plain_quad(&self) -> QuadParams {
        QuadParams { src: self.src, tint: self.tint, blend: self.blend, filter: TextureFilter::Linear, ..QuadParams::new(self.dst) }
    }
}

/// Horizontal share of the destination each skin `center` anchor sits at, `SkinObject.java:80-81`.
const SKIN_CENTER_X: [f32; 10] = [0.5, 0.0, 0.5, 1.0, 0.0, 0.5, 1.0, 0.0, 0.5, 1.0];

/// Vertical share of the destination each skin `center` anchor sits at, measured from the bottom
/// because the reference space is y-up, `SkinObject.java:80-81`.
const SKIN_CENTER_Y: [f32; 10] = [0.5, 0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0];

/// The skin `center` anchor 0..9 as a pixel offset inside a `w` x `h` destination, y downwards.
///
/// The reference indexes its anchor tables directly, so a value outside 0..9 throws there; this
/// clamps to 0 (the middle) instead, which keeps one mistyped destination from killing a whole
/// skin.
pub fn skin_center_offset(center: i32, w: f32, h: f32) -> (f32, f32) {
    let i = if (0..SKIN_CENTER_X.len() as i32).contains(&center) { center as usize } else { 0 };
    (SKIN_CENTER_X[i] * w, (1.0 - SKIN_CENTER_Y[i]) * h)
}

/// The filter a background image is drawn with: point sampling only when it lands at exactly its
/// own pixel size, and linear whenever it is resized.
///
/// A background is the one quad whose size is decided by the window and the layout rather than by
/// the image, and a chart's frames or a song's cover are routinely a good deal larger than the
/// rectangle they land in. Point sampling a shrink like that turns an animated background into a
/// shimmer, so both background paths -- the built-in layout's slot and a document's own `bga`
/// object -- share this one rule.
pub fn background_filter(dst: Rect, source: (u32, u32)) -> TextureFilter {
    let (width, height) = source;
    if dst.w == width as f32 && dst.h == height as f32 { TextureFilter::Nearest } else { TextureFilter::Linear }
}

/// Backend-agnostic 2D draw surface. The wgpu backend and the CPU reference backend
/// both implement this, so the playfield composer is GPU-independent.
///
/// Draw order is z-order: a backend may merge adjacent draws into one call but must never
/// reorder them.
pub trait Renderer {
    fn size(&self) -> (u32, u32);

    /// Start a frame: paint the whole surface `color`, whatever clip is in force, and leave the
    /// clip stack empty.
    ///
    /// Both halves are part of the contract. A clip never scissors the clear, because a frame
    /// begins by wiping everything; and a frame begins unclipped, so a clip left open by the frame
    /// before it cannot silently narrow this one. Anything already submitted this frame is
    /// discarded.
    fn clear(&mut self, color: Color);

    fn fill_rect(&mut self, rect: Rect, color: Color);

    /// How many pixels of the target at the bottom of this renderer one of its own units spans,
    /// per axis.
    ///
    /// A backend draws on its own pixels and answers one, which is the default. An adapter that
    /// multiplies coordinates on the way down answers its factor times the one underneath, so the
    /// text engine can rasterize glyphs at the size they will really cover instead of at this
    /// renderer's size and having them blown up afterwards. An adapter that would rather keep text
    /// drawn in its own units -- and so keep every pixel it has always produced -- leaves the
    /// default, which is always a correct answer: text is then drawn through
    /// [`Renderer::fill_rect`] like everything else.
    fn device_scale(&self) -> (f32, f32) {
        (1.0, 1.0)
    }

    /// Fill `rect`, given in the pixels of the target at the bottom of this renderer rather than in
    /// this renderer's own units: no adapter on the way multiplies it, so a rectangle on whole
    /// target pixels stays on them instead of picking up a rounding error that a backend's edge
    /// rule could turn into a one pixel seam. An adapter that moves its origin still moves the
    /// rectangle, by that move measured in target pixels.
    ///
    /// The default divides by [`Renderer::device_scale`] and fills in this renderer's units, which
    /// is exactly [`Renderer::fill_rect`] when the scale is one.
    fn fill_rect_device(&mut self, rect: Rect, color: Color) {
        let (sx, sy) = self.device_scale();
        self.fill_rect(Rect::new(rect.x / sx, rect.y / sy, rect.w / sx, rect.h / sy), color);
    }

    /// Whose glyph page shaped text is drawn from on this renderer, or `None` when it is drawn as
    /// runs of lit pixels through [`Renderer::fill_rect`], which is the default and what a renderer
    /// that ends in pixels of its own wants.
    ///
    /// A backend that records a frame and hands it to a graphics adapter answers a number no other
    /// backend of the process answers. The text engine then packs each glyph into a texture page it
    /// keeps on that backend and draws a line as one quad a glyph, where the runs of a screen of
    /// text are tens of thousands of quads a frame. The number is what the engine keeps the page's
    /// handle under, since a handle from one backend means nothing to another. An adapter hands on
    /// the answer of the renderer underneath, or leaves the default and has its text drawn as runs.
    fn glyph_page_owner(&self) -> Option<u64> {
        None
    }

    /// Take ownership of `width` x `height` RGBA8 pixels (not premultiplied) under `key`.
    ///
    /// Registering a `key` that is already known replaces its pixels and returns the handle it
    /// already had, which is how a per-frame image such as a video background is refreshed.
    ///
    /// A buffer that does not hold exactly `width * height * 4` bytes is still accepted: a short
    /// one is padded with transparent black and a long one is truncated. That is deliberate -- a
    /// frame that arrives half decoded draws dark rather than killing the process -- so a caller
    /// that cares about the length checks it before registering, because the handle that comes back
    /// says nothing about it.
    ///
    /// An image with an edge longer than [`Renderer::max_texture_size`] is refused: the handle that
    /// comes back names no texture, so [`Renderer::texture_size`] answers `None` for it and every
    /// draw from it is skipped.
    fn register_texture(&mut self, key: &str, rgba: &[u8], width: u32, height: u32) -> TextureId;

    /// Write `region` of a texture this backend already holds again, from the same region of
    /// `rgba`, which is the whole texture's pixels laid out as [`Renderer::register_texture`] takes
    /// them. The rest of the texture keeps what it held.
    ///
    /// This is how an image that changes a little at a time -- a column of a graph -- is kept up to
    /// date without handing the backend every pixel of it again. Answers whether the region was
    /// written. A backend that cannot write part of a texture answers `false`, which is what this
    /// does by default, and so does any backend for a handle that names no texture, a region that is
    /// empty or does not lie inside the texture, or pixels that are not exactly the texture's size;
    /// a caller that is told `false` registers the whole image again.
    fn update_texture(&mut self, tex: TextureId, rgba: &[u8], region: TexelRect) -> bool {
        let _ = (tex, rgba, region);
        false
    }

    /// Drop a texture. An unknown or already released handle is ignored.
    fn release_texture(&mut self, tex: TextureId);

    fn texture_size(&self, tex: TextureId) -> Option<(u32, u32)>;

    fn draw_textured_quad(&mut self, tex: TextureId, params: QuadParams);

    /// [`Renderer::draw_textured_quad`] with the destination, and the centre it turns about, given
    /// in the pixels of the target at the bottom of this renderer, as [`Renderer::fill_rect_device`]
    /// takes a rectangle: the quad of a glyph lands texel on pixel instead of picking up the
    /// rounding of an adapter on the way.
    ///
    /// The default divides by [`Renderer::device_scale`] and draws in this renderer's units, which
    /// is exactly [`Renderer::draw_textured_quad`] when the scale is one.
    fn draw_textured_quad_device(&mut self, tex: TextureId, params: QuadParams) {
        let (sx, sy) = self.device_scale();
        let dst = Rect::new(params.dst.x / sx, params.dst.y / sy, params.dst.w / sx, params.dst.h / sy);
        let center = (params.center.0 / sx, params.center.1 / sy);
        self.draw_textured_quad(tex, QuadParams { dst, center, ..params });
    }

    /// Draw a quad cut out of a distance field, the way the reference's distance field shader does
    /// ([`distance_field_fragment`]). The field is always read bilinearly and the quad is never
    /// turned.
    ///
    /// A backend that draws distance fields overrides this. One that does not -- a wrapper has to
    /// hand the call on, and only a renderer that ends in pixels can do the arithmetic -- draws the
    /// field's texels as an ordinary quad, which puts ink where the glyph is and nothing more.
    fn draw_distance_field_quad(&mut self, tex: TextureId, params: DistanceFieldParams) {
        self.draw_textured_quad(tex, params.as_plain_quad());
    }

    /// Restrict drawing to `rect`, in logical screen pixels. Nested pushes intersect, so an empty
    /// intersection discards every draw until the matching [`Renderer::pop_clip`].
    fn push_clip(&mut self, rect: Rect);

    /// Undo the innermost [`Renderer::push_clip`]. Popping an empty stack is ignored.
    fn pop_clip(&mut self);

    /// The longest edge, in pixels, of a texture this backend can hold.
    ///
    /// A backend with no ceiling of its own -- the CPU canvas keeps pixels in ordinary memory --
    /// answers [`UNLIMITED_TEXTURE_SIZE`]. One that has a ceiling refuses an image past it in
    /// [`Renderer::register_texture`], so a caller that would rather skip or shrink such an image
    /// than have it silently not draw asks here first.
    fn max_texture_size(&self) -> u32 {
        UNLIMITED_TEXTURE_SIZE
    }
}

/// What [`Renderer::max_texture_size`] answers on a backend that can hold a texture of any size.
pub const UNLIMITED_TEXTURE_SIZE: u32 = u32::MAX;

/// How much one unit of a `from`-sized space measures in a `to`-sized one, per axis.
///
/// The two axes are independent, so a target that is not the shape of the space drawn on it
/// stretches rather than letterboxes; keeping the shape is the target's business. A space with no
/// extent is treated as one pixel wide rather than dividing by zero.
pub fn scale_between(from: (u32, u32), to: (u32, u32)) -> (f32, f32) {
    (to.0 as f32 / from.0.max(1) as f32, to.1 as f32 / from.1.max(1) as f32)
}

/// `rect` with its position and extent multiplied by a per-axis `scale`.
pub fn scale_rect(rect: Rect, scale: (f32, f32)) -> Rect {
    Rect::new(rect.x * scale.0, rect.y * scale.1, rect.w * scale.0, rect.h * scale.1)
}

/// A [`Renderer`] that is drawn on in one coordinate space and draws into another.
///
/// The built-in screens and the system overlays are laid out for a fixed 1280x720 screen, while the
/// target they end up on is as large as the window is. This adapter is what sits between the two:
/// it reports the fixed size, takes rectangles in that space, and hands them to the renderer
/// underneath multiplied out to its size. A skin screen skips it and draws on the target's own
/// pixels, so both kinds of drawing can share one frame.
///
/// Where the two sizes agree every coordinate is multiplied by exactly one, so what comes out is
/// bit for bit what would have been drawn without the adapter.
///
/// It reports its factor through [`Renderer::device_scale`] and hands
/// [`Renderer::fill_rect_device`] down untouched, so the text drawn through it is rasterized at the
/// target's own resolution rather than at the fixed space's and then enlarged.
///
/// Textures are not a matter of coordinates and pass straight through. A rotated quad keeps its
/// angle and has its destination and rotation centre scaled, which is exact when both axes scale
/// alike and turns a rectangle of the stretched size, rather than shearing it, when they do not.
pub struct ScaledRenderer<'a, R: Renderer> {
    inner: &'a mut R,
    size: (u32, u32),
    scale: (f32, f32),
}

impl<'a, R: Renderer> ScaledRenderer<'a, R> {
    /// Draw on `inner` as though it were `size` pixels across.
    pub fn new(inner: &'a mut R, size: (u32, u32)) -> Self {
        let scale = scale_between(size, inner.size());
        ScaledRenderer { inner, size, scale }
    }

    /// How much one unit of the space drawn on measures on the renderer underneath, per axis.
    pub fn scale(&self) -> (f32, f32) {
        self.scale
    }
}

impl<R: Renderer> Renderer for ScaledRenderer<'_, R> {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn clear(&mut self, color: Color) {
        self.inner.clear(color);
    }

    fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.inner.fill_rect(scale_rect(rect, self.scale), color);
    }

    fn device_scale(&self) -> (f32, f32) {
        let (sx, sy) = self.inner.device_scale();
        (sx * self.scale.0, sy * self.scale.1)
    }

    fn fill_rect_device(&mut self, rect: Rect, color: Color) {
        self.inner.fill_rect_device(rect, color);
    }

    fn glyph_page_owner(&self) -> Option<u64> {
        self.inner.glyph_page_owner()
    }

    fn register_texture(&mut self, key: &str, rgba: &[u8], width: u32, height: u32) -> TextureId {
        self.inner.register_texture(key, rgba, width, height)
    }

    fn update_texture(&mut self, tex: TextureId, rgba: &[u8], region: TexelRect) -> bool {
        self.inner.update_texture(tex, rgba, region)
    }

    fn release_texture(&mut self, tex: TextureId) {
        self.inner.release_texture(tex);
    }

    fn texture_size(&self, tex: TextureId) -> Option<(u32, u32)> {
        self.inner.texture_size(tex)
    }

    fn draw_textured_quad(&mut self, tex: TextureId, params: QuadParams) {
        let center = (params.center.0 * self.scale.0, params.center.1 * self.scale.1);
        self.inner.draw_textured_quad(tex, QuadParams { dst: scale_rect(params.dst, self.scale), center, ..params });
    }

    fn draw_textured_quad_device(&mut self, tex: TextureId, params: QuadParams) {
        self.inner.draw_textured_quad_device(tex, params);
    }

    fn draw_distance_field_quad(&mut self, tex: TextureId, params: DistanceFieldParams) {
        self.inner.draw_distance_field_quad(tex, DistanceFieldParams { dst: scale_rect(params.dst, self.scale), ..params });
    }

    fn push_clip(&mut self, rect: Rect) {
        self.inner.push_clip(scale_rect(rect, self.scale));
    }

    fn pop_clip(&mut self) {
        self.inner.pop_clip();
    }

    fn max_texture_size(&self) -> u32 {
        self.inner.max_texture_size()
    }
}

#[cfg(test)]
mod scaled_tests {
    use super::*;

    /// The fixed space the adapter is drawn on in these tests.
    const SPACE: (u32, u32) = (64, 36);

    /// How many times larger than [`SPACE`] the enlarged target is on each axis.
    const ENLARGEMENT: u32 = 3;

    const BACKDROP: Color = Color::rgb(10, 20, 30);
    const INK: Color = Color::rgb(200, 100, 50);

    /// Edge of the checker texture the quad tests sample.
    const CHECKER: u32 = 4;

    /// A texture with a different colour in every texel, so a quad drawn from the wrong place or at
    /// the wrong size cannot come out looking right.
    fn checker() -> Vec<u8> {
        (0..CHECKER * CHECKER).flat_map(|i| [(i * 16) as u8, 255 - (i * 16) as u8, (i * 5) as u8, 255]).collect()
    }

    /// A little of everything a screen draws: a wash, a translucent rectangle, a clipped one, and
    /// a textured quad.
    fn paint<R: Renderer>(r: &mut R) {
        r.clear(BACKDROP);
        r.fill_rect(Rect::new(4.0, 6.0, 20.0, 10.0), INK);
        r.fill_rect(Rect::new(10.0, 10.0, 30.0, 12.0), Color { a: 128, ..Color::WHITE });
        r.push_clip(Rect::new(40.0, 4.0, 8.0, 8.0));
        r.fill_rect(Rect::new(36.0, 0.0, 20.0, 20.0), Color::GREEN);
        r.pop_clip();
        let tex = r.register_texture("scaled.checker", &checker(), CHECKER, CHECKER);
        r.draw_textured_quad(tex, QuadParams::new(Rect::new(44.0, 20.0, 8.0, 8.0)));
    }

    /// The property the built-in screens depend on: drawn through the adapter onto a target of the
    /// adapter's own size, a frame is the frame it always was.
    #[test]
    fn a_target_of_the_same_size_is_drawn_bit_for_bit() {
        let mut direct = CpuCanvas::new(SPACE.0, SPACE.1);
        paint(&mut direct);

        let mut target = CpuCanvas::new(SPACE.0, SPACE.1);
        let mut scaled = ScaledRenderer::new(&mut target, SPACE);
        assert_eq!(scaled.scale(), (1.0, 1.0));
        paint(&mut scaled);

        assert_eq!(direct.pixels(), target.pixels());
    }

    /// On a larger target every pixel of the fixed space becomes a block of the same colour, so the
    /// screen keeps its place and its size instead of shrinking into a corner.
    #[test]
    fn a_larger_target_shows_the_same_frame_enlarged() {
        let mut small = CpuCanvas::new(SPACE.0, SPACE.1);
        paint(&mut small);

        let mut large = CpuCanvas::new(SPACE.0 * ENLARGEMENT, SPACE.1 * ENLARGEMENT);
        let mut scaled = ScaledRenderer::new(&mut large, SPACE);
        assert_eq!(scaled.size(), SPACE, "the screen is still laid out for the fixed space");
        paint(&mut scaled);

        for y in 0..SPACE.1 * ENLARGEMENT {
            for x in 0..SPACE.0 * ENLARGEMENT {
                assert_eq!(large.pixel_at(x, y), small.pixel_at(x / ENLARGEMENT, y / ENLARGEMENT), "pixel ({x}, {y})");
            }
        }
    }

    /// A window that is not the shape of the fixed space stretches each axis on its own, which is
    /// what the surface did before the adapter existed.
    #[test]
    fn each_axis_scales_on_its_own() {
        let mut target = CpuCanvas::new(SPACE.0 * 2, SPACE.1);
        let mut scaled = ScaledRenderer::new(&mut target, SPACE);
        assert_eq!(scaled.scale(), (2.0, 1.0));
        scaled.clear(BACKDROP);
        scaled.fill_rect(Rect::new(4.0, 6.0, 20.0, 10.0), INK);

        assert_eq!(target.pixel_at(8, 6), INK, "the left edge moved out twice as far");
        assert_eq!(target.pixel_at(47, 15), INK, "and the rectangle is twice as wide but no taller");
        assert_eq!(target.pixel_at(48, 15), BACKDROP);
        assert_eq!(target.pixel_at(8, 16), BACKDROP);
    }

    /// A rotation centre is a position inside the destination, so it has to grow with it or the
    /// quad would turn about the wrong point.
    #[test]
    fn a_rotated_quad_turns_about_the_same_point_of_the_enlarged_destination() {
        let mut small = CpuCanvas::new(SPACE.0, SPACE.1);
        let mut large = CpuCanvas::new(SPACE.0 * ENLARGEMENT, SPACE.1 * ENLARGEMENT);
        let turned = QuadParams { angle_deg: 90.0, center: (4.0, 4.0), ..QuadParams::new(Rect::new(20.0, 12.0, 8.0, 8.0)) };

        small.clear(BACKDROP);
        let tex = small.register_texture("scaled.checker", &checker(), CHECKER, CHECKER);
        small.draw_textured_quad(tex, turned);

        let mut scaled = ScaledRenderer::new(&mut large, SPACE);
        scaled.clear(BACKDROP);
        let tex = scaled.register_texture("scaled.checker", &checker(), CHECKER, CHECKER);
        scaled.draw_textured_quad(tex, turned);

        for (x, y) in [(21, 13), (26, 13), (21, 18), (26, 18)] {
            let middle = ENLARGEMENT / 2;
            assert_eq!(large.pixel_at(x * ENLARGEMENT + middle, y * ENLARGEMENT + middle), small.pixel_at(x, y), "the quarter of the quad at ({x}, {y})");
        }
    }

    #[test]
    fn textures_and_their_limit_pass_straight_through() {
        let mut target = CpuCanvas::new(SPACE.0 * ENLARGEMENT, SPACE.1 * ENLARGEMENT);
        let mut scaled = ScaledRenderer::new(&mut target, SPACE);
        let tex = scaled.register_texture("scaled.checker", &checker(), CHECKER, CHECKER);
        assert_eq!(scaled.texture_size(tex), Some((CHECKER, CHECKER)), "a texture is as large as its pixels, whatever it is drawn on");
        assert_eq!(scaled.max_texture_size(), UNLIMITED_TEXTURE_SIZE, "the CPU canvas underneath has no ceiling");
        scaled.release_texture(tex);
        assert_eq!(scaled.texture_size(tex), None);
        assert_eq!(target.live_texture_count(), 0);
    }

    #[test]
    fn a_space_with_no_extent_scales_without_dividing_by_zero() {
        let (sx, sy) = scale_between((0, 0), (1280, 720));
        assert!(sx.is_finite() && sy.is_finite());
    }
}
