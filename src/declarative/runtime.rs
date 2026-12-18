use super::document::{parse_color, FontSlant};
#[cfg(feature = "rust-ui")]
#[cfg(feature = "rust-ui")]
use super::KeyPress;
use super::{
    effects::{Effects, Shadow, VisualStyle},
    motion::{Motion, ResolvedShadow, Visual},
};
use super::{
    Align, Bindings, Document, DocumentError, Event, Handlers, Kind, Node, Rounding, Tone, Value,
};
#[cfg(feature = "rust-ui")]
use super::{InputKeyEvent, InputModifiers, InputSource, Pointer, PointerActivation, PointerPhase};
use crate::graphics::{BackgroundImage, Canvas, Clip, ClipRegion, MaskMode, VectorPath};
use crate::{Button, ButtonColors, Painter, Panel, Rect, SurfaceStyle, Theme, UiTheme, Viewport};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

#[cfg(feature = "rust-ui")]
pub(super) mod accessibility;
#[cfg(feature = "rust-ui")]
pub(super) mod code_view;
#[cfg(feature = "rust-ui")]
mod drops;
#[cfg(feature = "rust-ui")]
pub(super) mod editing;
#[cfg(feature = "rust-ui")]
mod hover;
#[cfg(feature = "rust-ui")]
mod overlays;
#[cfg(feature = "rust-ui")]
mod selection;
#[cfg(feature = "rust-ui")]
mod text_motion;
mod transforms;
#[cfg(feature = "rust-ui")]
pub(super) mod value_controls;
/// Physical-pixel typography resolved from inherited document styles.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub family: String,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    /// Extra space after each character, as a fraction of the font size.
    pub tracking: f32,
    /// Equal-width digits (OpenType `tnum`).
    pub tabular_figures: bool,
    pub align: super::extras::TextAlign,
    /// Line height as a multiple of the font size; 0 keeps the default 1.2.
    pub line_height: f32,
    /// Cut to this many lines with an ellipsis; 0 = unlimited.
    pub max_lines: u16,
    /// Keep on one line (overflow is clipped, or ellipsised with `max_lines`).
    pub no_wrap: bool,
    pub underline: bool,
    pub strikethrough: bool,
    /// Rich text: styled byte ranges of the string, sorted and disjoint.
    /// Empty for plain text.
    pub runs: Vec<TextRun>,
}
/// One styled byte range of a rich text string. Unset fields inherit the
/// text's own style. Colours are resolved when painting, not for layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextRun {
    pub start: usize,
    pub end: usize,
    pub family: Option<String>,
    pub weight: Option<u16>,
    pub italic: Option<bool>,
    /// Font size relative to the text; line spacing is unchanged.
    pub scale: Option<f32>,
    pub color: Option<[f32; 4]>,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self {
            family: "system".into(),
            size: 14.,
            weight: 400,
            italic: false,
            tracking: 0.,
            tabular_figures: false,
            align: super::extras::TextAlign::Start,
            line_height: 0.,
            max_lines: 0,
            no_wrap: false,
            underline: false,
            strikethrough: false,
            runs: Vec::new(),
        }
    }
}
/// New runtime text service. Legacy Painter estimates remain unchanged.
pub trait TextMetrics {
    /// Physical-pixel size, including wrapping at max_width and 1.2-em line height.
    fn measure(&mut self, text: &str, size: f32, max_width: f32) -> [f32; 2];
    /// Caret advances at valid UTF-8 byte offsets on one unwrapped line.
    /// Shaping adapters can override with cluster positions; legacy adapters use
    /// their own shared text measurement, never character-count pixel estimates.
    fn line_advances(&mut self, text: &str, style: &TextStyle, byte_offsets: &[usize]) -> Vec<f32> {
        byte_offsets
            .iter()
            .map(|at| self.measure_styled(text.get(..*at).unwrap_or(""), style, 1_000_000.)[0])
            .collect()
    }
    /// Existing adapters remain valid; styled adapters override this for typography.
    fn measure_styled(&mut self, text: &str, style: &TextStyle, max_width: f32) -> [f32; 2] {
        self.measure(text, style.size, max_width)
    }
    /// Rectangles covering a byte range of laid-out text, one per line, as
    /// (x, line top, width, line height, baseline y). Used for rich text
    /// backgrounds, decorations and link targets. Adapters without layout
    /// access return none.
    /// The byte offset in `text`, laid out in `bounds`, nearest to `point`
    /// (for selecting text). Adapters without layout access return none.
    fn text_offset_at(
        &mut self,
        _text: &str,
        _bounds: [f32; 4],
        _style: &TextStyle,
        _point: [f32; 2],
    ) -> Option<usize> {
        None
    }
    fn text_range_rects(
        &mut self,
        _text: &str,
        _bounds: [f32; 4],
        _style: &TextStyle,
        _range: std::ops::Range<usize>,
    ) -> Vec<[f32; 5]> {
        vec![]
    }
}
/// A gradient and its stops resolved to colours, for painting a canvas path.
pub type ResolvedGradient<'a> = (&'a super::extras::Gradient, &'a [(f32, [f32; 4])]);
/// Paint adapters for the new runtime provide the same measurement and draw rules.
pub trait DocumentPainter: Painter + TextMetrics {
    fn ui_text(
        &mut self,
        out: &mut Vec<Self::Glyph>,
        text: &str,
        bounds: [f32; 4],
        size: f32,
        color: [f32; 4],
    );
    /// Transform a complete subtree in physical coordinates. Legacy adapters
    /// retain their original drawing; rendering adapters override this hook.
    fn ui_transform_batches(
        &mut self,
        batches: Vec<PaintBatch<Self::Shape, Self::Glyph>>,
        _matrix: crate::motion::Affine2D,
        _ancestor_clip: Rect,
    ) -> Vec<PaintBatch<Self::Shape, Self::Glyph>> {
        batches
    }
    /// Whether `ui_transform_batches` preserves affine/subpixel subtree poses.
    /// Opting in routes decorative floating motion through that hook instead
    /// of changing glyph origins. Legacy adapters keep their existing motion.
    fn ui_supports_transforms(&self) -> bool {
        false
    }
    /// Optional subtree group-compositing hooks. Legacy adapters ignore opacity;
    /// adapters supporting effects override both hooks.
    fn ui_layer_begin(&mut self, _out: &mut Vec<Self::Shape>, _opacity: f32) {}
    fn ui_layer_end(&mut self, _out: &mut Vec<Self::Shape>) {}
    /// Legacy adapters retain ordinary group opacity when blending is unavailable.
    fn ui_blend_begin(
        &mut self,
        out: &mut Vec<Self::Shape>,
        opacity: f32,
        _mode: crate::graphics::BlendMode,
    ) {
        self.ui_layer_begin(out, opacity);
    }
    /// Optional surface capabilities; old adapters remain source compatible.
    fn ui_clip_begin(&mut self, _out: &mut Vec<Self::Shape>, _clip: ClipRegion) {}
    fn ui_clip_end(&mut self, _out: &mut Vec<Self::Shape>) {}
    /// Masks (`Container::mask`): inside a layer opened for the masked
    /// container, the shapes between `ui_mask_begin` and `ui_mask_end` are
    /// the mask, applied to what the layer drew before them. Adapters
    /// without masks ignore both, and the mask then paints like content.
    fn ui_mask_begin(&mut self, _out: &mut Vec<Self::Shape>, _mode: MaskMode) {}
    fn ui_mask_end(&mut self, _out: &mut Vec<Self::Shape>) {}
    fn ui_image(
        &mut self,
        _out: &mut Vec<Self::Shape>,
        _bounds: [f32; 4],
        _image: &BackgroundImage,
        _scale: f32,
    ) {
    }
    fn ui_path(
        &mut self,
        _out: &mut Vec<Self::Shape>,
        _path: &VectorPath,
        _color: [f32; 4],
        _stroke: Option<f32>,
    ) {
    }
    /// A canvas path with gradient paint (resolved stops, laid over the
    /// path's bounds) and/or a stroke with caps, joins and dashes, in
    /// physical pixels. The default paints it as a plain path in the first
    /// stop's colour, for adapters without these.
    fn ui_styled_path(
        &mut self,
        out: &mut Vec<Self::Shape>,
        path: &VectorPath,
        color: [f32; 4],
        stroke: Option<&crate::graphics::StrokeStyle>,
        gradient: Option<ResolvedGradient<'_>>,
    ) {
        let color = gradient
            .and_then(|(_, stops)| stops.first().map(|s| s.1))
            .unwrap_or(color);
        self.ui_path(out, path, color, stroke.map(|s| s.width));
    }

    /// A gradient-filled rounded rectangle with resolved stop colours. The
    /// default fills with the first stop for adapters without gradients.
    fn ui_gradient(
        &mut self,
        out: &mut Vec<Self::Shape>,
        bounds: [f32; 4],
        radii: [f32; 4],
        _gradient: &super::extras::Gradient,
        stops: &[(f32, [f32; 4])],
    ) {
        if let Some((_, first)) = stops.first() {
            self.card_corners(out, bounds, radii, *first);
        }
    }
    /// Laid-out lines of `text` in `bounds` as (x, baseline y, width), for
    /// underline and strikethrough. Adapters without layout access return none.
    fn ui_text_lines(
        &mut self,
        _text: &str,
        _bounds: [f32; 4],
        _style: &TextStyle,
    ) -> Vec<[f32; 3]> {
        vec![]
    }
    /// Must use the same style/font fallback rules as measure_styled.
    fn ui_text_styled(
        &mut self,
        out: &mut Vec<Self::Glyph>,
        text: &str,
        bounds: [f32; 4],
        style: &TextStyle,
        color: [f32; 4],
    ) {
        self.ui_text(out, text, bounds, style.size, color);
    }
}
/// A batch keeps shapes/text together in tree paint order and shares the hit clip.
#[derive(Clone, PartialEq)]
pub struct PaintBatch<S, G> {
    pub clip: Rect,
    pub shapes: Vec<S>,
    pub glyphs: Vec<G>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub disabled: bool,
}
/// Separate visual press-state changes from actual callback dispatch.
/// Native view bodies only recompose when `activated` is true.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputOutcome {
    pub changed: bool,
    pub activated: bool,
}
/// Navigation within a Rust tab/segmented group containing the focused control.
/// Other controls ignore these keys. Disabled/unlaid-out options are skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKey {
    Previous,
    Next,
    First,
    Last,
}
fn selection_group<'a>(node: &'a Node, focused: &str) -> Option<&'a Node> {
    if node.selection_group && node.children.iter().any(|child| child.id == focused) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| selection_group(child, focused))
}
#[derive(Clone, Debug)]
pub struct LayoutBox {
    pub id: String,
    pub kind: Kind,
    pub bounds: Rect,
    pub clip: Rect,
    pub enabled: bool,
    /// Host-owned checked value; activation emits the proposed next value.
    pub checked: bool,
    pub text_style: TextStyle,
    style: ResolvedStyle,
    pub(crate) text: String,
    pub(crate) action: Option<String>,
    pub(crate) tab_stop: bool,
    pub(crate) roving: Option<super::document::RovingNavigation>,
    hover_link: Option<String>,
    pub(crate) editor: Option<super::document::EditorOptions>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_text_changed: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_submit: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_cancel: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_selection: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_key: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_activate_input: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_input_key: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_key_press: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_pointer: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_width: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_height: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_drag: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_drag_start: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_drag_from: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_drag_end: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_hover: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_focus_within: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) on_escape: Option<String>,
    pub(crate) slider: Option<super::document::SliderProps>,
    pub(crate) tone: Tone,
    pub(crate) primary: bool,
    /// Horizontal label placement for buttons (fractions 0..1); centred if None.
    pub(crate) label_flow: Option<super::Flow>,
    pub(crate) disclosure: Option<bool>,
    #[cfg(feature = "rust-ui")]
    pub(crate) accessible_label: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_role: Option<super::AccessRole>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_selected: Option<bool>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_expanded: Option<bool>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_actions: Vec<super::AccessAction>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_hidden: bool,
    #[cfg(feature = "rust-ui")]
    pub(crate) keeps_keyboard: bool,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_level: Option<usize>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_position: Option<usize>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_set_size: Option<usize>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_parent: Option<String>,
    #[cfg(feature = "rust-ui")]
    pub(crate) access_table: Option<super::AccessTableInfo>,
    pub(crate) effects: Effects,
    pub(crate) depth: usize,
    ancestor_clip: Rect,
    effect_clip: Rect,
    clip_regions: Vec<ClipRegion>,
    content_clip: Option<ClipRegion>,
    image: Option<BackgroundImage>,
    canvas: Arc<Canvas>,
    transform_suppressed: bool,
    #[cfg(feature = "rust-ui")]
    pub(super) text_paint: Option<super::motion_text::TextPaint>,
    pub(crate) frames: Option<crate::graphics::CanvasFrames>,
    pub(crate) live: Option<crate::graphics::CanvasLive>,
    pub(crate) embed: Option<super::embed::Embed>,
    pub scroll_max: [f32; 2],
    pub scroll_offset: [f32; 2],
    pub scroll: Option<super::Scroll>,
    pub scrollbars: super::Scrollbars,
    pub(super) layout_visible: bool,
    #[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
    pub(crate) split: Option<super::document::SplitProps>,
    pub(crate) split_handle: Option<String>,
    #[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
    pub(crate) virtual_list: Option<super::document::VirtualListProps>,
    #[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
    pub(crate) progress: Option<super::document::ProgressProps>,
    pub(crate) detached_visual: Option<Visual>,
    pub(crate) detached_mount: f32,
    pub(crate) detached_offset: [f32; 2],
    pub(crate) departing: bool,
    pub(crate) detached_state: Option<ButtonState>,
    /// Paint-only extras: cursor, translation, border sides/style, gradient.
    pub(crate) ext: BoxExtras,
}
/// Which way a followed scroll view has been moving: things that hide with
/// it slide away after a short run toward its end, and return after a
/// shorter run back, or at either end.
#[derive(Clone, Copy, Debug, Default)]
struct ScrollTrend {
    /// Where the current run began, and its direction (+1 toward the end).
    turn: f32,
    direction: f32,
    hidden: bool,
}
impl ScrollTrend {
    const HIDE_AFTER: f32 = 24.;
    const SHOW_AFTER: f32 = 12.;
    const EDGE: f32 = 8.;
    /// Returns true when hidden changed.
    fn note(&mut self, before: f32, after: f32, max: f32) -> bool {
        let was = self.hidden;
        let direction = (after - before).signum();
        if direction != 0. && direction != self.direction {
            self.direction = direction;
            self.turn = before;
        }
        let run = (after - self.turn).abs();
        if after <= Self::EDGE || after >= max - Self::EDGE {
            self.hidden = false;
        } else if self.direction > 0. && run >= Self::HIDE_AFTER {
            self.hidden = true;
        } else if self.direction < 0. && run >= Self::SHOW_AFTER {
            self.hidden = false;
        }
        was != self.hidden
    }
}
#[derive(Clone, Debug, Default)]
pub(crate) struct BoxExtras {
    pub cursor: Option<super::extras::Cursor>,
    pub offset: [f32; 2],
    pub border_sides: Option<super::extras::Sides>,
    pub border_style: super::extras::BorderStyle,
    pub gradient: Option<super::extras::Gradient>,
    /// Ambient pulse opacity for this frame (multiplies the visual opacity).
    pub pulse: Option<f32>,
    pub label_inset: Option<f32>,
    /// See `NodeExtras::hides_with`.
    pub hides_with: Option<String>,
    /// See `NodeExtras::paint_when_moved`.
    pub paint_when_moved: Option<String>,
    /// This box is its parent's mask; `masked`: this box has a mask child.
    pub mask: Option<MaskMode>,
    pub masked: bool,
    /// Split dividers: painted only on hover/drag/focus (Rust UI builds).
    #[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
    pub reveal_handle: bool,
    /// Rich text spans (colours, backgrounds, decorations) for painting.
    pub spans: Vec<super::extras::TextSpan>,
    /// Rich text: handler for clicked links, and each link run's line
    /// rectangles relative to the box origin (span index, [x, y, w, h]).
    pub on_link: Option<String>,
    pub links: Vec<(usize, [f32; 4])>,
    /// Code views: what to draw and how to report input.
    #[cfg(feature = "rust-ui")]
    pub code: Option<std::sync::Arc<code_view::CodeViewProps>>,
}
#[derive(Clone)]
struct ScrollbarCapture {
    id: String,
    axis: usize,
    grab: f32,
}
struct ScrollbarGeometry {
    track: [f32; 4],
    thumb: [f32; 4],
    start: f32,
    length: f32,
    travel: f32,
}
fn scrollbar_geometry(b: &LayoutBox, s: f32, axis: usize) -> Option<ScrollbarGeometry> {
    if b.scrollbars == super::Scrollbars::Hidden || b.scroll_max[axis] <= 0. {
        return None;
    }
    let [x, y, w, h] = b.bounds.bounds();
    let viewport = if axis == 0 { w } else { h };
    let track = (viewport - 12. * s).max(0.);
    let length = (track * viewport / (viewport + b.scroll_max[axis] * s))
        .max(16. * s)
        .min(track);
    let travel = track - length;
    if travel <= 0. {
        return None;
    }
    let start = if axis == 0 { x + 6. * s } else { y + 6. * s };
    let offset = travel * b.scroll_offset[axis] / b.scroll_max[axis];
    let (lane, thumb) = if axis == 0 {
        (
            [x + 6. * s, y + h - 9. * s, track, 8. * s],
            [start + offset, y + h - 6. * s, length, 3. * s],
        )
    } else {
        (
            [x + w - 9. * s, y + 6. * s, 8. * s, track],
            [x + w - 6. * s, start + offset, 3. * s, length],
        )
    };
    Some(ScrollbarGeometry {
        track: lane,
        thumb,
        start,
        length,
        travel,
    })
}
#[cfg(feature = "rust-ui")]
#[derive(Clone)]
struct DragCapture {
    id: String,
    kind: Kind,
    /// The grip's `on_drag`, if it has one.
    action: Option<String>,
    /// The surface's `on_pointer`, if it has one.
    pointer: Option<String>,
    origin: [f32; 2],
    inverse: crate::motion::Affine2D,
    end: Option<String>,
    /// The grip is also tappable (a list row with swipe actions): a press
    /// that doesn't move is a tap, and moving past the slop cancels it.
    tap: bool,
}
/// Logical points a tappable grip moves before the press stops being a tap.
const TAP_SLOP: f32 = 6.;
/// Shared document layout and event state; owns no window or background tasks.
/// How many unmounted scroll views keep their position for a return.
const MAX_PARKED_SCROLL: usize = 64;
/// An unmounted scroll view's offset and host insets.
type ParkedScroll = (Option<[f32; 2]>, Option<[f32; 4]>);
/// Scrolling owned by a platform scroll view, such as UIKit's, for its
/// momentum, bounce and indicators. Offsets are logical points.
#[derive(Default)]
struct HostScroll {
    /// The host scrolls; drawn scrollbars are hidden.
    native: bool,
    /// Distance past either end during a bounce, signed, per scroll view.
    overscroll: BTreeMap<String, [f32; 2]>,
    /// Space before and after the content, as [top, right, bottom, left]:
    /// bars it can scroll under, the home indicator.
    insets: BTreeMap<String, [f32; 4]>,
}
pub struct Runtime {
    document: Document,
    boxes: Vec<LayoutBox>,
    layout_boxes: Vec<LayoutBox>,
    /// The last width reported to each `on_width` element, by id.
    #[cfg(feature = "rust-ui")]
    reported_widths: std::collections::HashMap<String, f32>,
    /// The last height reported to each `on_height` element, by id.
    #[cfg(feature = "rust-ui")]
    reported_heights: std::collections::HashMap<String, f32>,
    /// `on_hover` regions the pointer was last reported inside, by id.
    #[cfg(feature = "rust-ui")]
    hover_regions: BTreeSet<String>,
    /// `on_focus_within` regions focus was last reported inside, by id.
    #[cfg(feature = "rust-ui")]
    focus_regions: BTreeSet<String>,
    scrollbar_capture: Option<ScrollbarCapture>,
    focused: Option<String>,
    roving_focus: BTreeMap<String, String>,
    /// Focus arrived by keyboard (Tab, arrows, shortcuts), not a click.
    focus_visible: bool,
    hovered: Option<String>,
    /// Rich text link under the pointer and the link being pressed:
    /// (text box id, span index).
    hovered_link: Option<(String, usize)>,
    link_capture: Option<(String, usize)>,
    visual_hover: BTreeSet<String>,
    /// Layout-cached paint peers. Pointer moves never compose application state.
    hover_peers: BTreeMap<String, Vec<String>>,
    capture: Option<String>,
    #[cfg(feature = "rust-ui")]
    capture_modifiers: InputModifiers,
    #[cfg(feature = "rust-ui")]
    capture_clicks: u8,
    /// Modifiers and click count of the press being handled, for pointer
    /// surfaces; reset after each press.
    #[cfg(feature = "rust-ui")]
    press_modifiers: InputModifiers,
    #[cfg(feature = "rust-ui")]
    press_clicks: u8,
    /// Modifiers held now, as hosts last reported them.
    #[cfg(feature = "rust-ui")]
    pointer_modifiers: InputModifiers,
    /// The pointer surface being hovered, to tell it when the pointer leaves.
    #[cfg(feature = "rust-ui")]
    hover_surface: Option<String>,
    #[cfg(feature = "rust-ui")]
    last_pointer_activation: Option<(String, Kind, InputModifiers)>,
    #[cfg(feature = "rust-ui")]
    pending_input_focus: Option<String>,
    keyboard: Option<String>,
    scale: f32,
    cache: Option<([f32; 3], Bindings)>,
    last_viewport: Option<[f32; 3]>,
    motion: RefCell<Motion>,
    has_transforms: bool,
    transform_index: transforms::TransformIndex,
    /// The last painted palette also governs input occlusion. Layout stores
    /// token/pair specifications, not their active theme's resolved colours.
    input_theme: RefCell<UiTheme>,
    scroll_offsets: BTreeMap<String, [f32; 2]>,
    /// Scroll views something hides with (`hides_with`), and which way each
    /// last moved.
    scroll_trends: BTreeMap<String, ScrollTrend>,
    /// Scroll offsets and host insets of scroll views no longer mounted,
    /// restored if the same key returns (Back to a page).
    parked_scroll: BTreeMap<String, ParkedScroll>,
    /// Scrolling driven by a platform scroll view (iOS), not by drag input.
    host_scroll: HostScroll,
    /// The host draws switches and sliders as platform controls; Volt keeps
    /// their layout and labels.
    native_controls: bool,
    /// Variable-height lists: measured row heights per list key.
    lazy_heights: BTreeMap<String, LazyHeights>,
    /// Last laid-out vertical extent of end-anchored scroll views.
    scroll_ends: BTreeMap<String, f32>,
    /// Resolved styles depend only on the document, scale and logical width,
    /// so scroll-only layouts reuse them. Cleared when the document changes.
    styles_cache: Option<(([u32; 2], usize), StyleMap)>,
    /// Layout reuse across recompositions: the previous document's measured
    /// sizes and styles (keyed by its node addresses), its style key and
    /// bindings, and new→old addresses of nodes unchanged since then.
    reuse: Reuse,
    /// Last applied `scroll_to` request per scroll view.
    scroll_requests: BTreeMap<String, u32>,
    /// Last applied `scroll_to_end` request per end-anchored scroll view.
    end_requests: BTreeMap<String, u32>,
    /// End-anchored views last reported away from their end.
    ends_away: BTreeSet<String>,
    #[cfg(feature = "rust-ui")]
    editors: RefCell<BTreeMap<String, editing::EditorState>>,
    #[cfg(feature = "rust-ui")]
    ime_target: Option<String>,
    #[cfg(feature = "rust-ui")]
    ime_cancelled: bool,
    #[cfg(feature = "rust-ui")]
    slider_capture: Option<String>,
    /// Keyed drag owner; callback names can change after every render.
    #[cfg(feature = "rust-ui")]
    drag_capture: Option<DragCapture>,
    #[cfg(feature = "rust-ui")]
    slider_values: BTreeMap<String, f32>,
    /// Range slider whose lower thumb is active (pointer or keys).
    #[cfg(feature = "rust-ui")]
    slider_lower: Option<String>,
    /// Drop zone under an in-progress system file drag.
    #[cfg(feature = "rust-ui")]
    file_hover: Option<String>,
    #[cfg(feature = "rust-ui")]
    split_capture: Option<value_controls::SplitCapture>,
    #[cfg(feature = "rust-ui")]
    split_values: BTreeMap<String, f32>,
    #[cfg(feature = "rust-ui")]
    progress_clock: value_controls::ProgressClock,
    #[cfg(feature = "rust-ui")]
    overlays: overlays::OverlayState,
    #[cfg(feature = "rust-ui")]
    text_selection: selection::TextSelectionState,
    /// Code views: scroll offsets, input-method text and drags, by id.
    #[cfg(feature = "rust-ui")]
    code_views: RefCell<BTreeMap<String, code_view::CodeViewState>>,
}
impl Runtime {
    /// Native application shortcuts must not bypass modal/menu scope or IME.
    #[cfg(feature = "native")]
    pub(crate) fn application_commands_allowed(&self) -> bool {
        !self.overlay_active() && !self.ime_active()
    }
    pub fn new<C>(
        document: Document,
        handlers: &Handlers<'_, C>,
        values: &Bindings,
    ) -> Result<Self, DocumentError> {
        document.validate_connections(handlers, values)?;
        #[cfg(feature = "rust-ui")]
        let pending_input_focus = Self::input_focus_request(None, document.root());
        let runtime = Self {
            document,
            boxes: vec![],
            layout_boxes: vec![],
            #[cfg(feature = "rust-ui")]
            reported_widths: std::collections::HashMap::new(),
            #[cfg(feature = "rust-ui")]
            reported_heights: std::collections::HashMap::new(),
            #[cfg(feature = "rust-ui")]
            hover_regions: BTreeSet::new(),
            #[cfg(feature = "rust-ui")]
            focus_regions: BTreeSet::new(),
            scrollbar_capture: None,
            focused: None,
            roving_focus: BTreeMap::new(),
            focus_visible: false,
            hovered: None,
            hovered_link: None,
            link_capture: None,
            visual_hover: BTreeSet::new(),
            hover_peers: BTreeMap::new(),
            capture: None,
            #[cfg(feature = "rust-ui")]
            capture_modifiers: InputModifiers::default(),
            #[cfg(feature = "rust-ui")]
            capture_clicks: 1,
            #[cfg(feature = "rust-ui")]
            press_modifiers: InputModifiers::default(),
            #[cfg(feature = "rust-ui")]
            press_clicks: 1,
            #[cfg(feature = "rust-ui")]
            pointer_modifiers: InputModifiers::default(),
            #[cfg(feature = "rust-ui")]
            hover_surface: None,
            #[cfg(feature = "rust-ui")]
            last_pointer_activation: None,
            #[cfg(feature = "rust-ui")]
            pending_input_focus,
            keyboard: None,
            scale: 1.,
            cache: None,
            last_viewport: None,
            motion: RefCell::new(Motion::default()),
            has_transforms: false,
            transform_index: transforms::TransformIndex::default(),
            input_theme: RefCell::new(UiTheme::light()),
            scroll_offsets: BTreeMap::new(),
            scroll_trends: BTreeMap::new(),
            parked_scroll: BTreeMap::new(),
            host_scroll: HostScroll::default(),
            native_controls: false,
            lazy_heights: BTreeMap::new(),
            scroll_ends: BTreeMap::new(),
            styles_cache: None,
            reuse: Reuse::default(),
            scroll_requests: BTreeMap::new(),
            end_requests: BTreeMap::new(),
            ends_away: BTreeSet::new(),
            #[cfg(feature = "rust-ui")]
            editors: RefCell::new(BTreeMap::new()),
            #[cfg(feature = "rust-ui")]
            ime_target: None,
            #[cfg(feature = "rust-ui")]
            ime_cancelled: false,
            #[cfg(feature = "rust-ui")]
            slider_capture: None,
            #[cfg(feature = "rust-ui")]
            drag_capture: None,
            #[cfg(feature = "rust-ui")]
            slider_values: BTreeMap::new(),
            #[cfg(feature = "rust-ui")]
            slider_lower: None,
            #[cfg(feature = "rust-ui")]
            file_hover: None,
            #[cfg(feature = "rust-ui")]
            split_capture: None,
            #[cfg(feature = "rust-ui")]
            split_values: BTreeMap::new(),
            #[cfg(feature = "rust-ui")]
            progress_clock: value_controls::ProgressClock::default(),
            #[cfg(feature = "rust-ui")]
            overlays: overlays::OverlayState::default(),
            #[cfg(feature = "rust-ui")]
            text_selection: Default::default(),
            #[cfg(feature = "rust-ui")]
            code_views: RefCell::new(BTreeMap::new()),
        };
        #[cfg(feature = "rust-ui")]
        let mut runtime = runtime;
        #[cfg(feature = "rust-ui")]
        {
            runtime.reconcile_editors();
            runtime.sync_overlay_state();
            if let Some(id) = Self::autofocus_target(None, runtime.document.root())
                .filter(|id| runtime.scope_allows_id(id))
            {
                runtime.focused = Some(id);
            }
        }
        Ok(runtime)
    }
    /// Host-provided monotonic clock; never calls application handlers or layout.
    pub fn advance_animations(&mut self, now: Duration) -> bool {
        let changed = self.motion.get_mut().advance(now);
        #[cfg(feature = "rust-ui")]
        self.refresh_motion_visibility();
        let changed = changed || self.ambient_active();
        #[cfg(feature = "rust-ui")]
        let changed = self.advance_progress(now) || changed;
        changed
    }
    /// Visible ambient motion keeps frames coming (never under reduced motion).
    fn ambient_active(&self) -> bool {
        !self.motion.borrow().reduced
            && self
                .boxes
                .iter()
                .any(|b| b.effects.ambient.is_some() && self.motion_visible(b))
    }
    /// A live canvas on screen keeps frames coming (never under reduced
    /// motion, which draws it once, held still).
    fn live_active(&self) -> bool {
        !self.motion.borrow().reduced
            && self
                .boxes
                .iter()
                .any(|b| b.live.is_some() && self.motion_visible(b))
    }
    pub fn has_animated_geometry(&self) -> bool {
        self.has_transforms && self.motion.borrow().geometry_active()
    }
    pub fn is_animating(&self) -> bool {
        let active = self.motion.borrow().active() || self.ambient_active() || self.live_active();
        #[cfg(feature = "rust-ui")]
        let active = self.progress_active() || active;
        active
    }
    /// Next useful motion update: None when idle, zero for frame-paced motion,
    /// or a positive wait when every finite animation is still in its delay.
    /// Custom hosts can sleep until then rather than redraw an unchanged frame.
    pub fn animation_wait(&self) -> Option<Duration> {
        #[cfg(feature = "rust-ui")]
        if self.progress_active() {
            return Some(Duration::ZERO);
        }
        if self.ambient_active() || self.live_active() {
            return Some(Duration::ZERO);
        }
        self.motion.borrow().animation_wait()
    }
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        #[cfg(feature = "rust-ui")]
        self.set_progress_reduced(reduced);
        let m = self.motion.get_mut();
        #[cfg(feature = "rust-ui")]
        if m.reduced && !reduced {
            m.resume_text();
        }
        m.reduced = reduced;
        if reduced {
            m.settle();
        }
    }
    pub fn settle_animations(&mut self) {
        self.motion.get_mut().settle();
    }
    /// Draggable header regions never steal input from interactive controls,
    /// including disabled controls, or from a later painted non-header subtree.
    pub fn drag_region_hit(&self, x: f32, y: f32) -> bool {
        #[cfg(feature = "rust-ui")]
        if self.overlay_active() {
            return false;
        }
        if self.boxes.iter().any(|b| {
            interactive_box(b)
                && (!self.portal_passthrough(&b.id))
                && self.hit_clip(b, x, y)
                && self.hit_rounded(b, x, y)
        }) {
            return false;
        }
        let Some(mut index) = self.boxes.iter().rposition(|b| {
            (!self.portal_passthrough(&b.id))
                && !b.effects.scroll_passthrough
                && self.hit_clip(b, x, y)
                && self.hit_rounded(b, x, y)
        }) else {
            return false;
        };
        if interactive(self.boxes[index].kind) {
            return false;
        }
        loop {
            let b = &self.boxes[index];
            if b.effects.drag_region {
                return true;
            }
            if b.depth == 0 {
                break;
            }
            let depth = b.depth - 1;
            let Some(parent) = self.boxes[..index].iter().rposition(|b| b.depth == depth) else {
                break;
            };
            index = parent;
        }
        false
    }
    fn portal_passthrough(&self, id: &str) -> bool {
        #[cfg(feature = "rust-ui")]
        {
            self.portal_hit_passthrough(id)
        }
        #[cfg(not(feature = "rust-ui"))]
        {
            let _ = id;
            false
        }
    }
    pub fn document(&self) -> &Document {
        &self.document
    }
    /// How many measurements the latest layout reused from before the last
    /// recomposition (subtrees whose content and styles were unchanged).
    pub fn reused_measurements(&self) -> usize {
        self.reuse.last_reused
    }
    pub fn boxes(&self) -> &[LayoutBox] {
        &self.boxes
    }
    pub fn focused(&self) -> Option<&str> {
        self.focused.as_deref()
    }
    /// Parse and atomically install an optional JSON document.
    pub fn reload<C>(
        &mut self,
        source: &str,
        handlers: &Handlers<'_, C>,
        values: &Bindings,
    ) -> Result<(), DocumentError> {
        self.replace_document(Document::parse(source)?, handlers, values)
    }
    /// Validate before replacing the tree. Rejected candidates leave all runtime
    /// state untouched. Valid keyed drags survive; other transient input is
    /// cancelled. Focus survives
    /// only if its key still names the same enabled interactive component kind.
    /// The host must install the matching handlers immediately on success.
    #[cfg(feature = "rust-ui")]
    fn input_focus_request(old: Option<&Node>, next: &Node) -> Option<String> {
        fn collect(n: &Node, ids: &mut std::collections::HashMap<String, (bool, u64)>) {
            if n.input_focus || n.input_focus_epoch != 0 {
                ids.insert(n.id.clone(), (n.input_focus, n.input_focus_epoch));
            }
            for child in &n.children {
                collect(child, ids);
            }
        }
        fn find(n: &Node, ids: &std::collections::HashMap<String, (bool, u64)>) -> Option<String> {
            let (was_requested, epoch) = ids.get(&n.id).copied().unwrap_or_default();
            let requested = (n.input_focus && !was_requested)
                || (n.input_focus_epoch != 0 && n.input_focus_epoch != epoch);
            if requested && n.enabled && interactive_node(n) {
                return Some(n.id.clone());
            }
            n.children.iter().find_map(|child| find(child, ids))
        }
        let mut ids = std::collections::HashMap::new();
        if let Some(old) = old {
            collect(old, &mut ids);
        }
        find(next, &ids)
    }
    pub fn replace_document<C>(
        &mut self,
        next: Document,
        handlers: &Handlers<'_, C>,
        values: &Bindings,
    ) -> Result<(), DocumentError> {
        next.validate_connections(handlers, values)?;
        // An application root is a context boundary (e.g. another chat).
        // Virtualized rows may disappear inside the SAME root without
        // discarding copy text, but a new root must not inherit it.
        let same_root = self.document.root().id() == next.root().id();
        #[cfg(feature = "rust-ui")]
        if !same_root {
            self.cancel_text_selection_scope();
            self.hover_surface = None;
        }
        fn find<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
            if node.id() == id {
                return Some(node);
            }
            node.children().iter().find_map(|child| find(child, id))
        }
        // A roving chart retains focus by application identity even when its
        // legacy index-based tile IDs change after a sorted/updated snapshot.
        let roving = self
            .focused
            .as_deref()
            .and_then(|id| find(self.document.root(), id))
            .and_then(|node| node.roving.as_ref());
        fn find_member<'a>(
            node: &'a Node,
            group: &str,
            member: &str,
            values: &Bindings,
        ) -> Option<&'a Node> {
            if node
                .roving
                .as_ref()
                .is_some_and(|r| r.group == group && r.member == member)
                && interactive_node(node)
                && enabled(node, values)
            {
                return Some(node);
            }
            node.children
                .iter()
                .find_map(|child| find_member(child, group, member, values))
        }
        let roving_focus = roving.map(|r| {
            find_member(next.root(), &r.group, &r.member, values).map(|node| node.id.clone())
        });
        let keep_focus = self.focused.as_deref().is_some_and(|id| {
            match (find(self.document.root(), id), find(next.root(), id)) {
                (Some(old), Some(new)) => {
                    old.kind == new.kind && interactive_node(new) && enabled(new, values)
                }
                _ => false,
            }
        });
        if let Some(focus) = roving_focus {
            self.focused = focus;
        } else if !keep_focus {
            #[cfg(feature = "rust-ui")]
            {
                self.focused = self.focused.as_deref().and_then(|id| {
                    // Only removal (virtualization), not disabling/replacing a
                    // control, can transfer focus to its keyboard owner.
                    if find(next.root(), id).is_some() {
                        return None;
                    }
                    fn path<'a>(n: &'a Node, id: &str, out: &mut Vec<&'a Node>) -> bool {
                        out.push(n);
                        if n.id == id || n.children.iter().any(|c| path(c, id, out)) {
                            return true;
                        }
                        out.pop();
                        false
                    }
                    let mut ancestors = Vec::new();
                    path(self.document.root(), id, &mut ancestors);
                    ancestors.iter().rev().skip(1).find_map(|old| {
                        old.on_input_key.as_ref()?;
                        let mut surviving = Vec::new();
                        if !path(next.root(), &old.id, &mut surviving)
                            || !surviving.iter().all(|n| enabled(n, values))
                        {
                            return None;
                        }
                        let new = surviving.last()?;
                        (old.kind == new.kind && new.on_input_key.is_some()).then(|| new.id.clone())
                    })
                });
            }
            #[cfg(not(feature = "rust-ui"))]
            {
                self.focused = None;
            }
        }
        fn keys(n: &Node, ids: &mut BTreeSet<String>) {
            ids.insert(n.id.clone());
            for c in &n.children {
                keys(c, ids);
            }
        }
        let mut ids = BTreeSet::new();
        keys(next.root(), &mut ids);
        // A page left behind (navigation) keeps its scroll position and host
        // insets for when it returns, as platform navigation stacks do.
        for (id, offset) in &self.scroll_offsets {
            if !ids.contains(id) {
                self.parked_scroll.entry(id.clone()).or_default().0 = Some(*offset);
            }
        }
        for (id, insets) in &self.host_scroll.insets {
            if !ids.contains(id) {
                self.parked_scroll.entry(id.clone()).or_default().1 = Some(*insets);
            }
        }
        self.scroll_offsets.retain(|id, _| ids.contains(id));
        self.host_scroll.overscroll.retain(|id, _| ids.contains(id));
        self.host_scroll.insets.retain(|id, _| ids.contains(id));
        let returning: Vec<String> = ids
            .iter()
            .filter(|id| self.parked_scroll.contains_key(*id))
            .cloned()
            .collect();
        for id in returning {
            if let Some((offset, insets)) = self.parked_scroll.remove(&id) {
                if let Some(offset) = offset {
                    self.scroll_offsets.entry(id.clone()).or_insert(offset);
                }
                if let Some(insets) = insets {
                    self.host_scroll.insets.entry(id).or_insert(insets);
                }
            }
        }
        if self.parked_scroll.len() > MAX_PARKED_SCROLL {
            self.parked_scroll.clear();
        }
        self.scroll_ends.retain(|id, _| ids.contains(id));
        // Keep the outgoing layout's measurements for unchanged subtrees.
        let previous_styles = self.styles_cache.take();
        self.motion.get_mut().remove(&self.boxes, &ids);
        #[cfg(feature = "rust-ui")]
        let slider_capture = self.slider_capture.clone().filter(|_| same_root);
        #[cfg(feature = "rust-ui")]
        let split_capture = self.split_capture.clone().filter(|_| same_root);
        #[cfg(feature = "rust-ui")]
        let drag_capture = self.drag_capture.clone().filter(|_| same_root);
        #[cfg(feature = "rust-ui")]
        let composition = self.editor_composition_snapshot(&next);
        let scrollbar_capture = self.scrollbar_capture.clone().filter(|_| same_root);
        // A pressed control, with its kind, to keep pressed if it survives.
        let press = self
            .capture
            .clone()
            .filter(|_| same_root)
            .and_then(|id| find(self.document.root(), &id).map(|n| (id, n.kind)));
        #[cfg(feature = "rust-ui")]
        let press_clicks = self.capture_clicks;
        #[cfg(feature = "rust-ui")]
        let autofocus = Self::autofocus_target(Some(self.document.root()), next.root());
        #[cfg(feature = "rust-ui")]
        {
            self.pending_input_focus =
                Self::input_focus_request(Some(self.document.root()), next.root());
        }
        #[cfg(feature = "rust-ui")]
        let last_pointer_activation = self.last_pointer_activation.clone().filter(|_| same_root);
        let mut old = std::mem::replace(&mut self.document, next);
        self.reuse.prepare(
            &mut old,
            self.document.root_mut_for_reuse(),
            previous_styles,
        );
        drop(old);
        #[cfg(feature = "rust-ui")]
        {
            self.reconcile_editors();
            self.slider_values.clear();
            self.split_values.clear();
            self.sync_overlay_state();
        }
        self.cache = None;
        self.boxes.clear();
        self.layout_boxes.clear();
        self.transform_index = transforms::TransformIndex::default();
        self.cancel_input();
        #[cfg(feature = "rust-ui")]
        {
            self.last_pointer_activation = last_pointer_activation.filter(|(id, kind, _)| {
                find(self.document.root(), id)
                    .is_some_and(|n| n.kind == *kind && enabled(n, values))
                    && self.scope_allows_id(id)
            });
        }
        if self
            .focused
            .as_deref()
            .is_some_and(|id| !self.scope_allows_id(id))
        {
            self.focused = None;
        }
        #[cfg(feature = "rust-ui")]
        if let Some(id) = autofocus.filter(|id| self.scope_allows_id(id)) {
            self.focused = Some(id);
        }
        if let Some(capture) = scrollbar_capture {
            if find(self.document.root(), &capture.id).is_some_and(|n| {
                n.surface.scroll.is_some()
                    && n.surface.scrollbars != super::Scrollbars::Hidden
                    && enabled(n, values)
            }) && self.scope_allows_id(&capture.id)
            {
                self.scrollbar_capture = Some(capture);
            }
        }
        // Apps recompose on timers and background results all the time; a
        // press that spans one must still click when it is released over
        // the same control. Presses on controls that went away end here.
        if let Some((id, kind)) = press {
            if find(self.document.root(), &id)
                .is_some_and(|n| n.kind == kind && interactive_node(n) && enabled(n, values))
                && self.scope_allows_id(&id)
            {
                self.capture = Some(id);
                #[cfg(feature = "rust-ui")]
                {
                    self.capture_clicks = press_clicks;
                }
            }
        }
        #[cfg(feature = "rust-ui")]
        if let Some(composition) = composition {
            self.restore_editor_composition(composition);
        }
        #[cfg(feature = "rust-ui")]
        if let Some(id) = slider_capture {
            if find(self.document.root(), &id)
                .is_some_and(|n| n.slider.is_some() && enabled(n, values))
                && self.scope_allows_id(&id)
            {
                self.slider_capture = Some(id);
            }
        }
        #[cfg(feature = "rust-ui")]
        if let Some(capture) = split_capture {
            if find(self.document.root(), &capture.handle).is_some_and(|n| {
                n.split_handle.as_deref() == Some(&capture.owner) && enabled(n, values)
            }) && self.scope_allows_id(&capture.handle)
            {
                self.split_capture = Some(capture);
            }
        }
        #[cfg(feature = "rust-ui")]
        if let Some(mut capture) = drag_capture {
            fn target<'a>(
                n: &'a Node,
                id: &str,
                values: &Bindings,
                width: f32,
            ) -> Option<&'a Node> {
                if !enabled(n, values) || n.ext.visible.as_ref().is_some_and(|v| !*v.resolve(width))
                {
                    return None;
                }
                if n.id() == id {
                    return Some(n);
                }
                n.children()
                    .iter()
                    .find_map(|c| target(c, id, values, width))
            }
            let width = self.last_viewport.map_or(0., |v| v[0] / v[2]);
            if let Some(node) = target(self.document.root(), &capture.id, values, width)
                .filter(|n| n.kind == capture.kind && self.scope_allows_id(&capture.id))
            {
                if node.on_drag.is_some()
                    || node.on_pointer.is_some()
                    || node.effects.drag_motion.is_some()
                {
                    // Rebind by node identity, never by the old numeric callback
                    // name (streaming content can insert handlers before a grip).
                    capture.action = node.on_drag.clone();
                    capture.pointer = node.on_pointer.clone();
                    capture.end = node.on_drag_end.clone();
                    self.drag_capture = Some(capture);
                }
            }
        }
        Ok(())
    }
    pub fn invalidate_layout(&mut self) {
        self.cache = None;
    }
    pub fn layout(
        &mut self,
        viewport: Viewport,
        values: &Bindings,
        metrics: &mut impl TextMetrics,
    ) -> Result<bool, DocumentError> {
        if Viewport::new(viewport.width, viewport.height, viewport.scale).is_none()
            || viewport.width > 16384.
            || viewport.height > 16384.
            || !(0.25..=4.).contains(&viewport.scale)
        {
            return Err(DocumentError(
                "viewport: invalid or exceeds runtime limits".into(),
            ));
        }
        let key = [viewport.width, viewport.height, viewport.scale];
        if self
            .cache
            .as_ref()
            .is_some_and(|(k, v)| *k == key && v == values)
        {
            return Ok(false);
        }
        self.document.validate_bindings(values)?;
        if self.last_viewport.is_some_and(|old| old != key) {
            self.cancel_input();
        }
        self.last_viewport = Some(key);
        self.scale = viewport.scale;
        self.motion.get_mut().scale = self.scale;
        #[cfg(feature = "rust-ui")]
        self.prepare_overlay_layout(viewport);
        let anchored = self.follow_scroll_ends();
        let mut boxes = vec![];
        let mut memo = MeasureMemo::default();
        // Styles are keyed by node address, so the cache also records where
        // the root lives: moving the runtime (and its inline root) re-resolves.
        let style_key = (
            [
                self.scale.to_bits(),
                (viewport.width / self.scale).to_bits(),
            ],
            node_key(self.document.root()),
        );
        let styles = match self.styles_cache.take() {
            Some((key, styles)) if key == style_key => styles,
            _ => {
                let mut styles = StyleMap::default();
                resolve_styles(
                    self.document.root(),
                    &InheritedStyle::default(),
                    self.scale,
                    viewport.width / self.scale,
                    &mut styles,
                    0,
                );
                styles
            }
        };
        self.reuse.last_reused =
            self.reuse
                .seed(self.document.root(), &styles, style_key, values, &mut memo);
        let area = Rect::new(0., 0., viewport.width, viewport.height).unwrap();
        place(
            self.document.root(),
            area,
            area,
            area,
            &[],
            &mut self.scroll_offsets,
            &self.host_scroll,
            &mut self.lazy_heights,
            values,
            metrics,
            self.scale,
            &mut boxes,
            &mut memo,
            &styles,
            [false; 2],
            true,
        );
        #[cfg(feature = "rust-ui")]
        for node in
            overlays::visible_overlays(self.document.root(), &self.overlays.visible_tooltips)
        {
            if node.id == self.document.root().id {
                continue;
            }
            let first = boxes.len();
            place(
                node,
                area,
                area,
                area,
                &[],
                &mut self.scroll_offsets,
                &self.host_scroll,
                &mut self.lazy_heights,
                values,
                metrics,
                self.scale,
                &mut boxes,
                &mut memo,
                &styles,
                [false; 2],
                true,
            );
            for b in &mut boxes[first..] {
                b.depth = b.depth.saturating_sub(styles[&node_key(node)].depth);
            }
        }
        for b in boxes.iter().filter(|b| anchored.contains(&b.id)) {
            self.scroll_ends.insert(b.id.clone(), b.scroll_max[1]);
        }
        self.reuse.memo = memo;
        self.reuse.bindings = Some(values.clone());
        self.styles_cache = Some((style_key, styles));
        // Rich text links: line rectangles relative to their box, so plain
        // scrolling (which shifts boxes) keeps them aligned.
        for b in boxes.iter_mut().filter(|b| b.ext.on_link.is_some()) {
            let r = b.bounds.bounds();
            let mut links = Vec::new();
            for (i, span) in b.ext.spans.iter().enumerate() {
                if span.link.is_none() {
                    continue;
                }
                for [x, y, w, h, _] in
                    metrics.text_range_rects(&b.text, r, &b.text_style, span.start..span.end)
                {
                    links.push((i, [x - r[0], y - r[1], w, h]));
                }
            }
            b.ext.links = links;
        }
        self.hide_followers(&mut boxes, area.bounds()[3]);
        self.has_transforms = boxes.iter().any(|b| {
            b.effects.has_geometry()
                || b.effects.text_effect.is_some()
                || b.effects.scroll_reveal.is_some()
        });
        self.layout_boxes = boxes;
        self.roving_focus.retain(|group, member| {
            self.layout_boxes.iter().any(|b| {
                b.enabled
                    && b.roving
                        .as_ref()
                        .is_some_and(|r| r.group == *group && r.member == *member)
            })
        });
        self.boxes = self
            .layout_boxes
            .iter()
            .filter(|b| b.layout_visible || self.has_transforms)
            .cloned()
            .collect();
        self.rebuild_transform_index();
        #[cfg(feature = "rust-ui")]
        self.layout_editors(metrics);
        #[cfg(feature = "rust-ui")]
        self.refresh_text_selection(metrics);
        let motion = self.motion.get_mut();
        motion
            .geometry
            .reconcile(&self.boxes, motion.now, self.scale, motion.reduced);
        motion.hand_off_gestures(self.scale);
        motion.reconcile(&self.boxes);
        #[cfg(feature = "rust-ui")]
        self.refresh_motion_visibility();
        let valid = |id: &Option<String>| {
            id.as_ref().is_none_or(|id| {
                self.layout_boxes
                    .iter()
                    .any(|b| b.id == *id && interactive_box(b) && b.enabled)
            })
        };
        if !valid(&self.focused) {
            self.focused = None;
        }
        if !valid(&self.capture) {
            self.capture = None;
        }
        if !valid(&self.keyboard) {
            self.keyboard = None;
        }
        self.hovered = None;
        self.visual_hover.clear();
        #[cfg(feature = "rust-ui")]
        self.finish_overlay_layout();
        #[cfg(feature = "rust-ui")]
        if self.take_tooltip_layout_change() {
            self.cache = None;
            self.layout(viewport, values, metrics)?;
            return Ok(true);
        }
        self.hover_peers.clear();
        for b in &self.boxes {
            if b.enabled {
                if let Some(key) = &b.hover_link {
                    self.hover_peers
                        .entry(key.clone())
                        .or_default()
                        .push(b.id.clone());
                }
            }
        }
        self.cache = Some((key, values.clone()));
        #[cfg(feature = "rust-ui")]
        let input_focus_scrolled = if let Some(id) = self.pending_input_focus.take() {
            self.accessibility_focus(&id);
            self.cache.is_none()
        } else {
            false
        };
        #[cfg(not(feature = "rust-ui"))]
        let input_focus_scrolled = false;
        if self.apply_scroll_requests() || input_focus_scrolled {
            self.cache = None;
            self.layout(viewport, values, metrics)?;
        }
        Ok(true)
    }
    /// Scroll views whose `scroll_to` request changed bring that element to
    /// the top of their visible area once (a first request of 0 is ignored).
    /// Returns true if anything moved.
    fn apply_scroll_requests(&mut self) -> bool {
        fn requests(n: &Node, out: &mut Vec<(String, String, u32)>) {
            if let Some((key, request)) = &n.ext.scroll_to {
                if n.surface.scroll.is_some() {
                    out.push((n.id.clone(), key.clone(), *request));
                }
            }
            for child in &n.children {
                requests(child, out);
            }
        }
        let mut pending = vec![];
        requests(self.document.root(), &mut pending);
        let mut moved = false;
        for (view, key, request) in pending {
            let previous = self.scroll_requests.insert(view.clone(), request);
            // Request 0 on first sight means "nothing yet"; any change scrolls.
            if previous == Some(request) || (previous.is_none() && request == 0) {
                continue;
            }
            let (Some(container), Some(target)) = (
                self.layout_boxes.iter().find(|b| b.id == view),
                self.layout_boxes.iter().find(|b| b.id == key),
            ) else {
                continue;
            };
            let s = self.scale;
            // A wheel scroll shifts boxes in place: the container's own
            // offset can lag the one in effect, which the target reflects.
            let current = self
                .scroll_offsets
                .get(&view)
                .copied()
                .unwrap_or(container.scroll_offset);
            let mut offset = current;
            let top = container.bounds.bounds()[1] + container.style.layout.padding[0];
            let left = container.bounds.bounds()[0] + container.style.layout.padding[3];
            let [tx, ty, _, _] = target.bounds.bounds();
            let axes = container.scroll.map_or([false; 2], |m| m.axes());
            if axes[1] {
                offset[1] = (offset[1] + (ty - top) / s).clamp(0., container.scroll_max[1]);
            }
            if axes[0] {
                offset[0] = (offset[0] + (tx - left) / s).clamp(0., container.scroll_max[0]);
            }
            if offset != current {
                self.scroll_offsets.insert(view, offset);
                moved = true;
            }
        }
        moved
    }
    /// Reveal the focused control from the innermost scroll viewport outward.
    /// All mounted controls participate, even when currently clipped from painting.
    fn reveal_focus(&mut self, id: &str) -> bool {
        let Some(mut index) = self.layout_boxes.iter().position(|b| b.id == id) else {
            return false;
        };
        let mut changed = false;
        let mut target = self.layout_boxes[index].bounds.bounds();
        while self.layout_boxes[index].depth > 0 {
            let depth = self.layout_boxes[index].depth - 1;
            let Some(parent) = self.layout_boxes[..index]
                .iter()
                .rposition(|b| b.depth == depth)
            else {
                break;
            };
            index = parent;
            let b = &self.layout_boxes[index];
            if !self.scope_allows_id(&b.id) {
                break;
            }
            let Some(mode) = b.scroll else { continue };
            let [x, y, w, h] = b.bounds.bounds();
            let [top, right, bottom, left] = b.style.layout.padding;
            let origin = [x + left, y + top];
            let extent = [(w - left - right).max(0.), (h - top - bottom).max(0.)];
            let offset = self
                .scroll_offsets
                .entry(b.id.clone())
                .or_insert(b.scroll_offset);
            for (axis, enabled) in mode.axes().into_iter().enumerate() {
                if !enabled {
                    continue;
                }
                let shift = if target[axis] < origin[axis] {
                    target[axis] - origin[axis]
                } else if target[axis] + target[axis + 2] > origin[axis] + extent[axis] {
                    // Oversized controls align their leading edge rather than oscillate.
                    target[axis] - origin[axis]
                        + (target[axis + 2].min(extent[axis]) - extent[axis])
                } else {
                    0.
                };
                let old = offset[axis];
                offset[axis] = (old + shift / self.scale).clamp(0., b.scroll_max[axis]);
                target[axis] -= (offset[axis] - old) * self.scale;
                if old != offset[axis] {
                    self.cache = None;
                    changed = true;
                }
            }
        }
        changed
    }
    fn scrollbar_pointer_down(&mut self, x: f32, y: f32) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        let hit = self.boxes.iter().enumerate().rev().find_map(|(index, b)| {
            if b.scrollbars == super::Scrollbars::Hidden
                || !self.scope_allows_id(&b.id)
                || !b.enabled
                || !self.hit_clip(b, x, y)
            {
                return None;
            }
            let [px, py] = self.input_point(b, x, y)?;
            (0..2).find_map(|axis| {
                let geometry = scrollbar_geometry(b, self.scale, axis)?;
                // The 8px interaction lane surrounds the visible 3px thumb.
                let [tx, ty, tw, th] = geometry.track;
                if px >= tx && py >= ty && px <= tx + tw && py <= ty + th {
                    // A transparent full-window layout wrapper is not a
                    // painted/input surface. Use the same occlusion contract
                    // as text and code selection, including real overlays.
                    if self.input_occluded(index, x, y) {
                        return None;
                    }
                    let position = [px, py][axis];
                    let thumb_start = geometry.thumb[axis];
                    let thumb_end = thumb_start + geometry.thumb[axis + 2];
                    Some((
                        b.id.clone(),
                        axis,
                        if position >= thumb_start && position <= thumb_end {
                            position - thumb_start
                        } else {
                            geometry.length * 0.5
                        },
                    ))
                } else {
                    None
                }
            })
        });
        let Some((id, axis, grab)) = hit else {
            return false;
        };
        self.cancel_input();
        self.scrollbar_capture = Some(ScrollbarCapture { id, axis, grab });
        self.scrollbar_pointer_move(x, y);
        true
    }
    fn scrollbar_pointer_move(&mut self, x: f32, y: f32) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        let Some(capture) = self.scrollbar_capture.as_ref() else {
            return false;
        };
        let Some(b) = self.boxes.iter().find(|b| b.id == capture.id && b.enabled) else {
            self.scrollbar_capture = None;
            return false;
        };
        let Some(g) = scrollbar_geometry(b, self.scale, capture.axis) else {
            self.scrollbar_capture = None;
            return false;
        };
        let axis = capture.axis;
        let Some(point) = self.input_point(b, x, y) else {
            return false;
        };
        let position = point[axis];
        let value =
            ((position - g.start - capture.grab) / g.travel).clamp(0., 1.) * b.scroll_max[axis];
        let offset = self
            .scroll_offsets
            .entry(capture.id.clone())
            .or_insert(b.scroll_offset);
        let changed = offset[axis] != value;
        offset[axis] = value;
        if changed {
            self.invalidate_layout();
        }
        changed
    }
    #[cfg(feature = "rust-ui")]
    pub fn scroll_outcome<C>(
        &mut self,
        x: f32,
        y: f32,
        delta: [f32; 2],
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        #[cfg(feature = "rust-ui")]
        if let Some(outcome) =
            self.surface_gesture(x, y, PointerPhase::Wheel, delta, 0., handlers, context)?
        {
            return Ok(outcome);
        }
        let changed = self.scroll_at(x, y, delta);
        let activated = if changed {
            self.dispatch_virtual_windows(handlers, context)?
        } else {
            false
        };
        Ok(InputOutcome { changed, activated })
    }

    /// End-anchored scroll views that were at (or within a pixel of) their end
    /// in the previous layout, or are new, stay at the end as content grows.
    /// Scrolling away releases the anchor until the reader returns to the end.
    fn follow_scroll_ends(&mut self) -> BTreeSet<String> {
        fn anchored(n: &Node, out: &mut BTreeMap<String, u32>) {
            if n.surface.anchor_end && n.surface.scroll.is_some_and(|m| m.axes()[1]) {
                out.insert(n.id.clone(), n.ext.scroll_end_request);
            }
            for child in &n.children {
                anchored(child, out);
            }
        }
        let mut requests = BTreeMap::new();
        anchored(self.document.root(), &mut requests);
        self.end_requests.retain(|id, _| requests.contains_key(id));
        let ids: BTreeSet<String> = requests.keys().cloned().collect();
        for (id, request) in requests {
            // A changed request (not a first 0) goes back to the end.
            let previous = self.end_requests.insert(id.clone(), request);
            let asked = previous.map_or(request != 0, |p| p != request);
            let offset = self.scroll_offsets.get(&id).copied();
            let pinned = asked
                || match (offset, self.scroll_ends.get(&id)) {
                    (Some(offset), Some(end)) => offset[1] >= end - 1.,
                    _ => true,
                };
            if pinned {
                self.scroll_offsets.entry(id).or_insert([0.; 2])[1] = f32::MAX;
            }
        }
        ids
    }
    /// Messages showing now that close themselves: each one's ID, how long
    /// it stays on screen in milliseconds, and a stamp that changes with what
    /// it says. Hosts time them, pausing as they see fit, restart one whose
    /// stamp changed, and then activate `{id}-close`.
    pub fn close_timers(&self) -> Vec<(String, u32, u64)> {
        fn visit(n: &Node, out: &mut Vec<(String, u32, u64)>) {
            if let Some((ms, stamp)) = n.ext.close_after_ms {
                out.push((n.id.clone(), ms, stamp));
            }
            for child in &n.children {
                visit(child, out);
            }
        }
        let mut out = Vec::new();
        visit(self.document.root(), &mut out);
        out
    }
    /// Called by hosts after anything that may have scrolled: tells each
    /// end-anchored scroll view's `on_away_from_end` when the reader left
    /// its end (true) or came back (false). Returns whether any handler ran.
    pub fn dispatch_scroll_ends<C>(
        &mut self,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        fn watched(n: &Node, out: &mut BTreeMap<String, String>) {
            if let (true, Some(name)) = (n.surface.anchor_end, &n.ext.on_end_away) {
                out.insert(n.id.clone(), name.clone());
            }
            for child in &n.children {
                watched(child, out);
            }
        }
        let mut names = BTreeMap::new();
        watched(self.document.root(), &mut names);
        if names.is_empty() && self.ends_away.is_empty() {
            return Ok(false);
        }
        let mut away = BTreeSet::new();
        for id in names.keys() {
            let Some(b) = self.boxes.iter().find(|b| &b.id == id) else {
                continue;
            };
            let offset = self
                .scroll_offsets
                .get(id)
                .map_or(b.scroll_offset[1], |o| o[1]);
            // More than a line from the end: a bounce or a rounding isn't away.
            if offset < b.scroll_max[1] - 24. {
                away.insert(id.clone());
            }
        }
        let mut events = Vec::new();
        for id in away.difference(&self.ends_away) {
            events.push((names[id].clone(), true));
        }
        for id in self.ends_away.difference(&away) {
            if let Some(name) = names.get(id) {
                events.push((name.clone(), false));
            }
        }
        self.ends_away = away;
        let any = !events.is_empty();
        for (name, value) in events {
            handlers
                .dispatch(&name, Event::ToggleChanged(value), context)
                .map_err(|e| DocumentError(e.to_string()))?;
        }
        Ok(any)
    }
    /// Logical scroll offsets survive keyed recomposition and clamp on layout.
    pub fn scroll_offset(&self, id: &str) -> [f32; 2] {
        self.scroll_offsets.get(id).copied().unwrap_or([0.; 2])
    }
    /// Navigation bars in the current page tree, outermost first, with the
    /// node ID of each. A host that draws its own bar (iOS) reads these.
    pub fn navigation_bars(&self) -> Vec<(String, super::NavigationBar)> {
        fn visit(n: &Node, out: &mut Vec<(String, super::NavigationBar)>) {
            if let Some(bar) = &n.ext.navigation_bar {
                out.push((n.id.clone(), (**bar).clone()));
            }
            for child in &n.children {
                visit(child, out);
            }
        }
        let mut bars = Vec::new();
        visit(self.document.root(), &mut bars);
        bars
    }
    /// Tab view bars in the current page tree, outermost first, with the
    /// node ID of each. A host that draws its own tab bar (iOS) reads these
    /// and runs a tab with `activate_navigation(item.id)`.
    pub fn tab_bars(&self) -> Vec<(String, super::TabBar)> {
        fn visit(n: &Node, out: &mut Vec<(String, super::TabBar)>) {
            if let Some(bar) = &n.ext.tab_bar {
                out.push((n.id.clone(), (**bar).clone()));
            }
            for child in &n.children {
                visit(child, out);
            }
        }
        let mut bars = Vec::new();
        visit(self.document.root(), &mut bars);
        bars
    }
    /// Alerts and action sheets open in the current page tree, with the node
    /// ID of each. A host that shows its own (iOS) reads these and runs a
    /// button with `activate_navigation(button.id)`.
    pub fn prompts(&self) -> Vec<(String, super::Prompt)> {
        fn visit(n: &Node, out: &mut Vec<(String, super::Prompt)>) {
            if let Some(p) = &n.ext.prompt {
                out.push((n.id.clone(), (**p).clone()));
            }
            for child in &n.children {
                visit(child, out);
            }
        }
        let mut found = Vec::new();
        visit(self.document.root(), &mut found);
        found
    }
    /// Whether scroll container `id` refreshes on a pull, and if so whether its
    /// work is under way (`Some(refreshing)`); `None` without `on_refresh`.
    pub fn refresh_state(&self, id: &str) -> Option<bool> {
        fn find<'a>(n: &'a Node, id: &str) -> Option<&'a Node> {
            if n.id == id {
                return Some(n);
            }
            n.children.iter().find_map(|c| find(c, id))
        }
        find(self.document.root(), id)
            .filter(|n| n.ext.on_refresh.is_some())
            .map(|n| n.ext.refreshing)
    }
    /// Run scroll container `id`'s `on_refresh`: the host saw a pull and a
    /// release. Other IDs do nothing.
    pub fn refresh<C>(
        &mut self,
        id: &str,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        fn find<'a>(n: &'a Node, id: &str) -> Option<&'a Node> {
            if n.id == id {
                return Some(n);
            }
            n.children.iter().find_map(|c| find(c, id))
        }
        if !self.scope_allows_id(id) {
            return Ok(false);
        }
        let Some(action) = find(self.document.root(), id)
            .filter(|n| n.enabled)
            .and_then(|n| n.ext.on_refresh.clone())
        else {
            return Ok(false);
        };
        handlers
            .dispatch(&action, Event::Activate, context)
            .map_err(|e| DocumentError(e.to_string()))?;
        Ok(true)
    }
    /// Run a navigation bar's Back or bar button by ID, even while a host draws
    /// the bar natively and Volt's copy is hidden. Other IDs do nothing.
    pub fn activate_navigation<C>(
        &mut self,
        id: &str,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        fn control<'a>(n: &'a Node, in_bar: bool, id: &str) -> Option<&'a Node> {
            let in_bar = in_bar
                || n.ext.navigation_bar.is_some()
                || n.ext.tab_bar.is_some()
                || n.ext.prompt.is_some();
            if in_bar && n.id == id {
                return Some(n);
            }
            n.children.iter().find_map(|c| control(c, in_bar, id))
        }
        if !self.scope_allows_id(id) {
            return Ok(false);
        }
        let Some(node) = control(self.document.root(), false, id).filter(|n| n.enabled) else {
            return Ok(false);
        };
        // A tab is a rich container that takes the click itself.
        #[cfg(feature = "rust-ui")]
        if node.on_activate.is_none() {
            if let Some(action) = node.on_activate_input.clone() {
                handlers
                    .dispatch_activation(
                        &action,
                        PointerActivation {
                            modifiers: InputModifiers::default(),
                            source: InputSource::Keyboard,
                        },
                        1,
                        context,
                    )
                    .map_err(|e| DocumentError(e.to_string()))?;
                return Ok(true);
            }
        }
        let Some(action) = node.on_activate.clone() else {
            return Ok(false);
        };
        handlers
            .dispatch(&action, Event::Activate, context)
            .map_err(|e| DocumentError(e.to_string()))?;
        Ok(true)
    }
    /// Let a platform scroll view own scrolling: drawn scrollbars are hidden
    /// and the host reports positions with `set_scroll_position`.
    pub fn set_native_scrolling(&mut self, native: bool) {
        if self.host_scroll.native != native {
            self.host_scroll.native = native;
            self.host_scroll.overscroll.clear();
            self.host_scroll.insets.clear();
            self.invalidate_layout();
        }
    }
    pub fn native_scrolling(&self) -> bool {
        self.host_scroll.native
    }
    /// Space a platform scroll view keeps before and after its content, in
    /// logical points as [top, right, bottom, left]: content starts below a
    /// bar it can later scroll under. Offsets then run from 0 to the content
    /// plus these insets.
    pub fn set_scroll_insets(&mut self, id: &str, insets: [f32; 4]) -> bool {
        if !insets
            .iter()
            .all(|v| v.is_finite() && (0. ..=8192.).contains(v))
        {
            return false;
        }
        let before = self.scroll_insets(id);
        if before == insets {
            return false;
        }
        if insets == [0.; 4] {
            self.host_scroll.insets.remove(id);
        } else {
            self.host_scroll.insets.insert(id.to_owned(), insets);
        }
        self.invalidate_layout();
        true
    }
    pub fn scroll_insets(&self, id: &str) -> [f32; 4] {
        self.host_scroll.insets.get(id).copied().unwrap_or([0.; 4])
    }
    /// Let the host draw switches and sliders as platform controls (iOS
    /// `UISwitch`, `UISlider`) over their laid-out boxes. Volt still lays them
    /// out and draws a switch's label; values arrive as accessibility actions.
    pub fn set_native_controls(&mut self, native: bool) {
        self.native_controls = native;
    }
    pub fn native_controls(&self) -> bool {
        self.native_controls
    }
    /// Move scroll view `id` to a platform scroll view's position, in logical
    /// points. A position past either end (a bounce) draws the content that far
    /// beyond it, up to the view's own size, without changing the stored offset.
    pub fn set_scroll_position(&mut self, id: &str, position: [f32; 2]) -> bool {
        if !position.iter().all(|v| v.is_finite()) {
            return false;
        }
        let Some(b) = self
            .boxes
            .iter()
            .find(|b| b.id == id && b.scroll.is_some() && self.scope_allows_id(&b.id))
        else {
            return false;
        };
        let axes = b.scroll.map_or([false; 2], |m| m.axes());
        let (max, current) = (b.scroll_max, b.scroll_offset);
        let size = [
            b.bounds.bounds()[2] / self.scale,
            b.bounds.bounds()[3] / self.scale,
        ];
        let before = self.scroll_offsets.get(id).copied().unwrap_or(current);
        let (mut offset, mut over) = (before, [0.; 2]);
        for a in 0..2 {
            if axes[a] {
                offset[a] = position[a].clamp(0., max[a]);
                over[a] = (position[a] - offset[a]).clamp(-size[a], size[a]);
            }
        }
        let over_before = self
            .host_scroll
            .overscroll
            .get(id)
            .copied()
            .unwrap_or([0.; 2]);
        if offset == before && over == over_before {
            return false;
        }
        self.scroll_offsets.insert(id.to_owned(), offset);
        if over == [0.; 2] {
            self.host_scroll.overscroll.remove(id);
        } else {
            self.host_scroll.overscroll.insert(id.to_owned(), over);
        }
        let turned = self.note_scroll(id, before[1], offset[1]);
        if turned || over != over_before || !self.shift_scrolled(id, before, offset) {
            self.invalidate_layout();
        }
        true
    }
    /// Track scroll view `id`'s direction for things that hide with it.
    /// Returns true when they should slide in or out.
    fn note_scroll(&mut self, id: &str, before: f32, after: f32) -> bool {
        let Some(trend) = self.scroll_trends.get_mut(id) else {
            return false;
        };
        let max = self
            .layout_boxes
            .iter()
            .find(|b| b.id == id)
            .map_or(f32::MAX, |b| b.scroll_max[1]);
        trend.note(before, after, max)
    }
    /// Element `id` sits inside one that drags (`drag_motion`), such as a
    /// sheet: a platform scroll view there lets a downward drag that starts
    /// at its top move the sheet instead of bouncing.
    pub fn in_draggable(&self, id: &str) -> bool {
        let Some(mut i) = self.boxes.iter().position(|b| b.id == id) else {
            return false;
        };
        loop {
            if self.boxes[i].effects.drag_motion.is_some() {
                return true;
            }
            let depth = self.boxes[i].depth;
            if depth == 0 {
                return false;
            }
            match self.boxes[..i].iter().rposition(|b| b.depth == depth - 1) {
                Some(parent) => i = parent,
                None => return false,
            }
        }
    }
    /// The colour showing behind `id` and the corner radius (physical) of
    /// what paints it: its own background, or the nearest mostly opaque
    /// ancestor's. A host's native text editor matches it to blend in.
    pub fn backdrop(&self, id: &str) -> Option<([f32; 4], f32)> {
        let theme = self.input_theme.borrow();
        let mut i = self.boxes.iter().position(|b| b.id == id)?;
        loop {
            let style = &self.boxes[i].style;
            // Theme colours (`@base-200`) resolve here, as they do to paint.
            let fill = style.color_specs[1]
                .as_deref()
                .and_then(|spec| theme.resolve(spec))
                .map(|mut c| {
                    c[3] *= style.background_opacity;
                    c
                });
            if let Some(c) = fill.filter(|c| c[3] > 0.5) {
                return Some((c, style.radius.unwrap_or(0.)));
            }
            let depth = self.boxes[i].depth;
            if depth == 0 {
                return None;
            }
            i = self.boxes[..i].iter().rposition(|b| b.depth == depth - 1)?;
        }
    }
    /// Bounds (physical) of elements a finger drags sideways, such as rows
    /// with swipe actions: a host pauses its own sideways gestures there.
    pub fn sideways_drags(&self) -> Vec<[f32; 4]> {
        self.boxes
            .iter()
            .filter(|b| b.layout_visible && b.enabled)
            .filter(|b| b.effects.drag_motion.is_some_and(|m| m.moves_sideways()))
            .map(|b| b.clip.bounds())
            .collect()
    }
    /// Embed slots (such as [`video_player`](crate::ui::video_player)) after
    /// the latest layout, in paint order, in logical points. A host places a
    /// platform view over each visible one and hides or removes the rest;
    /// see [`embed`](super::embed).
    pub fn embeds(&self) -> Vec<super::embed::EmbedFrame> {
        if !self.boxes.iter().any(|b| b.embed.is_some()) {
            return Vec::new();
        }
        #[cfg(feature = "rust-ui")]
        let covered = self.overlay_active() || !self.overlays.visible_tooltips.is_empty();
        #[cfg(not(feature = "rust-ui"))]
        let covered = false;
        let scale = if self.scale > 0. { self.scale } else { 1. };
        let theme = self.input_theme.borrow();
        let motion = self.motion.borrow();
        let mut ancestors: Vec<(usize, f32, bool)> = Vec::new();
        let mut autoplay_claimed = false;
        self.boxes
            .iter()
            .enumerate()
            .filter_map(|(index, b)| {
                while ancestors
                    .last()
                    .is_some_and(|(depth, _, _)| *depth >= b.depth)
                {
                    ancestors.pop();
                }
                let (parent_opacity, parent_blocked) = ancestors
                    .last()
                    .map_or((1., false), |(_, opacity, blocked)| (*opacity, *blocked));
                let target = visual_target(b, self.state_for_box(b), &theme, scale).opacity;
                let opacity =
                    parent_opacity * motion.embed_opacity(b, target) * b.ext.pulse.unwrap_or(1.);
                let radii = b.radii(scale);
                let blocked = parent_blocked
                    || b.ext.masked
                    || b.ext.mask.is_some()
                    || b.effects.blend != crate::graphics::BlendMode::Normal
                    || b.effects.inert
                    || !b.enabled
                    || (b.embed.is_some() && radii.iter().any(|r| *r != radii[0]))
                    || b.content_clip.as_ref().is_some_and(|clip| match clip {
                        ClipRegion::Rounded { radii, .. } => {
                            if b.embed.is_some() {
                                radii.iter().any(|r| *r != radii[0])
                            } else {
                                radii.iter().any(|r| *r > 0.)
                            }
                        }
                        _ => true,
                    });
                ancestors.push((b.depth, opacity, blocked));
                let mut content = b.embed.clone()?;
                let transform = self.world_transform(b);
                let bounds = transform.bounds(b.bounds.bounds());
                let visible_bounds = self
                    .clipped_world_bounds(b)
                    .map_or([bounds[0], bounds[1], 0., 0.], |r| r.bounds());
                // Native rectangles cannot reproduce rotations, skew, masks
                // or group alpha. Leave the correctly painted fallback there.
                let axis_aligned = transform.0[1].abs() < 1e-8
                    && transform.0[2].abs() < 1e-8
                    && transform.0[0] > 0.
                    && (transform.0[0] - transform.0[3]).abs() < 1e-8;
                let mut visible = !covered
                    && !blocked
                    && opacity >= 0.9999
                    && axis_aligned
                    && !b.departing
                    && visible_bounds[2] >= 1.
                    && visible_bounds[3] >= 1.;
                if let super::embed::Embed::Video {
                    source: super::embed::VideoSource::YouTube { .. },
                    options,
                } = &mut content
                {
                    // A clipped OS WebView changes the player's viewport. Use
                    // the fallback until the full compliant viewport fits;
                    // this also exceeds YouTube's >half-visible autoplay gate.
                    let full = bounds
                        .iter()
                        .zip(visible_bounds.iter())
                        .all(|(a, b)| (a - b).abs() < 0.01);
                    visible &= full && bounds[2] / scale >= 200. && bounds[3] / scale >= 200.;
                    if options.autoplay && visible {
                        options.autoplay = !autoplay_claimed;
                        autoplay_claimed = true;
                    }
                }
                Some(super::embed::EmbedFrame {
                    id: b.id.clone(),
                    fallback_ids: std::iter::once(b.id.clone())
                        .chain(
                            self.boxes[index + 1..]
                                .iter()
                                .take_while(|child| child.depth > b.depth)
                                .map(|child| child.id.clone()),
                        )
                        .collect(),
                    content,
                    bounds: bounds.map(|v| v / scale),
                    visible_bounds: visible_bounds.map(|v| v / scale),
                    radius: radii[0] * transform.0[0].abs() as f32 / scale,
                    visible,
                })
            })
            .collect()
    }
    /// How far a dragged element (`drag_motion`) sits from its place right
    /// now, in points: zero once it has settled.
    pub fn drag_offset(&self, id: &str) -> [f32; 2] {
        self.motion.borrow().gesture_offset(id)
    }
    /// Whether things following scroll view `id` are slid away.
    pub fn scroll_hidden(&self, id: &str) -> bool {
        self.scroll_trends.get(id).is_some_and(|t| t.hidden)
    }
    /// Slide boxes that hide with a scroll view below `bottom` (physical)
    /// while it hides them. They keep their place in the tree, so a layout
    /// animation carries them out and back, and screen readers still reach
    /// them. Keyboard focus inside one keeps it in view.
    fn hide_followers(&mut self, boxes: &mut [LayoutBox], bottom: f32) {
        let followed: std::collections::BTreeSet<&str> = boxes
            .iter()
            .filter_map(|b| b.ext.hides_with.as_deref())
            .collect();
        self.scroll_trends
            .retain(|id, _| followed.contains(id.as_str()));
        for id in followed {
            self.scroll_trends.entry(id.to_owned()).or_default();
        }
        let focus = self.focused.clone().filter(|_| self.keyboard.is_some());
        for i in 0..boxes.len() {
            let Some(id) = boxes[i].ext.hides_with.as_deref() else {
                continue;
            };
            if !self.scroll_trends.get(id).is_some_and(|t| t.hidden) {
                continue;
            }
            let depth = boxes[i].depth;
            let end = boxes[i + 1..]
                .iter()
                .position(|b| b.depth <= depth)
                .map_or(boxes.len(), |n| i + 1 + n);
            if focus
                .as_ref()
                .is_some_and(|f| boxes[i..end].iter().any(|b| &b.id == f))
            {
                continue;
            }
            let d = [0., (bottom - boxes[i].bounds.bounds()[1]).max(0.)];
            if d[1] > 0. && translate_box(&mut boxes[i], d) {
                translate_descendants(&mut boxes[..end], i, d);
            }
        }
    }
    /// What the keys scroll at a point (physical pixels), in logical pixels:
    /// a line, and a page (the innermost scroll view's height less a line).
    /// Native hosts send arrows and Page Up/Down that no control took here.
    pub fn key_scroll_steps(&self, x: f32, y: f32) -> [f32; 2] {
        const LINE: f32 = 40.;
        let page = self
            .boxes
            .iter()
            .rev()
            .find(|b| {
                b.scroll.is_some()
                    && self.scope_allows_id(&b.id)
                    && b.clip.contains(x, y)
                    && self.hit_bounds(b, x, y)
            })
            .map_or(LINE * 10., |b| {
                (b.bounds.bounds()[3] / self.scale - LINE).max(LINE)
            });
        [LINE, page]
    }
    /// Pointer is physical pixels; delta is logical pixels, positive toward end.
    /// Unconsumed deltas bubble from the topmost scroll view to its ancestors.
    pub fn scroll_at(&mut self, x: f32, y: f32, mut delta: [f32; 2]) -> bool {
        if !delta.iter().all(|v| v.is_finite() && v.abs() <= 16_384.) {
            return false;
        }
        #[cfg(feature = "rust-ui")]
        let mut changed = self.editor_scroll_at(x, y, &mut delta);
        #[cfg(feature = "rust-ui")]
        {
            changed |= self.code_view_scroll_at(x, y, &mut delta);
        }
        #[cfg(not(feature = "rust-ui"))]
        let mut changed = false;
        let Some(mut index) = self.boxes.iter().rposition(|b| {
            self.scope_allows_id(&b.id)
                && !b.effects.scroll_passthrough
                && (!self.portal_passthrough(&b.id))
                && self.hit_clip(b, x, y)
                && self.hit_rounded(b, x, y)
        }) else {
            return changed;
        };
        let mut moved: Vec<(String, [f32; 2], [f32; 2])> = vec![];
        loop {
            let b = &self.boxes[index];
            if !self.scope_allows_id(&b.id) {
                break;
            }
            if let Some(mode) = b.scroll {
                let axes = mode.axes();
                let offset = self
                    .scroll_offsets
                    .entry(b.id.clone())
                    .or_insert(b.scroll_offset);
                let before = *offset;
                for axis in 0..2 {
                    if axes[axis] {
                        let old = offset[axis];
                        offset[axis] = (old + delta[axis]).clamp(0., b.scroll_max[axis]);
                        delta[axis] -= offset[axis] - old;
                        changed |= old != offset[axis];
                    }
                }
                if *offset != before {
                    moved.push((b.id.clone(), before, *offset));
                }
            }
            if self.boxes[index].depth == 0 {
                break;
            }
            let depth = self.boxes[index].depth - 1;
            let Some(parent) = self.boxes[..index].iter().rposition(|b| b.depth == depth) else {
                break;
            };
            index = parent;
        }
        if changed {
            let mut turned = false;
            for (id, before, after) in &moved {
                turned |= self.note_scroll(id, before[1], after[1]);
            }
            // Scrolling moves boxes but never resizes them: shift the
            // scrolled subtrees in place instead of a full layout pass.
            if turned
                || !moved
                    .iter()
                    .all(|(id, before, after)| self.shift_scrolled(id, *before, *after))
            {
                self.invalidate_layout();
            }
            self.cancel_input();
        }
        changed
    }
    /// Move the descendants of scroll view `id` from offset `before` to
    /// `after` (logical) and recompute their clips, regions and visibility
    /// exactly as `place` derives them. Returns false, leaving the full
    /// layout to run, when the layout is stale or something besides plain
    /// boxes depends on the offset (open overlays, virtual lists). Editor
    /// geometry is relative to its box, so it survives the shift.
    fn shift_scrolled(&mut self, id: &str, before: [f32; 2], after: [f32; 2]) -> bool {
        if self.cache.is_none() {
            return false;
        }
        #[cfg(feature = "rust-ui")]
        if !self.visible_overlay_nodes().is_empty() {
            // Overlay anchors are placed after the main tree.
            return false;
        }
        let Some(start) = self.layout_boxes.iter().position(|b| b.id == id) else {
            return false;
        };
        let depth = self.layout_boxes[start].depth;
        let end = self.layout_boxes[start + 1..]
            .iter()
            .position(|b| b.depth <= depth)
            .map_or(self.layout_boxes.len(), |n| start + 1 + n);
        if self.layout_boxes[start..end]
            .iter()
            .any(|b| b.virtual_list.is_some())
        {
            return false;
        }
        let s = self.scale;
        let d = [(before[0] - after[0]) * s, (before[1] - after[1]) * s];
        self.layout_boxes[start].scroll_offset = after;
        if !translate_descendants(&mut self.layout_boxes[..end], start, d) {
            return false;
        }
        self.motion
            .get_mut()
            .geometry
            .translate(&self.layout_boxes[start + 1..end], d);
        self.boxes = self
            .layout_boxes
            .iter()
            .filter(|b| b.layout_visible || self.has_transforms)
            .cloned()
            .collect();
        self.rebuild_transform_index();
        let motion = self.motion.get_mut();
        motion
            .geometry
            .reconcile(&self.boxes, motion.now, self.scale, motion.reduced);
        motion.reconcile(&self.boxes);
        #[cfg(feature = "rust-ui")]
        self.refresh_motion_visibility();
        self.hovered = None;
        self.visual_hover.clear();
        true
    }
    /// The cursor for the pointer at physical `x`, `y`: the nearest explicit
    /// `.cursor(..)` on the topmost element or its ancestors, otherwise a
    /// default from what is there — pointer over enabled clickable controls,
    /// I-beam over editable text, resize arrows over split handles.
    pub fn cursor_at(&self, x: f32, y: f32) -> super::extras::Cursor {
        use super::extras::Cursor;
        // A divider drag keeps its resize cursor even when the pointer runs
        // ahead of the handle.
        #[cfg(feature = "rust-ui")]
        if let Some(handle) = self
            .split_capture
            .as_ref()
            .and_then(|c| self.boxes.iter().find(|b| b.id == c.handle))
        {
            let [_, _, w, h] = handle.bounds.bounds();
            return if w < h {
                Cursor::ResizeColumn
            } else {
                Cursor::ResizeRow
            };
        }
        #[cfg(feature = "rust-ui")]
        if self.code_scrollbar_at(x, y) {
            return Cursor::Default;
        }
        // Start from the control that would receive the press (as hover
        // does), so full-window passthrough layers such as toast stacks do
        // not hide the cursor of what lies beneath them.
        let hit = self
            .hit(x, y)
            .and_then(|id| self.boxes.iter().rposition(|b| b.id == id));
        if hit.is_none() && self.link_at(x, y).is_some() {
            return Cursor::Pointer;
        }
        let Some(mut index) = hit.or_else(|| {
            self.boxes.iter().rposition(|b| {
                self.scope_allows_id(&b.id)
                    && !self.portal_passthrough(&b.id)
                    && self.hit_clip(b, x, y)
                    && self.hit_rounded(b, x, y)
            })
        }) else {
            return Cursor::Default;
        };
        let mut fallback = None;
        loop {
            let b = &self.boxes[index];
            if let Some(cursor) = b.ext.cursor {
                return cursor;
            }
            if fallback.is_none() && interactive_box(b) {
                fallback = Some(if !b.enabled {
                    Cursor::Default
                } else if b.editor.as_ref().is_some_and(|e| !e.read_only) {
                    Cursor::Text
                } else if b.split_handle.is_some() {
                    if b.bounds.bounds()[2] < b.bounds.bounds()[3] {
                        Cursor::ResizeColumn
                    } else {
                        Cursor::ResizeRow
                    }
                } else if b.editor.is_some() {
                    Cursor::Text
                } else {
                    Cursor::Pointer
                });
            }
            if b.depth == 0 {
                break;
            }
            let depth = b.depth - 1;
            let Some(parent) = self.boxes[..index].iter().rposition(|b| b.depth == depth) else {
                break;
            };
            index = parent;
        }
        fallback.unwrap_or(Cursor::Default)
    }
    /// The same colour syntax the painter accepts must also block input.
    /// A transparent positioning wrapper is not a surface; an enabled or
    /// disabled control still owns its rectangle even with no painted fill.
    fn input_surface(&self, b: &LayoutBox) -> bool {
        if interactive_box(b) {
            return true;
        }
        #[cfg(feature = "rust-ui")]
        if b.on_drag.is_some() || b.on_pointer.is_some() || b.effects.drag_motion.is_some() {
            return true;
        }
        let theme = self.input_theme.borrow();
        let visible = |index: usize| {
            b.style.color_specs[index]
                .as_deref()
                .and_then(|spec| theme.resolve(spec))
                .is_some_and(|color| color[3] > 0.)
        };
        (b.style.background_opacity > 0. && visible(1))
            || (b.style.border_width.is_some_and(|w| w > 0.) && visible(2))
    }
    /// A grip owns its declared rectangle, not just its rounded decoration.
    /// Ancestor clips still constrain it in the callers, as for other input.
    fn input_contains(&self, b: &LayoutBox, x: f32, y: f32) -> bool {
        #[cfg(feature = "rust-ui")]
        if b.on_drag.is_some() || b.on_pointer.is_some() || b.effects.drag_motion.is_some() {
            return self.hit_bounds(b, x, y);
        }
        self.hit_rounded(b, x, y)
    }
    /// Layout boxes are in paint/preorder. Only a later *separate* subtree
    /// can cover a target: a button's own painted children must not block it.
    fn input_occluded(&self, index: usize, x: f32, y: f32) -> bool {
        let depth = self.boxes[index].depth;
        self.boxes[index + 1..]
            .iter()
            .skip_while(|b| b.depth > depth)
            .any(|b| {
                self.scope_allows_id(&b.id)
                    && !self.portal_passthrough(&b.id)
                    && self.hit_clip(b, x, y)
                    && self.input_contains(b, x, y)
                    && self.input_surface(b)
            })
    }
    #[cfg(feature = "native")]
    pub(crate) fn pointer_click_target(&self, x: f32, y: f32) -> Option<String> {
        self.hit(x, y)
    }
    fn hit(&self, x: f32, y: f32) -> Option<String> {
        let index = self.boxes.iter().rposition(|b| {
            self.scope_allows_id(&b.id)
                && interactive_box(b)
                && b.enabled
                && !self.portal_passthrough(&b.id)
                && self.hit_clip(b, x, y)
                && self.hit_rounded(b, x, y)
        })?;
        let target = &self.boxes[index];
        // Decorated buttons intentionally place passive painted glyphs over
        // their hit rectangle. Do not change that established composite
        // control contract. Text/code surfaces, unlike buttons, must not
        // acquire focus or capture a selection through a floating surface.
        #[cfg(feature = "rust-ui")]
        let text_surface = target.editor.is_some() || target.ext.code.is_some();
        #[cfg(not(feature = "rust-ui"))]
        let text_surface = target.editor.is_some();
        (!text_surface || !self.input_occluded(index, x, y)).then(|| target.id.clone())
    }
    /// The rich text link under the point, when the topmost box there is a
    /// text with a link run at that position: (text box id, span index).
    fn link_at(&self, x: f32, y: f32) -> Option<(String, usize)> {
        let b = self.boxes.iter().rev().find(|b| {
            self.scope_allows_id(&b.id)
                && !self.portal_passthrough(&b.id)
                && self.hit_clip(b, x, y)
                && self.hit_rounded(b, x, y)
        })?;
        let [bx, by, _, _] = b.bounds.bounds();
        let [x, y] = self.input_point(b, x, y)?;
        b.ext
            .links
            .iter()
            .find(|(_, [lx, ly, w, h])| {
                x >= bx + lx && x < bx + lx + w && y >= by + ly && y < by + ly + h
            })
            .map(|(span, _)| (b.id.clone(), *span))
    }
    /// The text box under the pointer's hovered link run, if any.
    pub(crate) fn hovered_link_span(&self, id: &str) -> Option<usize> {
        self.hovered_link
            .as_ref()
            .filter(|(box_id, _)| box_id == id)
            .map(|(_, span)| *span)
    }
    fn visual_hover_at(&self, x: f32, y: f32, hit: Option<&str>) -> BTreeSet<String> {
        let mut result = BTreeSet::new();
        let index = hit
            .and_then(|id| self.boxes.iter().position(|b| b.id == id))
            .or_else(|| {
                self.boxes.iter().rposition(|b| {
                    (!self.portal_passthrough(&b.id))
                        && self.hit_clip(b, x, y)
                        && self.hit_rounded(b, x, y)
                })
            });
        let Some(mut index) = index else {
            return result;
        };
        loop {
            let b = &self.boxes[index];
            let s = &b.effects.states[0];
            if b.enabled
                && !interactive_box(b)
                && (s.color.is_some()
                    || s.background.is_some()
                    || s.border_color.is_some()
                    || s.border_width.is_some()
                    || s.opacity.is_some()
                    || s.shadow.is_some()
                    || s.glow.is_some())
            {
                result.insert(b.id.clone());
            }
            if b.depth == 0 {
                break;
            }
            let depth = b.depth - 1;
            let Some(parent) = self.boxes[..index].iter().rposition(|b| b.depth == depth) else {
                break;
            };
            index = parent;
        }
        // Rich linked content may be a descendant of its activation target
        // (e.g. a selectable row) or cover a passive review diamond. Find the
        // top painted leaf independently; do not change legacy hover ancestry.
        if !self.hover_peers.is_empty() {
            let mut leaf = self.boxes.iter().rposition(|b| {
                self.scope_allows_id(&b.id)
                    && !self.portal_passthrough(&b.id)
                    && !b.effects.scroll_passthrough
                    && self.hit_clip(b, x, y)
                    && self.hit_rounded(b, x, y)
            });
            while let Some(index) = leaf {
                let b = &self.boxes[index];
                if let Some(peers) = b
                    .hover_link
                    .as_ref()
                    .filter(|_| b.enabled && self.scope_allows_id(&b.id))
                    .and_then(|key| self.hover_peers.get(key))
                {
                    result.extend(peers.iter().filter(|id| self.scope_allows_id(id)).cloned());
                    break;
                }
                leaf = b
                    .depth
                    .checked_sub(1)
                    .and_then(|depth| self.boxes[..index].iter().rposition(|p| p.depth == depth));
            }
        }
        result
    }
    /// Full input adapter for controls which dispatch continuously (sliders).
    #[cfg(feature = "rust-ui")]
    pub fn pointer_move_outcome<C>(
        &mut self,
        x: f32,
        y: f32,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        if self.scrollbar_capture.is_some() {
            let changed = self.scrollbar_pointer_move(x, y);
            let activated = self.dispatch_virtual_windows(handlers, context)?;
            return Ok(InputOutcome { changed, activated });
        }
        if let Some(capture) = self.drag_capture.clone() {
            let offset = [
                (capture.inverse.point([x, y])[0] - capture.inverse.point(capture.origin)[0])
                    / self.scale,
                (capture.inverse.point([x, y])[1] - capture.inverse.point(capture.origin)[1])
                    / self.scale,
            ];
            let surface = self
                .boxes
                .iter()
                .find(|b| {
                    b.id == capture.id
                        && b.enabled
                        && b.on_drag == capture.action
                        && b.on_pointer == capture.pointer
                })
                .map(|b| b.bounds.bounds());
            let valid = self.scope_allows_id(&capture.id) && surface.is_some();
            if !valid || !offset.iter().all(|v| v.is_finite()) {
                self.drag_capture = None;
                return Ok(InputOutcome {
                    changed: true,
                    activated: false,
                });
            }
            if capture.tap && offset[0].hypot(offset[1]) >= TAP_SLOP && self.capture.is_some() {
                // It moved: a drag now, not a tap.
                self.capture = None;
            }
            self.motion.get_mut().gesture_move(&capture.id, offset);
            if let Some(action) = &capture.action {
                handlers
                    .dispatch(
                        action,
                        Event::ContextRequested {
                            x_bits: offset[0].to_bits(),
                            y_bits: offset[1].to_bits(),
                        },
                        context,
                    )
                    .map_err(|e| DocumentError(e.to_string()))?;
            }
            if let (Some(pointer), Some([bx, by, _, _])) = (&capture.pointer, surface) {
                let [px, py] = capture.inverse.point([x, y]);
                let at = [(px - bx) / self.scale, (py - by) / self.scale];
                let mut event = Pointer::new(PointerPhase::Drag, at, self.pointer_modifiers);
                event.offset = offset;
                handlers
                    .dispatch_pointer(pointer, event, context)
                    .map_err(|e| DocumentError(e.to_string()))?;
            }
            return Ok(InputOutcome {
                changed: true,
                activated: capture.action.is_some() || capture.pointer.is_some(),
            });
        }
        if let Some(outcome) = self.split_pointer_move(x, y, handlers, context)? {
            return Ok(outcome);
        }
        if let Some(outcome) = self.slider_pointer_move(x, y, handlers, context)? {
            return Ok(outcome);
        }
        let changed = self.pointer_move(x, y);
        let activated = self.pointer_hover(Some([x, y]), handlers, context)?;
        Ok(InputOutcome {
            changed: changed || activated,
            activated,
        })
    }
    #[cfg(feature = "rust-ui")]
    pub fn pointer_down_outcome<C>(
        &mut self,
        x: f32,
        y: f32,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        self.cancel_pointer_captures();
        if let Some(changed) = self.overlay_pointer_down(x, y) {
            return Ok(InputOutcome {
                changed,
                activated: false,
            });
        }
        if self.scrollbar_pointer_down(x, y) {
            let activated = self.dispatch_virtual_windows(handlers, context)?;
            return Ok(InputOutcome {
                changed: true,
                activated,
            });
        }
        if let Some(outcome) = self.split_pointer_down(x, y, handlers, context)? {
            self.sync_tooltip_visibility();
            return Ok(outcome);
        }
        if let Some(outcome) = self.slider_pointer_down(x, y, handlers, context)? {
            self.sync_tooltip_visibility();
            return Ok(outcome);
        }
        // A drag grip: the topmost container under the press that reports
        // drags, unless a control inside it takes the press. A grip that is
        // itself the control (a swipeable row) both drags and taps.
        let hit = self.hit(x, y);
        let tappable = hit.as_ref().is_some_and(|id| {
            self.boxes
                .iter()
                .any(|b| &b.id == id && b.effects.drag_motion.is_some())
        });
        if hit.is_none() || tappable {
            let grip = self.boxes.iter().enumerate().rev().find_map(|(index, b)| {
                if tappable && Some(&b.id) != hit.as_ref() {
                    return None;
                }
                ((b.on_drag.is_some() || b.on_pointer.is_some() || b.effects.drag_motion.is_some())
                    && b.enabled
                    && self.scope_allows_id(&b.id)
                    && !self.portal_passthrough(&b.id)
                    && self.hit_clip(b, x, y)
                    && self.input_contains(b, x, y)
                    && !self.input_occluded(index, x, y))
                .then_some(b)
            });
            if let Some(b) = grip {
                let capture = DragCapture {
                    id: b.id.clone(),
                    kind: b.kind,
                    action: b.on_drag.clone(),
                    pointer: b.on_pointer.clone(),
                    origin: [x, y],
                    inverse: self.world_transform(b).inverse().unwrap_or_default(),
                    end: b.on_drag_end.clone(),
                    tap: tappable,
                };
                let activated = b.on_drag_start.is_some()
                    || b.on_drag_from.is_some()
                    || b.on_pointer.is_some()
                    || b.on_drag.is_some();
                self.motion.borrow_mut().gesture_begin(&b.id);
                if let Some(start) = &b.on_drag_start {
                    handlers
                        .dispatch(start, Event::Activate, context)
                        .map_err(|e| DocumentError(e.to_string()))?;
                }
                if let Some(from) = &b.on_drag_from {
                    let [bx, by, _, _] = b.bounds.bounds();
                    handlers
                        .dispatch(
                            from,
                            Event::ContextRequested {
                                x_bits: ((capture.inverse.point([x, y])[0] - bx) / self.scale)
                                    .to_bits(),
                                y_bits: ((capture.inverse.point([x, y])[1] - by) / self.scale)
                                    .to_bits(),
                            },
                            context,
                        )
                        .map_err(|e| DocumentError(e.to_string()))?;
                }
                if let Some(pointer) = &b.on_pointer {
                    let [bx, by, _, _] = b.bounds.bounds();
                    let [px, py] = capture.inverse.point([x, y]);
                    let at = [(px - bx) / self.scale, (py - by) / self.scale];
                    let mut event = Pointer::new(PointerPhase::Press, at, self.press_modifiers);
                    event.clicks = self.press_clicks;
                    handlers
                        .dispatch_pointer(pointer, event, context)
                        .map_err(|e| DocumentError(e.to_string()))?;
                }
                if let Some(action) = &capture.action {
                    handlers
                        .dispatch(
                            action,
                            Event::ContextRequested {
                                x_bits: 0f32.to_bits(),
                                y_bits: 0f32.to_bits(),
                            },
                            context,
                        )
                        .map_err(|e| DocumentError(e.to_string()))?;
                }
                if tappable {
                    // Also an ordinary press, released as a click unless the
                    // finger moves away first.
                    self.pointer_down(x, y);
                    self.drag_capture = Some(capture);
                    return Ok(InputOutcome {
                        changed: true,
                        activated,
                    });
                }
                // The surface owns the pointer now; it is not hovered.
                self.hover_surface = None;
                self.drag_capture = Some(capture);
                // A press on a grip is a press on blank space: it ends text
                // editing and moves focus off any control, so application
                // keys (`on_key_press`) reach a canvas again at once.
                self.ime_cancel();
                self.focused = None;
                self.focus_visible = false;
                self.keyboard = None;
                return Ok(InputOutcome {
                    changed: true,
                    activated,
                });
            }
        }
        Ok(InputOutcome {
            changed: self.pointer_down(x, y),
            activated: false,
        })
    }
    pub fn pointer_move(&mut self, x: f32, y: f32) -> bool {
        if self.scrollbar_capture.is_some() {
            return self.scrollbar_pointer_move(x, y);
        }
        #[cfg(feature = "rust-ui")]
        let editing_changed = self.editor_pointer_drag(x, y);
        #[cfg(not(feature = "rust-ui"))]
        let editing_changed = false;
        let next = self.hit(x, y);
        let visual = self.visual_hover_at(x, y, next.as_deref());
        let link = if next.is_none() {
            self.link_at(x, y)
        } else {
            None
        };
        let changed = editing_changed
            || next != self.hovered
            || visual != self.visual_hover
            || link != self.hovered_link;
        self.hovered = next;
        self.hovered_link = link;
        self.visual_hover = visual;
        #[cfg(feature = "rust-ui")]
        let changed = self.tooltip_pointer(Some([x, y])) || changed;
        changed
    }
    /// Hosts report the modifiers held now, so a pointer surface's drags,
    /// wheel and pinch events carry them. Re-send the pointer position while
    /// a surface is captured to tell it a modifier changed mid-drag.
    #[cfg(feature = "rust-ui")]
    pub fn set_pointer_modifiers(&mut self, modifiers: InputModifiers) {
        self.pointer_modifiers = modifiers;
    }
    /// A pointer surface or drag grip has the pointer captured.
    #[cfg(feature = "rust-ui")]
    pub fn pointer_dragging(&self) -> bool {
        self.drag_capture.is_some()
    }
    /// The topmost pointer surface under a point, as the input rules for
    /// grips decide it (clipping, modal scope, later siblings covering it).
    #[cfg(feature = "rust-ui")]
    fn pointer_surface_at(&self, x: f32, y: f32) -> Option<(String, String, [f32; 4])> {
        self.boxes.iter().enumerate().rev().find_map(|(index, b)| {
            let name = b.on_pointer.as_ref()?;
            (b.enabled
                && self.scope_allows_id(&b.id)
                && !self.portal_passthrough(&b.id)
                && self.hit_clip(b, x, y)
                && self.input_contains(b, x, y)
                && !self.input_occluded(index, x, y))
            .then(|| (b.id.clone(), name.clone(), b.bounds.bounds()))
        })
    }
    /// Tell the surface under the pointer it is hovered (or the one left
    /// behind that it no longer is). Controls inside a surface keep their
    /// own hover; the surface hears nothing while one is under the pointer.
    #[cfg(feature = "rust-ui")]
    fn pointer_hover<C>(
        &mut self,
        at: Option<[f32; 2]>,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        if self.drag_capture.is_some() {
            return Ok(false);
        }
        let target = at.and_then(|[x, y]| {
            if self.hit(x, y).is_some() {
                return None;
            }
            self.pointer_surface_at(x, y)
        });
        let mut activated = false;
        if let Some(old) = self.hover_surface.clone() {
            if target.as_ref().map(|t| &t.0) != Some(&old) {
                self.hover_surface = None;
                if let Some(b) = self.boxes.iter().find(|b| b.id == old) {
                    if let Some(name) = b.on_pointer.clone() {
                        let local = at.map_or([0.; 2], |[x, y]| self.surface_local(&b.id, x, y));
                        let event =
                            Pointer::new(PointerPhase::Leave, local, self.pointer_modifiers);
                        handlers
                            .dispatch_pointer(&name, event, context)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        activated = true;
                    }
                }
            }
        }
        if let (Some((id, name, _)), Some([x, y])) = (target, at) {
            let local = self.surface_local(&id, x, y);
            let event = Pointer::new(PointerPhase::Hover, local, self.pointer_modifiers);
            handlers
                .dispatch_pointer(&name, event, context)
                .map_err(|e| DocumentError(e.to_string()))?;
            self.hover_surface = Some(id);
            activated = true;
        }
        Ok(activated)
    }
    /// A wheel or pinch over a pointer surface goes to it; None when there
    /// is no surface under the point, so the content scrolls as usual.
    #[cfg(feature = "rust-ui")]
    #[allow(clippy::too_many_arguments)]
    fn surface_gesture<C>(
        &mut self,
        x: f32,
        y: f32,
        phase: PointerPhase,
        delta: [f32; 2],
        zoom: f32,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<Option<InputOutcome>, DocumentError> {
        if self.overlay_active() {
            return Ok(None);
        }
        let Some((id, name, _)) = self.pointer_surface_at(x, y) else {
            return Ok(None);
        };
        if phase == PointerPhase::Wheel
            && self
                .boxes
                .iter()
                .any(|b| b.id == id && b.effects.wheel_passthrough)
        {
            return Ok(None);
        }
        let at = self.surface_local(&id, x, y);
        let mut event = Pointer::new(phase, at, self.pointer_modifiers);
        event.delta = delta;
        event.zoom = zoom;
        handlers
            .dispatch_pointer(&name, event, context)
            .map_err(|e| DocumentError(e.to_string()))?;
        Ok(Some(InputOutcome {
            changed: true,
            activated: true,
        }))
    }
    /// A trackpad pinch at a physical point: `zoom` is the change in
    /// magnification (0.1 for 10% larger). Only pointer surfaces use it.
    #[cfg(feature = "rust-ui")]
    pub fn pinch_outcome<C>(
        &mut self,
        x: f32,
        y: f32,
        zoom: f32,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        if !zoom.is_finite() {
            return Ok(InputOutcome::default());
        }
        Ok(self
            .surface_gesture(x, y, PointerPhase::Pinch, [0.; 2], zoom, handlers, context)?
            .unwrap_or_default())
    }
    /// The pointer left the window: clear hover and tell a hovered pointer
    /// surface it was left.
    #[cfg(feature = "rust-ui")]
    pub fn pointer_leave_outcome<C>(
        &mut self,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        let changed = self.pointer_leave();
        let activated = self.pointer_hover(None, handlers, context)?;
        Ok(InputOutcome {
            changed: changed || activated,
            activated,
        })
    }
    pub fn pointer_leave(&mut self) -> bool {
        // Do not short-circuit takes: physical link and linked peer states must
        // both clear even when an interactive control was hovered.
        let changed = self.hovered.take().is_some()
            | !self.visual_hover.is_empty()
            | self.hovered_link.take().is_some();
        self.visual_hover.clear();
        #[cfg(feature = "rust-ui")]
        let changed = self.tooltip_pointer(None) || changed;
        changed
    }
    pub fn pointer_down(&mut self, x: f32, y: f32) -> bool {
        #[cfg(feature = "rust-ui")]
        {
            self.capture_modifiers = InputModifiers::default();
            self.capture_clicks = 1;
        }
        if self.scrollbar_pointer_down(x, y) {
            return true;
        }
        #[cfg(feature = "rust-ui")]
        self.ime_cancel();
        #[cfg(feature = "rust-ui")]
        {
            if let Some(changed) = self.overlay_pointer_down(x, y) {
                return changed;
            }
            if self.editor_pointer_down(x, y, false) {
                return true;
            }
        }
        let hover_changed = self.pointer_move(x, y);
        let hit = self.hit(x, y);
        self.link_capture = if hit.is_none() {
            self.link_at(x, y)
        } else {
            None
        };
        let changed = hover_changed
            || self.capture != hit
            || self.focused != hit
            || self.hovered != hit
            || self.keyboard.is_some();
        self.capture = hit.clone();
        self.hovered = hit.clone();
        self.focused = hit;
        self.focus_visible = false;
        self.keyboard = None;
        #[cfg(feature = "rust-ui")]
        self.sync_tooltip_visibility();
        changed
    }
    /// Opt-in pointer adapter. Modifiers are captured on press, not sampled on
    /// release; legacy pointer adapters retain their default/unmodified behavior.
    #[cfg(feature = "rust-ui")]
    pub fn pointer_down_with_modifiers(
        &mut self,
        x: f32,
        y: f32,
        modifiers: InputModifiers,
    ) -> bool {
        let changed = self.pointer_down(x, y);
        self.capture_modifiers = modifiers;
        changed
    }
    #[cfg(feature = "rust-ui")]
    pub fn pointer_down_outcome_with_modifiers<C>(
        &mut self,
        x: f32,
        y: f32,
        modifiers: InputModifiers,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        self.press_modifiers = modifiers;
        self.pointer_modifiers = modifiers;
        let outcome = self.pointer_down_outcome(x, y, handlers, context);
        self.press_modifiers = InputModifiers::default();
        self.press_clicks = 1;
        let outcome = outcome?;
        self.capture_modifiers = modifiers;
        Ok(outcome)
    }
    /// Host-supplied click count; old pointer adapters remain single-click.
    /// Runtime additionally requires the same keyed target/kind/press modifiers.
    #[cfg(feature = "rust-ui")]
    pub fn pointer_down_outcome_with_clicks<C>(
        &mut self,
        x: f32,
        y: f32,
        modifiers: InputModifiers,
        clicks: u8,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        self.press_clicks = clicks.clamp(1, 3);
        let outcome =
            self.pointer_down_outcome_with_modifiers(x, y, modifiers, handlers, context)?;
        self.capture_clicks = clicks.clamp(1, 3);
        Ok(outcome)
    }
    /// Compatibility wrapper: true means a pressed capture was released, even
    /// if release was outside. Use pointer_up_outcome to distinguish activation.
    pub fn pointer_up<C>(
        &mut self,
        x: f32,
        y: f32,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        Ok(self.pointer_up_outcome(x, y, handlers, context)?.changed)
    }
    pub fn pointer_up_outcome<C>(
        &mut self,
        x: f32,
        y: f32,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        #[cfg(feature = "rust-ui")]
        {
            if let Some(capture) = self.drag_capture.take() {
                let velocity = self.motion.get_mut().gesture_end(&capture.id);
                let surface = self
                    .boxes
                    .iter()
                    .find(|b| b.id == capture.id)
                    .map(|b| b.bounds.bounds());
                let released = match (&capture.pointer, surface) {
                    (Some(pointer), Some([bx, by, _, _])) if self.scope_allows_id(&capture.id) => {
                        let [px, py] = capture.inverse.point([x, y]);
                        let at = [(px - bx) / self.scale, (py - by) / self.scale];
                        let mut event =
                            Pointer::new(PointerPhase::Release, at, self.pointer_modifiers);
                        event.velocity = velocity;
                        event.offset = [
                            (capture.inverse.point([x, y])[0]
                                - capture.inverse.point(capture.origin)[0])
                                / self.scale,
                            (capture.inverse.point([x, y])[1]
                                - capture.inverse.point(capture.origin)[1])
                                / self.scale,
                        ];
                        handlers
                            .dispatch_pointer(pointer, event, context)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        true
                    }
                    _ => false,
                };
                if let Some(end) = capture.end.filter(|_| self.scope_allows_id(&capture.id)) {
                    handlers
                        .dispatch(&end, Event::Activate, context)
                        .map_err(|e| DocumentError(e.to_string()))?;
                    return Ok(InputOutcome {
                        changed: true,
                        activated: true,
                    });
                }
                // A tappable grip that didn't move: go on to release the click.
                if !(capture.tap && self.capture.as_deref() == Some(capture.id.as_str())) {
                    return Ok(InputOutcome {
                        changed: true,
                        activated: released,
                    });
                }
            }
            if let Some(outcome) = self.overlay_pointer_up(x, y, handlers, context)? {
                return Ok(outcome);
            }
            if self.editor_pointer_up() {
                return Ok(InputOutcome {
                    changed: true,
                    activated: false,
                });
            }
            if let Some(moved) = self.split_pointer_up() {
                return Ok(InputOutcome {
                    changed: true,
                    activated: moved,
                });
            }
            if self.slider_pointer_up() {
                return Ok(InputOutcome {
                    changed: true,
                    activated: false,
                });
            }
        }
        if self.scrollbar_capture.take().is_some() {
            return Ok(InputOutcome {
                changed: true,
                activated: false,
            });
        }
        if let Some(link) = self.link_capture.take() {
            let target = (self.link_at(x, y).as_ref() == Some(&link))
                .then(|| self.boxes.iter().find(|b| b.id == link.0))
                .flatten()
                .and_then(|b| {
                    Some((
                        b.ext.on_link.clone()?,
                        b.ext.spans.get(link.1)?.link.clone()?,
                    ))
                });
            if let Some((name, target)) = target {
                handlers
                    .dispatch(&name, Event::Link(target), context)
                    .map_err(|e| DocumentError(e.to_string()))?;
                return Ok(InputOutcome {
                    changed: true,
                    activated: true,
                });
            }
        }
        let pressed = self.capture.take();
        let activated = if let Some(id) = pressed
            .as_ref()
            .filter(|id| Some((*id).clone()) == self.hit(x, y))
        {
            #[cfg(feature = "rust-ui")]
            {
                let kind = self
                    .layout_boxes
                    .iter()
                    .find(|b| b.id == *id)
                    .map(|b| b.kind);
                let identity = kind.map(|kind| (id.clone(), kind, self.capture_modifiers));
                let clicks = if identity.is_some() && self.last_pointer_activation == identity {
                    self.capture_clicks
                } else {
                    1
                };
                let activated = self.activate_with_click_count(
                    id,
                    PointerActivation {
                        modifiers: self.capture_modifiers,
                        source: InputSource::Pointer,
                    },
                    clicks,
                    handlers,
                    context,
                )?;
                self.last_pointer_activation = if activated { identity } else { None };
                activated
            }
            #[cfg(not(feature = "rust-ui"))]
            {
                self.activate(id, handlers, context)?
            }
        } else {
            false
        };
        #[cfg(feature = "rust-ui")]
        if !activated {
            self.last_pointer_activation = None;
        }
        Ok(InputOutcome {
            changed: pressed.is_some(),
            activated,
        })
    }
    fn remember_roving_focus(&mut self) {
        if let Some((group, id)) = self.focused.as_deref().and_then(|id| {
            self.layout_boxes
                .iter()
                .find(|b| b.id == id && b.enabled)
                .and_then(|b| {
                    b.roving
                        .as_ref()
                        .map(|r| (r.group.clone(), r.member.clone()))
                })
        }) {
            self.roving_focus.insert(group, id);
        }
    }
    fn tab_order(&mut self) -> Vec<String> {
        self.remember_roving_focus();
        let reachable = |b: &&LayoutBox| {
            self.scope_allows_id(&b.id) && interactive_box(b) && b.enabled && !b.departing
        };
        let mut entries: BTreeMap<String, (bool, String)> = BTreeMap::new();
        for b in self.layout_boxes.iter().filter(reachable) {
            if let Some(roving) = &b.roving {
                let entry = entries
                    .entry(roving.group.clone())
                    .or_insert((b.tab_stop, b.id.clone()));
                if b.tab_stop && !entry.0 {
                    *entry = (true, b.id.clone());
                }
            }
        }
        for b in self.layout_boxes.iter().filter(reachable) {
            if let Some(roving) = &b.roving {
                if self.roving_focus.get(&roving.group) == Some(&roving.member) {
                    entries.insert(roving.group.clone(), (true, b.id.clone()));
                }
            }
        }
        self.layout_boxes
            .iter()
            .filter(reachable)
            .filter(|b| {
                b.roving.as_ref().map_or(b.tab_stop, |r| {
                    entries.get(&r.group).is_some_and(|(_, id)| id == &b.id)
                })
            })
            .map(|b| b.id.clone())
            .collect()
    }
    pub fn focus_next(&mut self, backwards: bool) -> bool {
        #[cfg(feature = "rust-ui")]
        if self.overlay_key(if backwards {
            SelectionKey::Previous
        } else {
            SelectionKey::Next
        }) {
            return true;
        }
        #[cfg(feature = "rust-ui")]
        {
            self.ime_cancel();
            self.editor_pointer_up();
            self.slider_capture = None;
            self.split_capture = None;
            self.drag_capture = None;
            self.cancel_overlay_capture();
        }
        self.capture = None;
        self.keyboard = None;
        self.scrollbar_capture = None;
        let ids = self.tab_order();
        if ids.is_empty() {
            return self.focused.take().is_some();
        }
        let current = self
            .focused
            .as_ref()
            .and_then(|id| ids.iter().position(|v| v == id));
        let index = match current {
            Some(i) if backwards => (i + ids.len() - 1) % ids.len(),
            Some(i) => (i + 1) % ids.len(),
            None if backwards => ids.len() - 1,
            None => 0,
        };
        self.focused = Some(ids[index].clone());
        self.focus_visible = true;
        self.reveal_focus(&ids[index]);
        #[cfg(feature = "rust-ui")]
        self.sync_tooltip_visibility();
        true
    }
    fn cancel_pointer_captures(&mut self) -> bool {
        let changed = self.capture.take().is_some() | self.scrollbar_capture.take().is_some();
        #[cfg(feature = "rust-ui")]
        let changed = changed
            | self.slider_capture.take().is_some()
            | self.split_capture.take().is_some()
            | self.drag_capture.take().is_some()
            | self.editor_pointer_up()
            | self.cancel_overlay_capture();
        changed
    }
    pub fn key_down(&mut self) -> bool {
        self.cancel_pointer_captures();
        #[cfg(feature = "rust-ui")]
        if self.editing_focus() {
            return false;
        }
        if self.keyboard.is_some() {
            return false;
        }
        self.capture = None;
        self.keyboard = self.focused.clone();
        self.keyboard.is_some()
    }
    /// Select on arrow/Home/End press; the host recomposes after `activated`.
    /// This does not change ordinary button or Tab/Shift-Tab traversal behavior.
    pub fn selection_key<C>(
        &mut self,
        key: SelectionKey,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        let Some(focused) = self.focused.as_deref() else {
            return Ok(InputOutcome::default());
        };
        let Some(group) = selection_group(self.document.root(), focused) else {
            return Ok(InputOutcome::default());
        };
        let ids: Vec<_> = group
            .children
            .iter()
            .filter(|node| {
                self.layout_boxes.iter().any(|b| {
                    self.scope_allows_id(&b.id)
                        && b.id == node.id
                        && b.kind == Kind::Button
                        && b.enabled
                })
            })
            .map(|node| node.id.clone())
            .collect();
        let Some(index) = ids.iter().position(|id| id == focused) else {
            return Ok(InputOutcome::default());
        };
        let next = match key {
            SelectionKey::Previous => (index + ids.len() - 1) % ids.len(),
            SelectionKey::Next => (index + 1) % ids.len(),
            SelectionKey::First => 0,
            SelectionKey::Last => ids.len() - 1,
        };
        let id = &ids[next];
        let cancelled = self.cancel_pointer_captures();
        let changed = cancelled
            || self.focused.as_ref() != Some(id)
            || self.capture.is_some()
            || self.keyboard.is_some();
        self.capture = None;
        self.keyboard = None;
        self.focused = Some(id.clone());
        self.focus_visible = true;
        let changed = self.reveal_focus(id) || changed;
        #[cfg(feature = "rust-ui")]
        self.sync_tooltip_visibility();
        let activated = self.activate(id, handlers, context)?;
        Ok(InputOutcome { changed, activated })
    }
    /// Compatibility wrapper; true means the keyboard press was released.
    pub fn key_up<C>(
        &mut self,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        Ok(self.key_up_outcome(handlers, context)?.changed)
    }
    pub fn key_up_outcome<C>(
        &mut self,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        let pressed = self.keyboard.take();
        let activated = if let Some(id) = pressed
            .as_ref()
            .filter(|id| self.focused.as_ref() == Some(id))
        {
            self.activate(id, handlers, context)?
        } else {
            false
        };
        Ok(InputOutcome {
            changed: pressed.is_some(),
            activated,
        })
    }
    /// The platform took the touch (a scroll view's pan, a system gesture):
    /// a dragged element goes home as a release would, without running its
    /// release handler, so nothing is left where the finger was.
    pub fn cancel_drag(&mut self) {
        #[cfg(feature = "rust-ui")]
        if let Some(capture) = self.drag_capture.take() {
            self.motion.get_mut().gesture_end(&capture.id);
        }
    }
    pub fn cancel_input(&mut self) -> bool {
        #[cfg(feature = "rust-ui")]
        {
            self.last_pointer_activation = None;
            self.capture_clicks = 1;
        }
        let changed = self.scrollbar_capture.take().is_some()
            || self.capture.is_some()
            || self.keyboard.is_some()
            || self.hovered.is_some()
            || !self.visual_hover.is_empty();
        self.capture = None;
        self.keyboard = None;
        self.hovered = None;
        self.visual_hover.clear();
        #[cfg(feature = "rust-ui")]
        {
            let continuous_changed = self.slider_capture.take().is_some()
                | self.split_capture.take().is_some()
                | self.drag_capture.take().is_some();
            let editing_changed =
                self.editor_pointer_up() | self.ime_cancel() | self.cancel_overlay_capture();
            changed || continuous_changed || editing_changed
        }
        #[cfg(not(feature = "rust-ui"))]
        changed
    }
    #[cfg(feature = "rust-ui")]
    fn roving_target(&self, key: super::InputKey) -> Option<Option<String>> {
        use super::InputKey;
        if self.overlay_active() || self.editing_focus() {
            return None;
        }
        let focused = self.focused.as_deref()?;
        let navigation = self
            .layout_boxes
            .iter()
            .find(|b| {
                b.id == focused && b.enabled && !b.departing && self.scope_allows_id(focused)
            })?
            .roving
            .as_ref()?;
        Some(match key {
            InputKey::ArrowLeft => navigation.left.clone(),
            InputKey::ArrowRight => navigation.right.clone(),
            InputKey::ArrowUp => navigation.parent.clone(),
            InputKey::ArrowDown => navigation.child.clone(),
            InputKey::Home => navigation.first.clone(),
            InputKey::End => navigation.last.clone(),
            _ => return None,
        })
    }
    #[cfg(feature = "native")]
    pub(crate) fn is_roving_key(&self, key: super::InputKey) -> bool {
        self.roving_target(key).is_some()
    }
    /// Dispatch to an explicitly opted-in focused control only. Editors,
    /// overlay/menu scopes and unhandled keys keep their existing host routing.
    /// A true activation means the callback consumed the key and requests recomposition.
    #[cfg(feature = "rust-ui")]
    pub fn input_key<C>(
        &mut self,
        event: InputKeyEvent,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<InputOutcome, DocumentError> {
        if self.overlay_active() || self.editing_focus() {
            return Ok(InputOutcome::default());
        }
        if let Some(target) = self.roving_target(event.key) {
            let mut changed = self.cancel_pointer_captures() || !self.focus_visible;
            self.focus_visible = true;
            if let Some(target) = target.filter(|id| {
                self.layout_boxes
                    .iter()
                    .any(|b| b.id == *id && b.enabled && !b.departing && self.scope_allows_id(id))
            }) {
                changed |= self.focused.as_ref() != Some(&target);
                self.focused = Some(target.clone());
                changed |= self.reveal_focus(&target);
                self.remember_roving_focus();
            }
            self.sync_tooltip_visibility();
            return Ok(InputOutcome {
                changed,
                activated: false,
            });
        }
        // The focused control's handler, or else the nearest container's
        // around it: a list hears the arrows its rows don't use.
        let action = self.focused.as_deref().and_then(|id| {
            let usable = |b: &LayoutBox| b.enabled && !b.departing && self.scope_allows_id(&b.id);
            let mut index = self
                .layout_boxes
                .iter()
                .position(|b| b.id == id && usable(b))?;
            loop {
                let b = &self.layout_boxes[index];
                if usable(b) {
                    if let Some(action) = &b.on_input_key {
                        return Some(action.clone());
                    }
                }
                if b.depth == 0 {
                    return None;
                }
                let depth = b.depth - 1;
                index = self.layout_boxes[..index]
                    .iter()
                    .rposition(|p| p.depth == depth)?;
            }
        });
        let Some(action) = action else {
            return Ok(InputOutcome::default());
        };
        let activated = handlers
            .dispatch_input_key(&action, event, context)
            .map_err(|e| DocumentError(e.to_string()))?;
        let changed = activated && self.cancel_pointer_captures();
        Ok(InputOutcome { changed, activated })
    }
    /// Hosts call this for a key press nothing else used: after application
    /// commands, editors, value controls, focused-control keys and text
    /// selection, and before the window's own defaults. Nothing is
    /// delivered while a text field is being edited or a menu or dialog is
    /// open. The nearest `on_key_press` container around the focused control
    /// gets it, else the last one in the document. Returns whether a handler
    /// used the key; the container never becomes focusable for this. Enter
    /// and Space go to the app only when no control has focus.
    #[cfg(feature = "rust-ui")]
    pub fn key_press<C>(
        &mut self,
        event: KeyPress,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        if self.overlay_active() || self.editing_focus() {
            return Ok(false);
        }
        // Enter and Space stay with a focused control: they activate it.
        if matches!(
            event.key,
            super::PressedKey::Enter | super::PressedKey::Space
        ) && self.focused.is_some()
        {
            return Ok(false);
        }
        let usable = |b: &LayoutBox| b.enabled && !b.departing && self.scope_allows_id(&b.id);
        let around_focus = self.focused.as_deref().and_then(|id| {
            let mut index = self.layout_boxes.iter().position(|b| b.id == id)?;
            loop {
                let b = &self.layout_boxes[index];
                if usable(b) {
                    if let Some(action) = &b.on_key_press {
                        return Some(action.clone());
                    }
                }
                if b.depth == 0 {
                    return None;
                }
                let depth = b.depth - 1;
                index = self.layout_boxes[..index]
                    .iter()
                    .rposition(|p| p.depth == depth)?;
            }
        });
        let action = around_focus.or_else(|| {
            self.layout_boxes
                .iter()
                .rev()
                .find(|b| b.on_key_press.is_some() && usable(b))
                .and_then(|b| b.on_key_press.clone())
        });
        let Some(action) = action else {
            return Ok(false);
        };
        handlers
            .dispatch_key_press(&action, event, context)
            .map_err(|e| DocumentError(e.to_string()))
    }
    #[cfg(feature = "rust-ui")]
    fn activate_with_input<C>(
        &self,
        id: &str,
        event: PointerActivation,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        let clicks = if event.source == InputSource::Pointer {
            1
        } else {
            0
        };
        self.activate_with_click_count(id, event, clicks, handlers, context)
    }
    #[cfg(feature = "rust-ui")]
    fn activate_with_click_count<C>(
        &self,
        id: &str,
        event: PointerActivation,
        clicks: u8,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        if !self.scope_allows_id(id) {
            return Ok(false);
        }
        if let Some(action) = self
            .layout_boxes
            .iter()
            .find(|b| b.id == id && b.enabled && !b.departing)
            .and_then(|b| b.on_activate_input.as_ref())
        {
            handlers
                .dispatch_activation(action, event, clicks, context)
                .map_err(|e| DocumentError(e.to_string()))?;
            return Ok(true);
        }
        self.activate_legacy(id, handlers, context)
    }
    fn activate<C>(
        &self,
        id: &str,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        #[cfg(feature = "rust-ui")]
        {
            self.activate_with_input(
                id,
                PointerActivation {
                    modifiers: InputModifiers::default(),
                    source: InputSource::Keyboard,
                },
                handlers,
                context,
            )
        }
        #[cfg(not(feature = "rust-ui"))]
        {
            self.activate_legacy(id, handlers, context)
        }
    }
    fn activate_legacy<C>(
        &self,
        id: &str,
        handlers: &mut Handlers<'_, C>,
        context: &mut C,
    ) -> Result<bool, DocumentError> {
        if !self.scope_allows_id(id) {
            return Ok(false);
        }
        if let Some(b) = self.layout_boxes.iter().find(|b| b.id == id && b.enabled) {
            if b.checked
                && b.kind == Kind::Button
                && selection_group(self.document.root(), id).is_some()
            {
                return Ok(false);
            }
            if let Some(action) = &b.action {
                handlers
                    .dispatch(
                        action,
                        if matches!(b.kind, Kind::Checkbox | Kind::Toggle) {
                            Event::ToggleChanged(!b.checked)
                        } else {
                            Event::Activate
                        },
                        context,
                    )
                    .map_err(|e| DocumentError(e.to_string()))?;
                return Ok(true);
            }
        }
        Ok(false)
    }
    pub fn button_state(&self, id: &str) -> ButtonState {
        ButtonState {
            hovered: self.hovered.as_deref() == Some(id),
            pressed: (self.capture.as_deref() == Some(id) && self.hovered.as_deref() == Some(id))
                || self.keyboard.as_deref() == Some(id),
            focused: self.focused.as_deref() == Some(id),
            disabled: self
                .boxes
                .iter()
                .find(|b| b.id == id)
                .is_none_or(|b| !b.enabled),
        }
    }
    pub fn paint<P: DocumentPainter>(
        &self,
        p: &mut P,
        theme: &Theme,
    ) -> Vec<PaintBatch<P::Shape, P::Glyph>> {
        self.paint_ui(p, &UiTheme::from_legacy(theme))
    }
    /// Semantic tokens resolve on paint: changing theme needs no recomposition.
    pub fn paint_ui<P: DocumentPainter>(
        &self,
        p: &mut P,
        ui: &UiTheme,
    ) -> Vec<PaintBatch<P::Shape, P::Glyph>> {
        self.input_theme.replace(ui.clone());
        let mut out = Vec::new();
        let mut motion = self.motion.borrow_mut();
        motion.scale = self.scale;
        // A pose elsewhere must not disable viewport culling for the entire
        // document. Keep moving subtrees and their ancestor groups, not every
        // unrelated section below the viewport. Exits are inserted afterwards.
        let visible = self.has_transforms.then(|| {
            self.boxes
                .iter()
                .filter(|b| self.transform_index.paint(b))
                .cloned()
                .collect::<Vec<_>>()
        });
        let live = visible.as_deref().unwrap_or(&self.boxes);
        let mut boxes = motion.paint_boxes(live);
        if boxes.is_none() {
            boxes = visible;
        }
        // Frame sequences show the frame for now; finished ones keep the
        // final drawing, which layout already holds.
        if motion.frames_playing() {
            let mut list = boxes.take().unwrap_or_else(|| self.boxes.clone());
            for b in &mut list {
                if let Some(canvas) = b.frames.as_ref().and_then(|f| motion.frame(&b.id, f)) {
                    b.canvas = Arc::new(canvas.clone());
                }
            }
            boxes = Some(list);
        }
        // Live canvases on screen draw now's frame; reduced motion holds
        // their resting pose at 0 s. Offscreen ones are not drawn at all.
        if boxes
            .as_deref()
            .unwrap_or(&self.boxes)
            .iter()
            .any(|b| b.live.is_some())
        {
            let t = if motion.reduced {
                0.
            } else {
                motion.now.as_secs_f64()
            };
            let mut list = boxes.take().unwrap_or_else(|| self.boxes.clone());
            for b in &mut list {
                if let Some(live) = b.live.as_ref().filter(|_| self.motion_visible(b)) {
                    let [_, _, w, h] = b.bounds.bounds();
                    let mut canvas = Canvas::default();
                    (live.0)(&mut canvas, [w / self.scale, h / self.scale], t);
                    b.canvas = Arc::new(canvas);
                }
            }
            boxes = Some(list);
        }
        if !motion.reduced
            && boxes
                .as_deref()
                .unwrap_or(&self.boxes)
                .iter()
                .any(|b| b.effects.ambient.is_some())
        {
            let mut list = boxes.take().unwrap_or_else(|| self.boxes.clone());
            apply_ambient(
                &mut list,
                motion.now,
                self.scale,
                p.ui_supports_transforms(),
            );
            boxes = Some(list);
        }
        #[cfg(feature = "rust-ui")]
        if self.boxes.iter().any(|b| b.effects.text_effect.is_some()) {
            let mut list = boxes.take().unwrap_or_else(|| self.boxes.clone());
            motion.apply_text(&mut list);
            boxes = Some(list);
        }
        // Offsets (fixed, hover/press lifts, slide-ins) move whole subtrees at
        // paint time; layout and hit targets keep their places.
        let list = boxes.as_deref().unwrap_or(&self.boxes);
        let moving = motion.has_offsets()
            || list.iter().any(|b| {
                b.ext.offset != [0.; 2]
                    || b.effects.transition.is_some_and(|t| t.1 != [0.; 2])
                    || b.effects.scroll_reveal.is_some_and(|t| t.1 != [0.; 2])
                    || std::iter::once(&b.effects.base)
                        .chain(&b.effects.states)
                        .any(|s| s.offset.is_some())
            });
        if moving && !p.ui_supports_transforms() {
            let mut list = boxes.take().unwrap_or_else(|| self.boxes.clone());
            for i in 0..list.len() {
                // Both paint passes must resolve the same target. Otherwise
                // token colors alternate with layout fallbacks every frame,
                // continuously restarting an otherwise finite animation.
                list[i].style.resolve_colors(ui);
                let b = &list[i];
                let state = self.state_for_box(b);
                let target = visual_target(b, state, ui, self.scale);
                let flags = [
                    state.hovered && !state.disabled,
                    state.pressed && !state.disabled,
                    state.focused && !state.disabled,
                ];
                let d = if b.departing {
                    motion.exit_value(b, target).offset
                } else {
                    motion
                        .value(&b.id, b.kind, target, flags, &b.effects)
                        .offset
                };
                if d != [0.; 2] && translate_box(&mut list[i], d) {
                    translate_descendants(&mut list, i, d);
                }
            }
            boxes = Some(list);
        }
        self.paint_nodes(
            p,
            ui,
            boxes.as_deref().unwrap_or(&self.boxes),
            &mut motion,
            &mut out,
            crate::motion::Affine2D::IDENTITY,
        );
        out
    }
    #[allow(clippy::too_many_arguments)]
    fn paint_nodes<P: DocumentPainter>(
        &self,
        p: &mut P,
        ui: &UiTheme,
        boxes: &[LayoutBox],
        motion: &mut Motion,
        out: &mut Vec<PaintBatch<P::Shape, P::Glyph>>,
        parent_geometry: crate::motion::Affine2D,
    ) {
        // (depth, clip, layer, scroll, mask begun): what to close when the
        // traversal leaves a box's subtree.
        let mut groups: Vec<(usize, bool, bool, Option<LayoutBox>, bool)> = Vec::new();
        let mut geometry_stack: Vec<(usize, crate::motion::Affine2D)> = vec![];
        let mut source_index = 0;
        while source_index < boxes.len() {
            let source = &boxes[source_index];
            source_index += 1;
            // Covered by a sibling that hasn't moved: skip it and its subtree.
            if let Some(sibling) = source.ext.paint_when_moved.as_deref() {
                let moved = boxes.iter().find(|b| b.id == sibling).is_none_or(|b| {
                    let target = visual_target(b, self.state_for_box(b), ui, self.scale).transform;
                    let pose = motion.input_transform(&b.id, target);
                    let off = |v: [f32; 2]| v.iter().any(|v| v.abs() > 0.01);
                    off(pose.translation)
                        || off(motion.gesture_offset(&b.id))
                        || off(motion.timeline_pose(&b.id).translation)
                });
                if !moved {
                    while boxes
                        .get(source_index)
                        .is_some_and(|b| b.depth > source.depth)
                    {
                        source_index += 1;
                    }
                    continue;
                }
            }
            let mut themed = source.clone();
            themed.style.resolve_colors(ui);
            let original = &themed;
            while groups.last().is_some_and(|g| g.0 >= original.depth) {
                let (_, clip, layer, scroll, mask) = groups.pop().unwrap();
                // Close the mask first: scrollbars are not part of it.
                if mask {
                    let mut shapes = vec![];
                    p.ui_mask_end(&mut shapes);
                    out.push(PaintBatch {
                        clip: original.effect_clip,
                        shapes,
                        glyphs: vec![],
                    });
                }
                if let Some(b) = scroll {
                    let mut shapes = vec![];
                    paint_scrollbars(p, &mut shapes, &b, ui, self.scale);
                    out.push(PaintBatch {
                        clip: b.clip,
                        shapes,
                        glyphs: vec![],
                    });
                }
                let mut shapes = vec![];
                if clip {
                    p.ui_clip_end(&mut shapes);
                }
                if layer {
                    p.ui_layer_end(&mut shapes);
                }
                out.push(PaintBatch {
                    clip: original.effect_clip,
                    shapes,
                    glyphs: vec![],
                });
            }
            // A mask paints into the mask layer of the container it masks,
            // opened here and closed when that container's subtree ends.
            if let Some(mode) = original.ext.mask {
                let parent = groups
                    .last_mut()
                    .filter(|g| g.0 + 1 == original.depth && g.2 && !g.4);
                if let Some(g) = parent {
                    g.4 = true;
                    let mut shapes = vec![];
                    p.ui_mask_begin(&mut shapes, mode);
                    out.push(PaintBatch {
                        clip: original.effect_clip,
                        shapes,
                        glyphs: vec![],
                    });
                }
            }
            let state = self.state_for_box(original);
            let target = visual_target(original, state, ui, self.scale);
            let flags = [
                state.hovered && !state.disabled,
                state.pressed && !state.disabled,
                state.focused && !state.disabled,
            ];
            let mut visual = if original.departing {
                motion.exit_value(original, target)
            } else {
                motion.value(
                    &original.id,
                    original.kind,
                    target,
                    flags,
                    &original.effects,
                )
            };
            let timeline = motion.timeline_pose(&source.id);
            visual.opacity *= timeline.opacity;
            while geometry_stack
                .last()
                .is_some_and(|(depth, _)| *depth >= source.depth)
            {
                geometry_stack.pop();
            }
            let inherited = geometry_stack.last().map_or(parent_geometry, |(_, g)| *g);
            let (matrix, next_geometry) = if !self.has_transforms
                || (!source.departing && !self.transform_index.affected(&source.id))
            {
                (crate::motion::Affine2D::IDENTITY, inherited)
            } else {
                motion.node_matrix(source, visual.transform, self.scale, inherited)
            };
            geometry_stack.push((source.depth, next_geometry));
            // Keep a floating subtree's local glyph origins stable. The
            // compositor applies the fractional translation to text, borders
            // and backgrounds together; input/layout stay decorative-only.
            let floating = source.effects.ambient.filter(|a| {
                p.ui_supports_transforms()
                    && matches!(a.kind, super::effects::AmbientKind::Float(_))
            });
            let matrix = if let Some(a) = floating.filter(|_| !motion.reduced) {
                let super::effects::AmbientKind::Float([x, y]) = a.kind else {
                    unreachable!()
                };
                let angle = a.turns(motion.now) * std::f32::consts::TAU;
                matrix.then(crate::motion::Affine2D([
                    1.,
                    0.,
                    0.,
                    1.,
                    f64::from(x * angle.sin() * self.scale),
                    f64::from(y * angle.cos() * self.scale),
                ]))
            } else {
                matrix
            };
            let offset_scope = p.ui_supports_transforms()
                && (source.ext.offset != [0.; 2]
                    || source.effects.transition.is_some_and(|t| t.1 != [0.; 2])
                    || source.effects.scroll_reveal.is_some_and(|t| t.1 != [0.; 2])
                    || std::iter::once(&source.effects.base)
                        .chain(&source.effects.states)
                        .chain(std::iter::once(&source.effects.disabled))
                        .any(|s| s.offset.is_some()));
            let matrix = if offset_scope {
                matrix.then(crate::motion::Affine2D([
                    1.,
                    0.,
                    0.,
                    1.,
                    f64::from(visual.offset[0]),
                    f64::from(visual.offset[1]),
                ]))
            } else {
                matrix
            };
            let declared = source.effects.carousel_slot.is_some()
                || floating.is_some()
                || offset_scope
                || source.effects.text_effect.is_some()
                || source.effects.layout_animation.is_some()
                || source.effects.timeline.is_some()
                || source.effects.drag_motion.is_some()
                || std::iter::once(&source.effects.base)
                    .chain(&source.effects.states)
                    .chain(std::iter::once(&source.effects.disabled))
                    .any(|s| s.transform.is_some());
            if !source.transform_suppressed
                && (declared || matrix != crate::motion::Affine2D::IDENTITY)
            {
                let end = boxes[source_index..]
                    .iter()
                    .position(|b| b.depth <= source.depth)
                    .map_or(boxes.len(), |i| source_index + i);
                let mut children = boxes[source_index - 1..end].to_vec();
                children[0].transform_suppressed = true;
                let mut batches = Vec::new();
                self.paint_nodes(p, ui, &children, motion, &mut batches, inherited);
                let clip = if floating.is_some() || offset_scope {
                    source.effect_clip
                } else {
                    source.ancestor_clip
                };
                out.extend(p.ui_transform_batches(batches, matrix, clip));
                source_index = end;
                continue;
            }
            if let Some(pulse) = original.ext.pulse {
                visual.opacity *= pulse;
            }
            // A masked container draws into a layer of its own, so the mask
            // cuts only its content.
            let layered = visual.opacity < 1.
                || original.ext.masked
                || original.effects.isolate
                || original.effects.blend != crate::graphics::BlendMode::Normal;
            if layered {
                let mut shapes = vec![];
                p.ui_blend_begin(&mut shapes, visual.opacity, original.effects.blend);
                out.push(PaintBatch {
                    clip: original.effect_clip,
                    shapes,
                    glyphs: vec![],
                });
            }
            let mut shapes = vec![];
            let extra: Vec<ResolvedShadow> = original
                .effects
                .shadows
                .iter()
                .filter(|s| ui.resolve(&s.color).is_some())
                .map(|s| resolved_shadow(s, self.scale, ui))
                .collect();
            let inner: Vec<ResolvedShadow> = visual
                .shadow
                .into_iter()
                .chain(extra.iter().copied())
                .filter(|s| s.inset && s.color[3] > 0.)
                .collect();
            for shadow in [visual.shadow, visual.glow]
                .into_iter()
                .flatten()
                .chain(extra.iter().copied())
                .filter(|s| !s.inset)
            {
                if shadow.color[3] > 0. {
                    p.card_shadow(
                        &mut shapes,
                        original.bounds.bounds(),
                        original.radii(self.scale),
                        shadow.blur,
                        shadow.spread,
                        shadow.offset,
                        shadow.color,
                    );
                }
            }
            if !shapes.is_empty() {
                out.push(PaintBatch {
                    clip: original.effect_clip,
                    shapes,
                    glyphs: vec![],
                });
            }
            if let Some(clip) = &original.content_clip {
                let mut shapes = vec![];
                p.ui_clip_begin(&mut shapes, clip.clone());
                out.push(PaintBatch {
                    clip: original.ancestor_clip,
                    shapes,
                    glyphs: vec![],
                });
            }
            if layered || original.content_clip.is_some() {
                groups.push((
                    original.depth,
                    original.content_clip.is_some(),
                    layered,
                    original.scroll.map(|_| original.clone()),
                    false,
                ));
            }
            let treatment = has_visual_patch(&original.effects)
                || !ui.is_legacy()
                || original.style.background_opacity < 1.;
            // Patch the owned paint snapshot once instead of cloning every
            // text/image/vector payload a second time. Geometry is unchanged.
            if treatment {
                themed.style.color = Some(visual.color);
                themed.style.background = Some(visual.background);
                themed.style.border_color = Some(visual.border);
                themed.style.border_width = Some(visual.width);
            }
            let original = &themed;
            let b = original;
            #[cfg(feature = "rust-ui")]
            if let Some(highlight) = self.paint_text_selection(p, ui, b) {
                out.push(highlight);
            }
            #[cfg(feature = "rust-ui")]
            if b.ext.code.is_some() {
                self.push_code_view(p, ui, b, out);
                continue;
            }
            #[cfg(feature = "rust-ui")]
            if self.paint_moving_text(p, ui, b, treatment.then_some(visual), out) {
                continue;
            }
            let batch = self.paint_one(p, ui, b, treatment.then_some(visual));
            // Inner shadows sit on the element's own fill, under its children.
            let batch = if inner.is_empty() {
                batch
            } else {
                let mut shapes = vec![];
                for s in &inner {
                    p.card_inner_shadow(
                        &mut shapes,
                        original.bounds.bounds(),
                        original.radii(self.scale),
                        s.blur,
                        s.spread,
                        s.offset,
                        s.color,
                    );
                }
                out.push(batch);
                PaintBatch {
                    clip: original.clip,
                    shapes,
                    glyphs: vec![],
                }
            };
            #[cfg(feature = "rust-ui")]
            let mut batch = batch;
            #[cfg(feature = "rust-ui")]
            if b.editor.is_some() && !batch.glyphs.is_empty() {
                let glyphs = std::mem::take(&mut batch.glyphs);
                out.push(batch);
                let [x, mut y, w, mut h] = self.editor_inner(b);
                // One line never scrolls vertically: clip to the field, not
                // the line box, so descenders and accents are not cut.
                if b.editor.as_ref().is_some_and(|e| !e.multiline) {
                    let [_, by, _, bh] = b.bounds.bounds();
                    (y, h) = (by, bh);
                }
                if let Some(inner) = Rect::new(x, y, w, h).and_then(|r| intersection(r, b.clip)) {
                    out.push(PaintBatch {
                        clip: inner,
                        shapes: Vec::new(),
                        glyphs,
                    });
                }
                continue;
            }
            out.push(batch);
        }
        if let Some(b) = boxes.last() {
            for (_, clip, layer, scroll, mask) in groups.into_iter().rev() {
                // Close the mask first: scrollbars are not part of it.
                if mask {
                    let mut shapes = vec![];
                    p.ui_mask_end(&mut shapes);
                    out.push(PaintBatch {
                        clip: b.ancestor_clip,
                        shapes,
                        glyphs: vec![],
                    });
                }
                if let Some(b) = scroll {
                    let mut shapes = vec![];
                    paint_scrollbars(p, &mut shapes, &b, ui, self.scale);
                    out.push(PaintBatch {
                        clip: b.clip,
                        shapes,
                        glyphs: vec![],
                    });
                }
                let mut shapes = vec![];
                if clip {
                    p.ui_clip_end(&mut shapes);
                }
                if layer {
                    p.ui_layer_end(&mut shapes);
                }
                out.push(PaintBatch {
                    clip: b.ancestor_clip,
                    shapes,
                    glyphs: vec![],
                });
            }
        }
    }
    fn paint_one<P: DocumentPainter>(
        &self,
        p: &mut P,
        ui: &UiTheme,
        b: &LayoutBox,
        visual: Option<Visual>,
    ) -> PaintBatch<P::Shape, P::Glyph> {
        #[cfg(feature = "rust-ui")]
        if b.progress.is_some() {
            return self.paint_progress(p, ui, b);
        }
        #[cfg(feature = "rust-ui")]
        if b.split_handle.is_some() {
            return self.paint_split(p, ui, b);
        }
        #[cfg(feature = "rust-ui")]
        if b.editor.is_some() {
            return self.paint_editor(p, ui, b);
        }
        #[cfg(feature = "rust-ui")]
        if b.slider.is_some() && self.native_controls {
            return PaintBatch {
                clip: b.clip,
                shapes: Vec::new(),
                glyphs: Vec::new(),
            };
        }
        #[cfg(feature = "rust-ui")]
        if b.slider.is_some() {
            let mut shapes = Vec::new();
            value_controls::paint_slider(
                p,
                &mut shapes,
                b,
                ui,
                self.state_for_box(b),
                self.scale,
                (self.slider_paint_lower(b), self.slider_paint_value(b)),
            );
            return PaintBatch {
                clip: b.clip,
                shapes,
                glyphs: Vec::new(),
            };
        }
        let theme = &ui.legacy_theme();
        let c = ui.colors();
        let mut shapes = vec![];
        let mut glyphs = vec![];
        let r = b.bounds.bounds();
        let tone_color = match b.tone {
            Tone::Muted => c.muted,
            Tone::Accent => c.accent,
            _ => c.text,
        };
        let text_color = b.style.color.unwrap_or(tone_color);
        match b.kind {
            Kind::Panel => {
                if b.style.surface_override() {
                    paint_surface(
                        p,
                        &mut shapes,
                        r,
                        b.radius_spec(self.scale),
                        b.style.background.unwrap_or(c.panel),
                    );
                    paint_border(
                        p,
                        &mut shapes,
                        r,
                        b.radius_spec(self.scale),
                        b.style.border_width.unwrap_or(self.scale),
                        b.style.border_color.unwrap_or(c.border),
                    );
                } else if let Some(panel) =
                    Panel::new(b.bounds, 12., self.scale, SurfaceStyle::from_theme(theme))
                {
                    panel.paint(p, &mut shapes);
                }
            }
            Kind::Row | Kind::Column | Kind::Stack | Kind::ZStack | Kind::Text | Kind::Canvas => {
                if let Some(gradient) = &b.ext.gradient {
                    let stops: Vec<(f32, [f32; 4])> = gradient
                        .stops
                        .iter()
                        .filter_map(|(at, c)| ui.resolve(c).map(|c| (*at, c)))
                        .collect();
                    if stops.len() >= 2 {
                        let radii = match b.radius_spec(self.scale) {
                            RadiusSpec::Uniform(v) => [v; 4],
                            RadiusSpec::Corners(c) => c,
                        };
                        p.ui_gradient(&mut shapes, r, radii, gradient, &stops);
                    }
                }
                paint_overrides(p, &mut shapes, r, &b.style, &b.ext, self.scale);
                if b.kind == Kind::Text {
                    if b.ext.spans.is_empty() {
                        p.ui_text_styled(&mut glyphs, &b.text, r, &b.text_style, text_color);
                    } else {
                        let hovered = self.hovered_link_span(&b.id);
                        paint_rich_text(
                            p,
                            &mut shapes,
                            &mut glyphs,
                            b,
                            r,
                            ui,
                            text_color,
                            self.scale,
                            hovered,
                        );
                    }
                    paint_text_decorations(
                        p,
                        &mut shapes,
                        &b.text,
                        r,
                        &b.text_style,
                        text_color,
                        self.scale,
                    );
                }
            }
            Kind::Button => {
                let state = self.state_for_box(b);
                let base = b.style.background.unwrap_or(if b.primary {
                    b.style.accent_color.unwrap_or(c.accent)
                } else {
                    c.selected
                });
                let surface =
                    visual.map_or_else(|| state_surface(base, state, theme), |v| v.background);
                let radius = b.radius_spec(self.scale);
                // Primary labels pick black or white for contrast with the
                // actual fill, as `Palette::with_accent` does for themes.
                let mut color = b.style.color.unwrap_or(if b.primary {
                    crate::theme::contrast(base)
                } else {
                    c.text
                });
                if state.disabled && visual.is_none() {
                    color[3] *= 0.45;
                }
                if b.style.surface_override() {
                    paint_surface(p, &mut shapes, r, radius, surface);
                    let width = b
                        .style
                        .border_width
                        .unwrap_or(if b.style.border_color.is_some() {
                            self.scale
                        } else {
                            0.
                        });
                    let border = b.style.border_color.unwrap_or(c.border);
                    // Single-side and patterned borders take the straight-edge
                    // path, as on other boxes (e.g. a tab's underline).
                    if b.ext.border_sides.is_some()
                        || b.ext.border_style != super::extras::BorderStyle::Solid
                    {
                        paint_border_edges(
                            p,
                            &mut shapes,
                            r,
                            radius,
                            width,
                            border,
                            b.ext.border_sides.unwrap_or(super::extras::Sides::ALL),
                            b.ext.border_style,
                        );
                    } else {
                        paint_border(p, &mut shapes, r, radius, width, border);
                    }
                } else {
                    // Keep the legacy surface recipe on the unstyled default path.
                    Button {
                        label: "",
                        icon: None,
                        enabled: b.enabled,
                    }
                    .paint(
                        p,
                        &mut shapes,
                        &mut glyphs,
                        r,
                        self.scale,
                        ButtonColors {
                            surface,
                            text: color,
                        },
                    );
                }
                if state.focused {
                    paint_border(
                        p,
                        &mut shapes,
                        r,
                        radius,
                        2. * self.scale,
                        b.style.accent_color.unwrap_or(c.accent_bright),
                    );
                }
                let inset = 10. * self.scale;
                let lead = b.ext.label_inset.map_or(inset, |v| v * self.scale);
                // A disclosure chevron takes the trailing edge; its label
                // starts at the leading edge like a native pop-up button.
                let chevron = if b.disclosure.is_some() {
                    18. * self.scale
                } else {
                    0.
                };
                if let Some(open) = b.disclosure {
                    let s = self.scale;
                    let (cx, cy) = (r[0] + r[2] - inset - 5. * s, r[1] + r[3] * 0.5);
                    let dy = if open { -2. * s } else { 2. * s };
                    let path = VectorPath::new()
                        .move_to(cx - 4. * s, cy - dy)
                        .line_to(cx, cy + dy)
                        .line_to(cx + 4. * s, cy - dy);
                    let mut ink = color;
                    ink[3] *= 0.75;
                    p.ui_path(&mut shapes, &path, ink, Some(1.5 * s));
                }
                let max_width = (r[2] - lead - inset - chevron).max(0.1);
                let [w, h] = p.measure_styled(&b.text, &b.text_style, max_width);
                let default_along = if b.disclosure.is_some() { 0. } else { 0.5 };
                let along = b
                    .label_flow
                    .map_or(default_along, |flow| flow.fractions()[0]);
                let label_bounds = [
                    r[0] + lead + ((r[2] - lead - inset - chevron - w) * along).max(0.),
                    r[1] + (r[3] - h) * 0.5,
                    max_width,
                    h,
                ];
                p.ui_text_styled(&mut glyphs, &b.text, label_bounds, &b.text_style, color);
                paint_text_decorations(
                    p,
                    &mut shapes,
                    &b.text,
                    label_bounds,
                    &b.text_style,
                    color,
                    self.scale,
                );
            }
            Kind::Checkbox | Kind::Toggle => {
                let state = self.state_for_box(b);
                let radius = b.radius_spec(self.scale);
                // A platform switch draws the track, knob and press feedback.
                let host_switch = b.kind == Kind::Toggle && self.native_controls;
                if let Some(background) = b.style.background {
                    paint_surface(
                        p,
                        &mut shapes,
                        r,
                        radius,
                        visual.map_or_else(
                            || state_surface(background, state, theme),
                            |v| v.background,
                        ),
                    );
                } else if (state.hovered || state.pressed) && !host_switch {
                    let mut background = c.selected;
                    background[3] = if state.pressed { 0.7 } else { 0.35 };
                    paint_surface(p, &mut shapes, r, radius, background);
                }
                let border = b.style.border_color.unwrap_or(c.border);
                paint_border(
                    p,
                    &mut shapes,
                    r,
                    radius,
                    b.style.border_width.unwrap_or(0.),
                    border,
                );
                if state.focused && !host_switch {
                    paint_border(
                        p,
                        &mut shapes,
                        r,
                        radius,
                        2. * self.scale,
                        b.style.accent_color.unwrap_or(c.accent_bright),
                    );
                }
                let mut accent = b.style.accent_color.unwrap_or(c.accent);
                let mut color = text_color;
                let mut quiet = c.selected;
                if state.disabled {
                    accent[3] *= 0.45;
                    color[3] *= 0.45;
                    quiet[3] *= 0.45;
                }
                let control_h = (22. * self.scale).min(r[3]);
                let left = r[0] + 2. * self.scale;
                let top = r[1] + (r[3] - control_h) * 0.5;
                let leading = if b.kind == Kind::Toggle {
                    56. * self.scale
                } else {
                    34. * self.scale
                };
                if b.kind == Kind::Checkbox {
                    let box_bounds = [left, top, control_h, control_h];
                    paint_surface(
                        p,
                        &mut shapes,
                        box_bounds,
                        4. * self.scale,
                        if b.checked { accent } else { quiet },
                    );
                    paint_border(
                        p,
                        &mut shapes,
                        box_bounds,
                        4. * self.scale,
                        self.scale,
                        if state.hovered { accent } else { border },
                    );
                    if b.checked {
                        // Contrast with the fill actually drawn, not the page:
                        // a white accent (zinc, dark) needs a dark tick.
                        let mut check = crate::theme::contrast(accent);
                        if state.disabled {
                            check[3] = 0.45;
                        }
                        p.card_line(
                            &mut shapes,
                            [left + 5. * self.scale, top + 11. * self.scale],
                            [left + 9. * self.scale, top + 15. * self.scale],
                            2. * self.scale,
                            check,
                        );
                        p.card_line(
                            &mut shapes,
                            [left + 9. * self.scale, top + 15. * self.scale],
                            [left + 17. * self.scale, top + 7. * self.scale],
                            2. * self.scale,
                            check,
                        );
                    }
                } else if !host_switch {
                    let track_w = (42. * self.scale).min((r[2] - 2. * self.scale).max(0.));
                    let track = [left, top, track_w, control_h];
                    paint_surface(
                        p,
                        &mut shapes,
                        track,
                        control_h * 0.5,
                        if b.checked { accent } else { quiet },
                    );
                    paint_border(p, &mut shapes, track, control_h * 0.5, self.scale, border);
                    let diameter = (control_h - 6. * self.scale).max(0.);
                    let knob_x = left
                        + if b.checked {
                            (track_w - diameter - 3. * self.scale).max(0.)
                        } else {
                            3. * self.scale
                        };
                    // On the filled track the knob contrasts with the accent;
                    // a text-coloured knob vanished on a white accent.
                    let mut knob = if b.checked {
                        crate::theme::contrast(accent)
                    } else {
                        text_color
                    };
                    if state.disabled {
                        knob[3] *= 0.45;
                    }
                    paint_surface(
                        p,
                        &mut shapes,
                        [knob_x, top + 3. * self.scale, diameter, diameter],
                        diameter * 0.5,
                        knob,
                    );
                }
                let width = (r[2] - leading).max(0.1);
                let [_, height] = p.measure_styled(&b.text, &b.text_style, width);
                p.ui_text_styled(
                    &mut glyphs,
                    &b.text,
                    [r[0] + leading, r[1] + (r[3] - height) * 0.5, width, height],
                    &b.text_style,
                    color,
                );
            }
            Kind::Badge => {
                let radius = b.radius_spec(self.scale);
                paint_surface(
                    p,
                    &mut shapes,
                    r,
                    radius,
                    b.style.background.unwrap_or(c.selected),
                );
                paint_border(
                    p,
                    &mut shapes,
                    r,
                    radius,
                    b.style
                        .border_width
                        .unwrap_or(if b.style.border_color.is_some() {
                            self.scale
                        } else {
                            0.
                        }),
                    b.style.border_color.unwrap_or(c.border),
                );
                p.ui_text_styled(
                    &mut glyphs,
                    &b.text,
                    [
                        r[0] + 10. * self.scale,
                        r[1] + 5. * self.scale,
                        (r[2] - 20. * self.scale).max(0.),
                        (r[3] - 10. * self.scale).max(0.),
                    ],
                    &b.text_style,
                    text_color,
                );
            }
            Kind::Spacer => {
                paint_overrides(p, &mut shapes, r, &b.style, &b.ext, self.scale);
            }
            // Hairlines land on whole device pixels: at a fractional position
            // a one-pixel line spreads over two rows at partial strength.
            Kind::Separator => paint_surface(
                p,
                &mut shapes,
                on_pixels(r),
                b.radius_spec(self.scale),
                // A transparent background is no colour: fall through to
                // `.color(..)` and then the theme's line colour.
                b.style
                    .background
                    .filter(|c| c[3] > 0.)
                    .or(b.style.color)
                    .or(b.style.border_color)
                    .unwrap_or(if ui.is_legacy() { c.line } else { c.border }),
            ),
        }
        if let Some(image) = &b.image {
            let border = b.style.border_width.unwrap_or(
                if b.kind == Kind::Panel || b.style.border_color.is_some() {
                    self.scale
                } else {
                    0.
                },
            );
            let inner = [
                r[0] + border,
                r[1] + border,
                (r[2] - 2. * border).max(0.),
                (r[3] - 2. * border).max(0.),
            ];
            if inner[2] > 0. && inner[3] > 0. {
                p.ui_clip_begin(
                    &mut shapes,
                    ClipRegion::Rounded {
                        bounds: inner,
                        radii: b.radii(self.scale).map(|v| (v - border).max(0.)),
                    },
                );
                let mut image = image.clone();
                image.opacity *= b.style.background_opacity;
                p.ui_image(&mut shapes, r, &image, self.scale);
                p.ui_clip_end(&mut shapes);
            }
        }
        for path in &b.canvas.paths {
            let physical = path
                .path
                .clone()
                .transformed([self.scale, 0., 0., self.scale, r[0], r[1]]);
            match path.style.as_deref() {
                None => {
                    if let Some(color) = ui.resolve(&path.color) {
                        p.ui_path(
                            &mut shapes,
                            &physical,
                            color,
                            path.stroke.map(|w| w * self.scale),
                        );
                    }
                }
                Some(style) => {
                    let stroke = style
                        .stroke
                        .as_ref()
                        .filter(|s| s.is_valid())
                        .map(|s| s.scaled(self.scale))
                        .or_else(|| {
                            path.stroke
                                .map(|w| crate::graphics::StrokeStyle::new(w * self.scale))
                        });
                    let stops: Vec<(f32, [f32; 4])> = style
                        .gradient
                        .as_ref()
                        .filter(|g| g.valid())
                        .map(|g| {
                            g.stops
                                .iter()
                                .filter_map(|(at, c)| ui.resolve(c).map(|c| (*at, c)))
                                .collect()
                        })
                        .unwrap_or_default();
                    let gradient = style
                        .gradient
                        .as_ref()
                        .filter(|_| stops.len() >= 2)
                        .map(|g| (g, stops.as_slice()));
                    let color = ui
                        .resolve(&path.color)
                        .or_else(|| stops.first().map(|s| s.1));
                    if let Some(color) = color {
                        p.ui_styled_path(&mut shapes, &physical, color, stroke.as_ref(), gradient);
                    }
                }
            }
        }
        // A separator's clip moves with its snapped line.
        let clip = if b.kind == Kind::Separator {
            let [x, y, w, h] = on_pixels(r);
            Rect::new(x, y, w, h)
                .and_then(|line| intersection(line, b.ancestor_clip))
                .unwrap_or(b.clip)
        } else {
            b.clip
        };
        PaintBatch {
            clip,
            shapes,
            glyphs,
        }
    }
    fn state_for_box(&self, b: &LayoutBox) -> ButtonState {
        if let Some(state) = b.detached_state {
            return state;
        }
        ButtonState {
            hovered: self.hovered.as_deref() == Some(&b.id) || self.visual_hover.contains(&b.id),
            pressed: (self.capture.as_deref() == Some(&b.id)
                && self.hovered.as_deref() == Some(&b.id))
                || self.keyboard.as_deref() == Some(&b.id),
            // Focus-visible: rings and focus styles follow keyboard focus;
            // a click focuses quietly, except text fields, which show focus.
            focused: self.focused.as_deref() == Some(&b.id)
                && (self.focus_visible || b.editor.is_some()),
            disabled: !b.enabled,
        }
    }
}
#[derive(Clone, Copy)]
enum RadiusSpec {
    Uniform(f32),
    Corners([f32; 4]),
}
impl From<f32> for RadiusSpec {
    fn from(v: f32) -> Self {
        Self::Uniform(v)
    }
}
impl LayoutBox {
    /// The text the box shows (labels, paragraphs; empty for containers).
    pub fn text(&self) -> &str {
        &self.text
    }
    fn radius_spec(&self, scale: f32) -> RadiusSpec {
        self.style.corners.map_or(
            RadiusSpec::Uniform(self.style.radius.unwrap_or(
                match self.kind {
                    Kind::Panel => 12.,
                    Kind::Button => 7.,
                    Kind::Checkbox | Kind::Toggle => 6.,
                    Kind::Badge => 8.,
                    _ => 0.,
                } * scale,
            )),
            RadiusSpec::Corners,
        )
    }
    fn radii(&self, scale: f32) -> [f32; 4] {
        let radii = match self.radius_spec(scale) {
            RadiusSpec::Uniform(v) => [v; 4],
            RadiusSpec::Corners(v) => v,
        };
        let [_, _, w, h] = self.bounds.bounds();
        radii.map(|r| r.min(w * 0.5).min(h * 0.5))
    }
}
fn has_visual_patch(e: &Effects) -> bool {
    e.animation.is_some()
        || e.animations.iter().any(Option::is_some)
        || std::iter::once(&e.base).chain(&e.states).any(|s| {
            s.color.is_some()
                || s.background.is_some()
                || s.border_color.is_some()
                || s.border_width.is_some()
        })
}
fn resolved_shadow(shadow: &Shadow, scale: f32, ui: &UiTheme) -> ResolvedShadow {
    ResolvedShadow {
        color: ui.resolve(&shadow.color).unwrap(),
        blur: shadow.blur * scale,
        spread: shadow.spread * scale,
        offset: shadow.offset.map(|v| v * scale),
        inset: shadow.inset,
    }
}
fn apply_patch(v: &mut Visual, patch: &VisualStyle, scale: f32, ui: &UiTheme) {
    if let Some(t) = patch.transform {
        v.transform = t;
    }
    if let Some(c) = patch.color.as_deref().and_then(|v| ui.resolve(v)) {
        v.color = c;
    }
    if let Some(c) = patch.background.as_deref().and_then(|v| ui.resolve(v)) {
        v.background = c;
    }
    if let Some(c) = patch.border_color.as_deref().and_then(|v| ui.resolve(v)) {
        v.border = c;
        if patch.border_width.is_none() && v.width == 0. {
            v.width = scale;
        }
    }
    if let Some(w) = patch.border_width {
        v.width = w * scale;
    }
    if let Some(o) = patch.opacity {
        v.opacity = o;
    }
    if let Some(s) = &patch.shadow {
        v.shadow = Some(resolved_shadow(s, scale, ui));
    }
    if let Some(g) = &patch.glow {
        v.glow = Some(resolved_shadow(&g.0, scale, ui));
    }
    if let Some([x, y]) = patch.offset {
        v.offset = [x * scale, y * scale];
    }
}
fn visual_target(b: &LayoutBox, state: ButtonState, ui: &UiTheme, scale: f32) -> Visual {
    let theme = &ui.legacy_theme();
    let c = ui.colors();
    let base = b.style.background.unwrap_or(match b.kind {
        Kind::Button if b.primary => b.style.accent_color.unwrap_or(c.accent),
        Kind::Button | Kind::Badge => c.selected,
        Kind::Panel => c.panel,
        Kind::Text if b.editor.is_some() => c.panel,
        _ => [0.; 4],
    });
    let color = b
        .style
        .color
        .unwrap_or(if b.kind == Kind::Button && b.primary {
            ui.palette.on_primary
        } else if b.kind == Kind::Separator {
            // A divider's colour is its line, not text.
            c.border
        } else {
            match b.tone {
                Tone::Muted => c.muted,
                Tone::Accent => c.accent,
                _ => c.text,
            }
        });
    let background = if matches!(b.kind, Kind::Checkbox | Kind::Toggle)
        && b.style.background.is_none()
        && (state.hovered || state.pressed)
    {
        let mut bg = c.selected;
        bg[3] = if state.pressed { 0.7 } else { 0.35 };
        bg
    } else if interactive_box(b) {
        state_surface(base, state, theme)
    } else {
        base
    };
    let mut v = Visual {
        transform: crate::motion::Transform2D::new(),
        color,
        background,
        border: b.style.border_color.unwrap_or(c.border),
        width: b.style.border_width.unwrap_or(
            if b.kind == Kind::Panel || b.style.border_color.is_some() {
                scale
            } else {
                0.
            },
        ),
        opacity: 1.,
        shadow: None,
        glow: None,
        offset: [b.ext.offset[0] * scale, b.ext.offset[1] * scale],
    };
    apply_patch(&mut v, &b.effects.base, scale, ui);
    if state.disabled {
        apply_patch(&mut v, &b.effects.disabled, scale, ui);
    }
    if !state.disabled {
        for (i, active) in [(2, state.focused), (0, state.hovered), (1, state.pressed)] {
            if active {
                apply_patch(&mut v, &b.effects.states[i], scale, ui);
            }
        }
    }
    if b.kind == Kind::Button && state.disabled {
        v.color[3] *= 0.45;
    }
    v.background[3] *= b.style.background_opacity;
    if let Some(slot) = b.effects.carousel_slot {
        v.transform = v
            .transform
            .translate(f32::from(slot) * b.bounds.bounds()[2] / scale, 0.);
    }
    v
}
fn state_surface(mut surface: [f32; 4], state: ButtonState, theme: &Theme) -> [f32; 4] {
    if state.hovered && !state.disabled {
        for v in &mut surface[..3] {
            *v = (*v + 0.06).min(1.);
        }
    }
    if state.pressed {
        for v in &mut surface[..3] {
            *v *= 0.8;
        }
    }
    if state.disabled {
        for (v, bg) in surface[..3].iter_mut().zip(theme.background) {
            *v = (*v + bg) * 0.5;
        }
    }
    surface
}
/// A thin line's rectangle on whole device pixels, at least one pixel thick.
/// Edges round up, as clip masks do, so the line stays inside its own clip.
fn on_pixels([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [x.ceil(), y.ceil(), w.round().max(1.), h.round().max(1.)]
}
fn paint_surface<P: Painter>(
    p: &P,
    out: &mut Vec<P::Shape>,
    bounds: [f32; 4],
    radius: impl Into<RadiusSpec>,
    color: [f32; 4],
) {
    if bounds[2] > 0. && bounds[3] > 0. && color[3] > 0. {
        match radius.into() {
            RadiusSpec::Uniform(r) => p.card_round(out, bounds, r, color),
            RadiusSpec::Corners(r) => p.card_corners(out, bounds, r, color),
        }
    }
}
fn paint_overrides<P: Painter>(
    p: &P,
    out: &mut Vec<P::Shape>,
    r: [f32; 4],
    style: &ResolvedStyle,
    ext: &BoxExtras,
    scale: f32,
) {
    let radius = style.corners.map_or(
        RadiusSpec::Uniform(style.radius.unwrap_or(0.)),
        RadiusSpec::Corners,
    );
    if let Some(background) = style.background {
        paint_surface(p, out, r, radius, background);
    }
    if let Some(color) = style.border_color {
        let width = style.border_width.unwrap_or(scale);
        if ext.border_sides.is_some() || ext.border_style != super::extras::BorderStyle::Solid {
            paint_border_edges(
                p,
                out,
                r,
                radius,
                width,
                color,
                ext.border_sides.unwrap_or(super::extras::Sides::ALL),
                ext.border_style,
            );
        } else {
            paint_border(p, out, r, radius, width, color);
        }
    }
}
/// Straight border edges: only the chosen sides, solid, dashed or dotted.
/// Corners are square, as with Tailwind's single-side borders.
#[allow(clippy::too_many_arguments)]
fn paint_border_edges<P: Painter>(
    p: &P,
    out: &mut Vec<P::Shape>,
    [x, y, w, h]: [f32; 4],
    radius: RadiusSpec,
    width: f32,
    color: [f32; 4],
    sides: super::extras::Sides,
    style: super::extras::BorderStyle,
) {
    use super::extras::{BorderStyle, Sides};
    if width <= 0. || color[3] <= 0. {
        return;
    }
    let inset = width * 0.5;
    // Solid borders follow rounded corners: each chosen side stops where its
    // corners start to curve, and every corner that touches a chosen side is
    // drawn as an arc, so a top border on a sheet with rounded top corners
    // traces the sheet's outline instead of cutting straight across it.
    // Patterned borders keep square ends, so dashes stay even.
    let limit = (w.min(h) * 0.5).max(0.);
    let [tl, tr, br, bl] = match (style, radius) {
        (BorderStyle::Solid, RadiusSpec::Uniform(r)) => [r; 4],
        (BorderStyle::Solid, RadiusSpec::Corners(r)) => r,
        _ => [0.; 4],
    }
    .map(|r| {
        if r.is_finite() {
            r.clamp(0., limit)
        } else {
            0.
        }
    });
    for (radius, centre, start, touches) in [
        (tl, [x + tl, y + tl], 180_f32, Sides::TOP | Sides::LEFT),
        (tr, [x + w - tr, y + tr], 270., Sides::TOP | Sides::RIGHT),
        (
            br,
            [x + w - br, y + h - br],
            0.,
            Sides::BOTTOM | Sides::RIGHT,
        ),
        (bl, [x + bl, y + h - bl], 90., Sides::BOTTOM | Sides::LEFT),
    ] {
        if radius <= inset || sides.0 & touches.0 == 0 {
            continue;
        }
        let r = radius - inset;
        let point = |i: u32| {
            let a = (start + i as f32 * 90. / 12.).to_radians();
            [centre[0] + r * a.cos(), centre[1] + r * a.sin()]
        };
        for i in 0..12 {
            p.card_line(out, point(i), point(i + 1), width, color);
        }
    }
    let [tl, tr, br, bl] = [tl, tr, br, bl].map(|r| if r > inset { r } else { 0. });
    let (dash, gap) = match style {
        BorderStyle::Solid => (f32::INFINITY, 0.),
        BorderStyle::Dashed => (width * 4., width * 3.),
        BorderStyle::Dotted => (width, width * 1.5),
    };
    for (side, a, b) in [
        (Sides::TOP, [x + tl, y + inset], [x + w - tr, y + inset]),
        (
            Sides::BOTTOM,
            [x + bl, y + h - inset],
            [x + w - br, y + h - inset],
        ),
        (Sides::LEFT, [x + inset, y + tl], [x + inset, y + h - bl]),
        (
            Sides::RIGHT,
            [x + w - inset, y + tr],
            [x + w - inset, y + h - br],
        ),
    ] {
        if !sides.contains(side) {
            continue;
        }
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let dir = [
            (b[0] - a[0]) / length.max(1e-3),
            (b[1] - a[1]) / length.max(1e-3),
        ];
        let mut t = 0.;
        while t < length {
            let end = (t + dash).min(length);
            p.card_line(
                out,
                [a[0] + dir[0] * t, a[1] + dir[1] * t],
                [a[0] + dir[0] * end, a[1] + dir[1] * end],
                width,
                color,
            );
            t = end + gap;
            if gap == 0. {
                break;
            }
        }
    }
}
/// Draw a true outline rather than overpainting a filled border, so RGBA fills stay correct.
fn paint_border<P: Painter>(
    p: &P,
    out: &mut Vec<P::Shape>,
    [x, y, w, h]: [f32; 4],
    radius: impl Into<RadiusSpec>,
    width: f32,
    color: [f32; 4],
) {
    let radius = match radius.into() {
        RadiusSpec::Uniform(r) => r,
        RadiusSpec::Corners(r) => {
            p.card_outline(out, [x, y, w, h], r, width, color);
            return;
        }
    };
    let width = width.min(w * 0.5).min(h * 0.5);
    if width <= 0. || color[3] <= 0. {
        return;
    }
    let inset = width * 0.5;
    let x = x + inset;
    let y = y + inset;
    let w = w - width;
    let h = h - width;
    let r = (radius - inset).max(0.).min(w * 0.5).min(h * 0.5);
    let mut line = |a, b| p.card_line(out, a, b, width, color);
    line([x + r, y], [x + w - r, y]);
    line([x + w, y + r], [x + w, y + h - r]);
    line([x + w - r, y + h], [x + r, y + h]);
    line([x, y + h - r], [x, y + r]);
    if r > 0. {
        for (cx, cy, start) in [
            (x + w - r, y + r, -90.),
            (x + w - r, y + h - r, 0.),
            (x + r, y + h - r, 90.),
            (x + r, y + r, 180.),
        ] {
            for i in 0..8 {
                let a = (start + i as f32 * 11.25).to_radians();
                let b = (start + (i + 1) as f32 * 11.25).to_radians();
                line(
                    [cx + r * a.cos(), cy + r * a.sin()],
                    [cx + r * b.cos(), cy + r * b.sin()],
                );
            }
        }
    }
}
fn paint_scrollbars<P: Painter>(
    p: &P,
    out: &mut Vec<P::Shape>,
    b: &LayoutBox,
    ui: &UiTheme,
    s: f32,
) {
    if b.scrollbars == super::Scrollbars::Hidden {
        return;
    }
    let mut color = ui.palette.muted;
    color[3] *= 0.65;
    for axis in 0..2 {
        if let Some(geometry) = scrollbar_geometry(b, s, axis) {
            p.card_round(out, geometry.thumb, 1.5 * s, color);
        }
    }
}
fn interactive_node(n: &Node) -> bool {
    #[cfg(feature = "rust-ui")]
    let code = n.ext.code.is_some();
    #[cfg(not(feature = "rust-ui"))]
    let code = false;
    interactive(n.kind)
        || n.editor.is_some()
        || n.slider.is_some()
        || n.split_handle.is_some()
        || n.on_activate_input.is_some()
        || n.on_input_key.is_some()
        || code
}
fn interactive_box(b: &LayoutBox) -> bool {
    #[cfg(feature = "rust-ui")]
    let custom = b.on_activate_input.is_some() || b.on_input_key.is_some() || b.ext.code.is_some();
    #[cfg(not(feature = "rust-ui"))]
    let custom = false;
    interactive(b.kind)
        || b.editor.is_some()
        || b.slider.is_some()
        || b.split_handle.is_some()
        || custom
}
#[cfg(not(feature = "rust-ui"))]
impl Runtime {
    fn scope_allows_id(&self, _: &str) -> bool {
        true
    }
}
fn interactive(kind: Kind) -> bool {
    matches!(kind, Kind::Button | Kind::Checkbox | Kind::Toggle)
}
fn checked(n: &Node, values: &Bindings) -> bool {
    n.bind_checked.as_ref().map_or(n.checked, |name| {
        matches!(values.get(name), Some(Value::Bool(true)))
    })
}
#[derive(Clone, Debug, PartialEq)]
struct ResolvedStyle {
    color_specs: [Option<String>; 4],
    background_opacity: f32,
    layout: ResolvedLayout,
    text: TextStyle,
    color: Option<[f32; 4]>,
    background: Option<[f32; 4]>,
    border_color: Option<[f32; 4]>,
    accent_color: Option<[f32; 4]>,
    border_width: Option<f32>,
    radius: Option<f32>,
    round_full: bool,
    corner_rules: Option<[Rounding; 4]>,
    corners: Option<[f32; 4]>,
    depth: usize,
    /// Inside a `.selectable(true)` container: text can be selected.
    selectable: bool,
    /// The selectable container's `on_select_text` handler.
    select_handler: Option<String>,
}
/// Resolve once per layout, so measurement, allocation, placement, and hits agree.
#[derive(Clone, Debug, PartialEq)]
struct ResolvedLayout {
    axis: usize,
    padding: [f32; 4],
    gap: f32,
    /// Gap between wrapped lines / grid rows (the cross axis).
    cross_gap: f32,
    /// Physical explicit size (fixed or responsive), fraction, min and max.
    size: [Option<f32>; 2],
    fraction: [Option<f32>; 2],
    min: [Option<f32>; 2],
    max: [Option<f32>; 2],
    aspect: Option<f32>,
    hidden: bool,
    justify: Option<super::extras::Justify>,
    wrap: bool,
    grid: Option<super::extras::GridColumns>,
    span: usize,
}
impl ResolvedLayout {
    fn new(n: &Node, scale: f32, logical_width: f32) -> Self {
        let axis = if n.kind == Kind::Stack {
            n.responsive
                .direction
                .as_ref()
                .map_or(n.direction, |v| *v.resolve(logical_width))
                .axis()
        } else {
            usize::from(n.kind != Kind::Row)
        };
        let mut padding = n.padding_sides();
        for (value, rule) in padding.iter_mut().zip(&n.responsive.padding) {
            if let Some(rule) = rule {
                *value = *rule.resolve(logical_width);
            }
        }
        let e = &n.ext;
        let width = e
            .responsive_width
            .as_ref()
            .map(|r| *r.resolve(logical_width))
            .or(n.width);
        Self {
            axis,
            padding: padding.map(|v| v * scale),
            gap: n.responsive.gap[axis]
                .as_ref()
                .map_or(n.main_gap(axis), |v| *v.resolve(logical_width))
                * scale,
            cross_gap: n.responsive.gap[1 - axis]
                .as_ref()
                .map_or(n.main_gap(1 - axis), |v| *v.resolve(logical_width))
                * scale,
            size: [width.map(|v| v * scale), n.height.map(|v| v * scale)],
            fraction: e.fraction,
            min: e.min.map(|v| v.map(|v| v * scale)),
            max: e.max.map(|v| v.map(|v| v * scale)),
            aspect: e.aspect,
            hidden: e
                .visible
                .as_ref()
                .is_some_and(|v| !*v.resolve(logical_width)),
            justify: e.justify,
            wrap: e.wrap,
            grid: e.grid,
            span: usize::from(e.span.max(1)),
        }
    }
}
impl ResolvedStyle {
    fn resolve_colors(&mut self, ui: &UiTheme) {
        let resolved = self
            .color_specs
            .each_ref()
            .map(|v| v.as_deref().and_then(|v| ui.resolve(v)));
        [
            self.color,
            self.background,
            self.border_color,
            self.accent_color,
        ] = resolved;
    }
    fn surface_override(&self) -> bool {
        self.background.is_some()
            || self.border_color.is_some()
            || self.border_width.is_some()
            || self.radius.is_some()
            || self.corners.is_some()
    }
}
#[derive(Clone, Default)]
struct InheritedStyle {
    selectable: bool,
    select_handler: Option<String>,
    family: Option<String>,
    size: Option<f32>,
    /// The product of every `text_scale` above.
    scale: Option<f32>,
    weight: Option<u16>,
    italic: Option<bool>,
    tracking: Option<f32>,
    tabular: Option<bool>,
    align: Option<super::extras::TextAlign>,
    line_height: Option<f32>,
    color: Option<String>,
}
fn resolve_styles(
    n: &Node,
    inherited: &InheritedStyle,
    scale: f32,
    logical_width: f32,
    out: &mut StyleMap,
    depth: usize,
) {
    let mut text = inherited.clone();
    if let Some(family) = &n.style.font_family {
        text.family = Some(family.clone());
    }
    text.size = n.style.font_size.or(n.font_size).or(text.size);
    if let Some(k) = n.style.text_scale {
        text.scale = Some(text.scale.unwrap_or(1.) * k);
    }
    text.weight = n.style.font_weight.or(text.weight);
    text.italic = n
        .style
        .font_style
        .map(|v| matches!(v, FontSlant::Italic))
        .or(text.italic);
    text.tracking = n.style.letter_spacing.or(text.tracking);
    text.tabular = n.style.tabular_figures.or(text.tabular);
    text.align = n.style.text_align.or(text.align);
    text.line_height = n.style.line_height.or(text.line_height);
    if let Some(size) = n.ext.responsive_font_size.as_ref() {
        text.size = Some(*size.resolve(logical_width));
    }
    text.color = n.style.color.clone().or(text.color);
    if let Some(selectable) = n.ext.selectable {
        text.selectable = selectable;
    }
    if n.on_select_text.is_some() {
        text.select_handler = n.on_select_text.clone();
    }
    let default_size = if matches!(n.kind, Kind::Button | Kind::Badge) {
        12.
    } else {
        14.
    };
    out.insert(
        node_key(n),
        ResolvedStyle {
            color_specs: [
                // A divider is a line, not text: only its own colour counts,
                // never the text colour of what contains it.
                if n.kind == Kind::Separator {
                    n.style.color.clone()
                } else {
                    text.color.clone()
                },
                n.style.background.clone(),
                n.style.border_color.clone(),
                n.style.accent_color.clone(),
            ],
            background_opacity: n.style.background_opacity.unwrap_or(1.),
            layout: ResolvedLayout::new(n, scale, logical_width),
            text: TextStyle {
                family: text.family.clone().unwrap_or_else(|| "system".into()),
                size: text.size.unwrap_or(default_size) * text.scale.unwrap_or(1.) * scale,
                weight: text.weight.unwrap_or(400),
                italic: text.italic.unwrap_or(false),
                tracking: text.tracking.unwrap_or(0.),
                tabular_figures: text.tabular.unwrap_or(false),
                align: text.align.unwrap_or_default(),
                line_height: text.line_height.unwrap_or(0.),
                max_lines: n.style.max_lines.unwrap_or(0),
                no_wrap: n.style.no_wrap.unwrap_or(false),
                underline: n.style.underline.unwrap_or(false),
                strikethrough: n.style.strikethrough.unwrap_or(false),
                runs: n
                    .ext
                    .spans
                    .iter()
                    .map(|s| TextRun {
                        start: s.start,
                        end: s.end,
                        family: s.family.clone(),
                        weight: s.weight,
                        italic: s.italic,
                        scale: s.scale.map(|p| f32::from(p) / 100.),
                        color: None,
                    })
                    .collect(),
            },
            color: text.color.as_deref().and_then(parse_color),
            background: n.style.background.as_deref().and_then(parse_color),
            border_color: n.style.border_color.as_deref().and_then(parse_color),
            accent_color: n.style.accent_color.as_deref().and_then(parse_color),
            border_width: n.style.border_width.map(|w| w * scale),
            radius: n.style.radius.and_then(|r| match r {
                Rounding::Radius(v) => Some(v * scale),
                Rounding::Full => None,
            }),
            round_full: n.style.radius == Some(Rounding::Full),
            corner_rules: n.style.corners,
            corners: None,
            depth,
            selectable: text.selectable,
            select_handler: text.select_handler.clone(),
        },
    );
    for child in &n.children {
        resolve_styles(child, &text, scale, logical_width, out, depth + 1);
    }
}
/// Text and button/link labels share decoration geometry. Default controls
/// remain unchanged; adapters without line metrics retain their existing fallback.
fn paint_text_decorations<P: DocumentPainter>(
    p: &mut P,
    shapes: &mut Vec<P::Shape>,
    text: &str,
    bounds: [f32; 4],
    style: &TextStyle,
    color: [f32; 4],
    scale: f32,
) {
    if !(style.underline || style.strikethrough) {
        return;
    }
    let size = style.size;
    let thickness = (size / 14.).max(scale).round().max(1.);
    for [x, baseline, width] in p.ui_text_lines(text, bounds, style) {
        for (on, y) in [
            (style.underline, baseline + size * 0.14),
            (style.strikethrough, baseline - size * 0.3),
        ] {
            if on && width > 0. {
                let y = y.round() + thickness * 0.5;
                p.card_line(shapes, [x, y], [x + width, y], thickness, color);
            }
        }
    }
}
/// Rich text: run colours, code backgrounds behind their ranges, glyphs,
/// then per-run underline and strikethrough.
#[allow(clippy::too_many_arguments)]
fn paint_rich_text<P: DocumentPainter>(
    p: &mut P,
    shapes: &mut Vec<P::Shape>,
    glyphs: &mut Vec<P::Glyph>,
    b: &LayoutBox,
    r: [f32; 4],
    ui: &crate::UiTheme,
    text_color: [f32; 4],
    scale: f32,
    hovered_link: Option<usize>,
) {
    let mut style = b.text_style.clone();
    for (run, span) in style.runs.iter_mut().zip(&b.ext.spans) {
        run.color = span.color.as_deref().and_then(|c| ui.resolve(c));
    }
    let size = style.size;
    for span in &b.ext.spans {
        let Some(background) = span.background.as_deref().and_then(|c| ui.resolve(c)) else {
            continue;
        };
        // A chip slightly wider than its glyphs and inset from the line box.
        let (pad, inset) = ((size * 0.2).round().max(scale), (size * 0.08).round());
        for [x, top, w, h, _] in p.text_range_rects(&b.text, r, &b.text_style, span.start..span.end)
        {
            p.card_round(
                shapes,
                [x - pad, top + inset, w + 2. * pad, (h - 2. * inset).max(1.)],
                (3. * scale).min(h * 0.5),
                background,
            );
        }
    }
    p.ui_text_styled(glyphs, &b.text, r, &style, text_color);
    let thickness = (size / 14.).max(scale).round().max(1.);
    for (i, (run, span)) in style.runs.iter().zip(&b.ext.spans).enumerate() {
        // Links underline while hovered.
        let underline = span.underline || hovered_link == Some(i);
        if !(underline || span.strikethrough) {
            continue;
        }
        let color = run.color.unwrap_or(text_color);
        for [x, _, w, _, baseline] in
            p.text_range_rects(&b.text, r, &b.text_style, span.start..span.end)
        {
            for (on, y) in [
                (underline, baseline + size * 0.14),
                (span.strikethrough, baseline - size * 0.3),
            ] {
                if on && w > 0. {
                    let y = y.round() + thickness * 0.5;
                    p.card_line(shapes, [x, y], [x + w, y], thickness, color);
                }
            }
        }
    }
}
fn text(n: &Node, values: &Bindings) -> String {
    n.bind_text
        .as_ref()
        .and_then(|name| match values.get(name) {
            Some(Value::Text(v)) => Some(v.clone()),
            _ => None,
        })
        .or_else(|| n.text.clone())
        .or_else(|| n.label.clone())
        .unwrap_or_default()
}
fn enabled(n: &Node, values: &Bindings) -> bool {
    n.enabled
        && n.bind_enabled
            .as_ref()
            .is_none_or(|name| matches!(values.get(name), Some(Value::Bool(true))))
}
fn shift_region(region: ClipRegion, [dx, dy]: [f32; 2]) -> ClipRegion {
    match region {
        ClipRegion::Rounded { bounds, radii } => ClipRegion::Rounded {
            bounds: [bounds[0] + dx, bounds[1] + dy, bounds[2], bounds[3]],
            radii,
        },
        ClipRegion::Circle { bounds } => ClipRegion::Circle {
            bounds: [bounds[0] + dx, bounds[1] + dy, bounds[2], bounds[3]],
        },
        ClipRegion::Path(p) => ClipRegion::Path(p.transformed([1., 0., 0., 1., dx, dy])),
    }
}
/// Move `b` by `d` physical pixels, like a paint-only transform: it is
/// clipped by real clipping ancestors (its effect clip, as shadows are), not
/// by its parent's padding box, so a drifting card never loses an edge.
fn translate_box(b: &mut LayoutBox, d: [f32; 2]) -> bool {
    let [x, y, w, h] = b.bounds.bounds();
    let Some(bounds) = Rect::new(x + d[0], y + d[1], w, h) else {
        return false;
    };
    b.bounds = bounds;
    b.ancestor_clip = b.effect_clip;
    b.clip = intersection(bounds, b.effect_clip).unwrap_or(b.effect_clip);
    b.content_clip = b.content_clip.take().map(|r| shift_region(r, d));
    true
}
/// Move every descendant of `boxes[start]` (preorder, by depth, up to the end
/// of the slice) by `d` physical pixels and recompute clips, clip regions and
/// visibility exactly as `place` derives them from their parents.
/// `boxes[start]` must already hold its final geometry.
fn translate_descendants(boxes: &mut [LayoutBox], start: usize, d: [f32; 2]) -> bool {
    struct Context {
        clip: Rect,
        effect: Rect,
        regions: Vec<ClipRegion>,
        visible: bool,
    }
    let context = |b: &LayoutBox| {
        let mut regions = b.clip_regions.clone();
        regions.extend(b.content_clip.clone());
        let [x, y, w, h] = b.bounds.bounds();
        let [top, right, bottom, left] = b.style.layout.padding;
        let inner = Rect::new(
            x + left,
            y + top,
            (w - (left + right)).max(0.),
            (h - (top + bottom)).max(0.),
        )
        .and_then(|r| intersection(r, b.clip));
        Context {
            clip: inner.unwrap_or(b.clip),
            effect: if b.content_clip.is_some() {
                b.clip
            } else {
                b.effect_clip
            },
            regions,
            visible: b.layout_visible && inner.is_some(),
        }
    };
    let depth = boxes[start].depth;
    let mut stack = vec![context(&boxes[start])];
    for b in &mut boxes[start + 1..] {
        if b.depth <= depth {
            break;
        }
        stack.truncate(b.depth - depth);
        let Some(parent) = stack.last() else {
            return false;
        };
        let [x, y, w, h] = b.bounds.bounds();
        let Some(bounds) = Rect::new(x + d[0], y + d[1], w, h) else {
            return false;
        };
        let visible_part = intersection(bounds, parent.clip);
        b.bounds = bounds;
        b.clip = visible_part.unwrap_or(parent.clip);
        b.layout_visible = parent.visible && visible_part.is_some();
        b.ancestor_clip = parent.clip;
        b.effect_clip = parent.effect;
        b.clip_regions = parent.regions.clone();
        b.content_clip = b.content_clip.take().map(|r| shift_region(r, d));
        stack.push(context(b));
    }
    true
}
/// Paint-time ambient motion: drift subtrees and spin canvases for `now`.
fn apply_ambient(boxes: &mut [LayoutBox], now: Duration, scale: f32, affine_float: bool) {
    use super::effects::AmbientKind;
    for i in 0..boxes.len() {
        let Some(ambient) = boxes[i].effects.ambient else {
            continue;
        };
        let angle = ambient.turns(now) * std::f32::consts::TAU;
        match ambient.kind {
            AmbientKind::Float(_) if affine_float => {}
            AmbientKind::Float([ax, ay]) => {
                // An ellipse: smooth, periodic, never a straight bounce.
                let d = [ax * angle.sin() * scale, ay * angle.cos() * scale];
                if translate_box(&mut boxes[i], d) {
                    translate_descendants(boxes, i, d);
                }
            }
            AmbientKind::Pulse(min) => {
                // Smooth breathing: 1 at the start of the cycle, `min` halfway.
                let wave = 0.5 + 0.5 * angle.cos();
                boxes[i].ext.pulse = Some(min + (1. - min) * wave);
            }
            AmbientKind::Spin => {
                let [_, _, w, h] = boxes[i].bounds.bounds();
                let (cx, cy) = (w / scale * 0.5, h / scale * 0.5);
                let (sin, cos) = angle.sin_cos();
                let m = [
                    cos,
                    sin,
                    -sin,
                    cos,
                    cx - cos * cx + sin * cy,
                    cy - sin * cx - cos * cy,
                ];
                for path in &mut Arc::make_mut(&mut boxes[i].canvas).paths {
                    path.path = std::mem::take(&mut path.path).transformed(m);
                }
            }
        }
    }
}
fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let [x, y, w, h] = a.bounds();
    let [bx, by, bw, bh] = b.bounds();
    let l = x.max(bx);
    let t = y.max(by);
    Rect::new(l, t, (x + w).min(bx + bw) - l, (y + h).min(by + bh) - t)
}
/// Resolved styles by node id. Hashed: auto ids share long prefixes, so an
/// ordered map spends layout comparing strings.
type StyleMap = crate::fasthash::FxHashMap<usize, ResolvedStyle>;
/// A node's identity within one installed document (its address). Style and
/// measure caches are rebuilt whenever the document is replaced, so this
/// never outlives the node; it avoids hashing id strings on the hot path.
fn node_key(n: &Node) -> usize {
    std::ptr::from_ref(n) as usize
}
/// Reusing measurements across recompositions. A node is *unchanged* when
/// the previous document had a node with the same id, equal fields and the
/// same child ids, and all its children are unchanged; at layout time its
/// resolved style (and its whole subtree's) must also match. Measurement is
/// a pure function of exactly those inputs plus the available size, so the
/// previous pass's results for such subtrees seed the new pass's memo.
#[derive(Default)]
struct Reuse {
    /// New node address → old node address, for unchanged nodes.
    unchanged: crate::fasthash::FxHashMap<usize, usize>,
    /// The previous document's styles (keyed by old addresses) and style key.
    styles: Option<(([u32; 2], usize), StyleMap)>,
    /// Measurements from the latest layout of the current document, and the
    /// bindings it used; these become "previous" at the next replacement.
    memo: MeasureMemo,
    bindings: Option<Bindings>,
    previous_memo: MeasureMemo,
    previous_bindings: Option<Bindings>,
    /// Measurements carried over by the latest layout (diagnostics).
    last_reused: usize,
}
impl Reuse {
    fn prepare(
        &mut self,
        old: &mut Document,
        new_root: &mut Node,
        previous_styles: Option<(([u32; 2], usize), StyleMap)>,
    ) {
        self.unchanged.clear();
        self.previous_memo = std::mem::take(&mut self.memo);
        self.previous_bindings = self.bindings.take();
        self.styles = previous_styles;
        if self.styles.is_none() || self.previous_memo.is_empty() {
            return;
        }
        // Match by position: a child is a candidate when the same index in
        // the old parent holds the same id. Views keep their shape between
        // recompositions; reordered parts just lose reuse (never correctness).
        fn walk(
            new: &mut Node,
            old: &mut Node,
            out: &mut crate::fasthash::FxHashMap<usize, usize>,
        ) -> bool {
            if new.id != old.id || new.children.len() != old.children.len() {
                // Still match what lines up underneath.
                for (n, o) in new.children.iter_mut().zip(old.children.iter_mut()) {
                    if n.id == o.id {
                        walk(n, o, out);
                    }
                }
                return false;
            }
            let mut children_same = true;
            for (n, o) in new.children.iter_mut().zip(old.children.iter_mut()) {
                children_same &= n.id == o.id && walk(n, o, out);
            }
            if !children_same {
                return false;
            }
            // Compare the nodes themselves: detach the (already compared)
            // child lists; moving a Vec keeps its children where they are.
            let (nc, oc) = (
                std::mem::take(&mut new.children),
                std::mem::take(&mut old.children),
            );
            let same = *new == *old;
            new.children = nc;
            old.children = oc;
            if same {
                out.insert(node_key(new), node_key(old));
            }
            same
        }
        walk(new_root, old.root_mut_for_reuse(), &mut self.unchanged);
    }
    /// Seed `memo` with previous measurements of subtrees whose nodes and
    /// resolved styles are unchanged. Returns how many entries were reused.
    fn seed(
        &mut self,
        root: &Node,
        styles: &StyleMap,
        style_key: ([u32; 2], usize),
        values: &Bindings,
        memo: &mut MeasureMemo,
    ) -> usize {
        let usable = !self.unchanged.is_empty()
            && self.previous_bindings.as_ref() == Some(values)
            && self
                .styles
                .as_ref()
                .is_some_and(|(key, _)| key.0 == style_key.0);
        if !usable {
            self.unchanged.clear();
            return 0;
        }
        let old_styles = &self.styles.as_ref().unwrap().1;
        // Subtrees whose styles also match: old address → new address.
        let mut clean = crate::fasthash::FxHashMap::<usize, usize>::default();
        fn styled(
            n: &Node,
            styles: &StyleMap,
            old_styles: &StyleMap,
            unchanged: &crate::fasthash::FxHashMap<usize, usize>,
            clean: &mut crate::fasthash::FxHashMap<usize, usize>,
        ) -> bool {
            let mut all = true;
            for c in &n.children {
                all &= styled(c, styles, old_styles, unchanged, clean);
            }
            let key = node_key(n);
            let Some(&old) = unchanged.get(&key) else {
                return false;
            };
            let same = all
                && match (styles.get(&key), old_styles.get(&old)) {
                    (Some(a), Some(b)) => a == b,
                    _ => false,
                };
            if same {
                clean.insert(old, key);
            }
            same
        }
        styled(root, styles, old_styles, &self.unchanged, &mut clean);
        let mut reused = 0;
        for (&(old, w, h, axes), size) in &self.previous_memo {
            if let Some(&new) = clean.get(&old) {
                memo.insert((new, w, h, axes), *size);
                reused += 1;
            }
        }
        // One-shot: the next layout of this document measures afresh.
        self.unchanged.clear();
        reused
    }
}
/// Per-layout-pass measurement memo. The document is immutable during a
/// pass, so a node's address identifies it without cloning its id string.
type MeasureMemo = crate::fasthash::FxHashMap<(usize, u32, u32, [bool; 2]), [f32; 2]>;
/// Natural scroll sizing propagates through automatic-size descendants. Explicit
/// dimensions establish a bounded inner layout again (so spacers still fill a
/// fixed-height panel). Auto keeps the cross axis bounded for responsive flex.
/// Explicit size on `axis` (fixed, responsive or a fraction of `avail`), physical.
fn fixed_size(l: &ResolvedLayout, axis: usize, avail: f32) -> Option<f32> {
    l.size[axis].or(l.fraction[axis].map(|f| f * avail))
}
fn has_fixed(l: &ResolvedLayout, axis: usize) -> bool {
    l.size[axis].is_some() || l.fraction[axis].is_some()
}
/// Apply min/max, never exceeding the space actually available.
fn clamp_axis(l: &ResolvedLayout, axis: usize, value: f32, avail: f32) -> f32 {
    let mut v = value;
    if let Some(max) = l.max[axis] {
        v = v.min(max);
    }
    if let Some(min) = l.min[axis] {
        v = v.max(min);
    }
    v.min(avail).max(0.)
}
/// A scroll descendant's natural extent is not bounded by the finite probe
/// used to measure it. Still honour explicit min/max; fixed containers reset
/// natural sizing for their own children through `natural_children`.
fn clamp_measured_axis(
    l: &ResolvedLayout,
    axis: usize,
    value: f32,
    avail: f32,
    natural: bool,
) -> f32 {
    clamp_axis(l, axis, value, if natural { f32::MAX } else { avail })
}
/// The box a node occupies inside the area its parent allocated: explicit
/// sizes, min/max and aspect. Unset axes fill the area, as before. Fractions
/// were already resolved against the parent's space when it allocated the
/// area, so here they fill it rather than applying a second time.
fn sized_box(l: &ResolvedLayout, avail: [f32; 2]) -> [f32; 2] {
    let mut size = [0.; 2];
    for a in 0..2 {
        size[a] = clamp_axis(
            l,
            a,
            l.size[a].map_or(avail[a], |v| v.min(avail[a])),
            avail[a],
        );
    }
    if let Some(ratio) = l.aspect {
        if has_fixed(l, 1) && !has_fixed(l, 0) {
            size[0] = clamp_axis(l, 0, size[1] * ratio, avail[0]);
        } else {
            size[1] = clamp_axis(l, 1, size[0] / ratio, avail[1]);
        }
    }
    size
}
/// Takes part in flow layout: not an overlay and not hidden at this width.
fn in_flow(c: &Node, styles: &StyleMap) -> bool {
    c.overlay.is_none() && !styles[&node_key(c)].layout.hidden
}
fn natural_children(n: &Node, l: &ResolvedLayout, inherited: [bool; 2]) -> [bool; 2] {
    let main = l.axis;
    let mut axes = [
        inherited[0] && !has_fixed(l, 0),
        inherited[1] && !has_fixed(l, 1),
    ];
    if let Some(mode) = n.surface.scroll {
        let own = if mode == super::Scroll::Auto {
            let mut own = [false; 2];
            own[main] = true;
            own
        } else {
            mode.axes()
        };
        for a in 0..2 {
            axes[a] |= own[a];
        }
    }
    axes
}
/// Leading offset and extra per-gap space for `count` items with `free` space.
fn justify_spacing(j: Option<super::extras::Justify>, free: f32, count: usize) -> (f32, f32) {
    use super::extras::Justify::*;
    let free = free.max(0.);
    let n = count.max(1) as f32;
    match j {
        None | Some(Start) => (0., 0.),
        Some(Center) => (free * 0.5, 0.),
        Some(End) => (free, 0.),
        Some(SpaceBetween) if count > 1 => (0., free / (n - 1.)),
        Some(SpaceBetween) => (0., 0.),
        Some(SpaceAround) => (free / n * 0.5, free / n),
        Some(SpaceEvenly) => (free / (n + 1.), free / (n + 1.)),
    }
}
/// Gaps between columns and between rows, whatever the container's axis.
fn grid_gaps(l: &ResolvedLayout) -> (f32, f32) {
    if l.axis == 1 {
        (l.cross_gap, l.gap)
    } else {
        (l.gap, l.cross_gap)
    }
}
type Cells = Vec<(usize, [f32; 4])>;
/// Grid cells (child index, x, y, w, h relative to the content origin) and
/// the total height. Items fill rows left to right, honour column spans and
/// stretch to their row's height.
#[allow(clippy::too_many_arguments)]
fn grid_cells(
    n: &Node,
    columns: super::extras::GridColumns,
    width: f32,
    avail_h: f32,
    v: &Bindings,
    m: &mut impl TextMetrics,
    s: f32,
    memo: &mut MeasureMemo,
    styles: &StyleMap,
    natural: [bool; 2],
) -> (Cells, f32) {
    let l = &styles[&node_key(n)].layout;
    let (col_gap, row_gap) = grid_gaps(l);
    let count = match columns {
        super::extras::GridColumns::Count(c) => usize::from(c.max(1)),
        super::extras::GridColumns::MinWidth(min) => {
            (((width + col_gap) / (min * s + col_gap)).floor() as usize).max(1)
        }
    };
    let col_w = ((width - col_gap * (count - 1) as f32) / count as f32).max(0.);
    let mut cells: Cells = vec![];
    let mut rows: Vec<f32> = vec![];
    let (mut col, mut row) = (0, 0);
    for (i, child) in n.children.iter().enumerate() {
        if !in_flow(child, styles) {
            continue;
        }
        let span = styles[&node_key(child)].layout.span.min(count);
        if col + span > count {
            col = 0;
            row += 1;
        }
        let w = col_w * span as f32 + col_gap * (span - 1) as f32;
        let h = intrinsic(child, [w, avail_h], v, m, s, memo, styles, natural)[1];
        if rows.len() <= row {
            rows.push(0.);
        }
        rows[row] = rows[row].max(h);
        cells.push((i, [col as f32 * (col_w + col_gap), row as f32, w, 0.]));
        col += span;
        if col >= count {
            col = 0;
            row += 1;
        }
    }
    let mut tops = Vec::with_capacity(rows.len());
    let mut y = 0.;
    for h in &rows {
        tops.push(y);
        y += h + row_gap;
    }
    let total = (y - row_gap).max(0.);
    for cell in &mut cells {
        let r = cell.1[1] as usize;
        cell.1[1] = tops[r];
        cell.1[3] = rows[r];
    }
    (cells, total)
}
/// Wrapped row lines: items keep their natural size and break onto a new
/// line when the next would overflow; lines are justified and cross-aligned.
#[allow(clippy::too_many_arguments)]
fn wrap_cells(
    n: &Node,
    width: f32,
    avail_h: f32,
    v: &Bindings,
    m: &mut impl TextMetrics,
    s: f32,
    memo: &mut MeasureMemo,
    styles: &StyleMap,
    natural: [bool; 2],
) -> (Cells, [f32; 2]) {
    let l = &styles[&node_key(n)].layout;
    let (gap, line_gap) = (l.gap, l.cross_gap);
    let mut lines: Vec<Vec<(usize, [f32; 2])>> = vec![vec![]];
    let mut used = 0.;
    for (i, child) in n.children.iter().enumerate() {
        if !in_flow(child, styles) {
            continue;
        }
        let size = intrinsic(child, [width, avail_h], v, m, s, memo, styles, natural);
        let line = lines.last_mut().unwrap();
        let need = if line.is_empty() {
            size[0]
        } else {
            used + gap + size[0]
        };
        if !line.is_empty() && need > width + 0.01 {
            lines.push(vec![(i, size)]);
            used = size[0];
        } else {
            line.push((i, size));
            used = need;
        }
    }
    let mut cells: Cells = vec![];
    let (mut y, mut widest) = (0., 0_f32);
    for line in lines.iter().filter(|l| !l.is_empty()) {
        let line_w: f32 =
            line.iter().map(|(_, s)| s[0]).sum::<f32>() + gap * (line.len() - 1) as f32;
        let line_h = line.iter().fold(0_f32, |h, (_, s)| h.max(s[1]));
        widest = widest.max(line_w);
        let (lead, extra) = justify_spacing(l.justify, width - line_w, line.len());
        let mut x = lead;
        for (i, size) in line {
            let dy = match n.align {
                Align::Center => (line_h - size[1]) * 0.5,
                Align::End => line_h - size[1],
                _ => 0.,
            };
            let h = if n.align == Align::Stretch {
                line_h
            } else {
                size[1]
            };
            cells.push((*i, [x, y + dy, size[0], h]));
            x += size[0] + gap + extra;
        }
        y += line_h + line_gap;
    }
    (cells, [widest, (y - line_gap).max(0.)])
}
#[allow(clippy::too_many_arguments)]
fn intrinsic(
    n: &Node,
    avail: [f32; 2],
    v: &Bindings,
    m: &mut impl TextMetrics,
    s: f32,
    memo: &mut MeasureMemo,
    styles: &StyleMap,
    natural_axes: [bool; 2],
) -> [f32; 2] {
    let key = (
        node_key(n),
        avail[0].to_bits(),
        avail[1].to_bits(),
        natural_axes,
    );
    if let Some(size) = memo.get(&key) {
        return *size;
    }
    let resolved = &styles[&node_key(n)];
    let lay = &resolved.layout;
    let limit = [0, 1].map(|a| {
        let base = fixed_size(lay, a, avail[a]).map_or(avail[a], |v| {
            if natural_axes[a] {
                v
            } else {
                v.min(avail[a])
            }
        });
        lay.max[a].map_or(base, |max| base.min(max))
    });
    let [top, right, bottom, left] = lay.padding;
    let inset_size = [left + right, top + bottom];
    let content = [
        (limit[0] - inset_size[0]).max(0.1),
        (limit[1] - inset_size[1]).max(0.1),
    ];
    let style = &resolved.text;
    let child_natural = natural_children(n, lay, natural_axes);
    let mut size = match n.kind {
        Kind::Text if n.editor.is_some() => [
            content[0],
            if n.editor.as_ref().is_some_and(|e| e.multiline) {
                128. * s
            } else {
                36. * s
            },
        ],
        Kind::Text => m.measure_styled(&text(n, v), style, content[0]),
        Kind::Button | Kind::Checkbox | Kind::Toggle => {
            let [w, h] = m.measure_styled(&text(n, v), style, 1_000_000.);
            let leading = match n.kind {
                Kind::Checkbox => 36.,
                Kind::Toggle => 60.,
                _ => 28.,
            };
            [w + leading * s, (38. * s).max(h + 16. * s)]
        }
        Kind::Badge => {
            let [w, h] = m.measure_styled(&text(n, v), style, (content[0] - 20. * s).max(0.1));
            // Outward physical-pixel rounding prevents padding add/subtract
            // roundoff from rewrapping the last glyph at paint time.
            [w.ceil() + 20. * s, h + 10. * s]
        }
        Kind::Separator => [content[0], s],
        Kind::Spacer | Kind::Canvas => [0., 0.],
        Kind::ZStack => {
            let mut result = [0_f32; 2];
            for child in n.children.iter().filter(|c| in_flow(c, styles)) {
                let size = intrinsic(child, content, v, m, s, memo, styles, child_natural);
                for axis in 0..2 {
                    result[axis] = result[axis].max(size[axis]);
                }
            }
            [result[0] + inset_size[0], result[1] + inset_size[1]]
        }
        _ if lay.grid.is_some() => {
            let (_, total) = grid_cells(
                n,
                lay.grid.unwrap(),
                content[0],
                content[1],
                v,
                m,
                s,
                memo,
                styles,
                child_natural,
            );
            [content[0] + inset_size[0], total + inset_size[1]]
        }
        _ if lay.wrap && lay.axis == 0 => {
            let (_, [w, h]) = wrap_cells(
                n,
                content[0],
                content[1],
                v,
                m,
                s,
                memo,
                styles,
                child_natural,
            );
            [w + inset_size[0], h + inset_size[1]]
        }
        _ => {
            let (sizes, gap) = child_sizes(n, content, v, m, s, memo, styles, child_natural);
            let axis = styles[&node_key(n)].layout.axis;
            let mut result = [0_f32; 2];
            for size in sizes {
                result[axis] += size[axis];
                result[1 - axis] = result[1 - axis].max(size[1 - axis]);
            }
            result[axis] += gap
                * n.children
                    .iter()
                    .filter(|c| in_flow(c, styles))
                    .count()
                    .saturating_sub(1) as f32;
            [result[0] + inset_size[0], result[1] + inset_size[1]]
        }
    };
    if has_fixed(lay, 0) {
        size[0] = limit[0];
    }
    if has_fixed(lay, 1) {
        size[1] = limit[1];
    }
    if let Some(ratio) = lay.aspect {
        if has_fixed(lay, 1) && !has_fixed(lay, 0) {
            size[0] = size[1] * ratio;
        } else {
            size[1] = size[0] / ratio;
        }
    }
    if n.flex > 0. {
        if let Some(mode) = n.surface.scroll {
            let axes = mode.axes();
            if axes[0] && !has_fixed(lay, 0) {
                size[0] = 0.;
            }
            if axes[1] && !has_fixed(lay, 1) {
                size[1] = 0.;
            }
        }
    }
    let result = [
        clamp_measured_axis(lay, 0, size[0], avail[0], natural_axes[0]),
        clamp_measured_axis(lay, 1, size[1], avail[1], natural_axes[1]),
    ];
    memo.insert(key, result);
    result
}
#[allow(clippy::too_many_arguments)]
fn child_sizes(
    n: &Node,
    available: [f32; 2],
    v: &Bindings,
    m: &mut impl TextMetrics,
    s: f32,
    memo: &mut MeasureMemo,
    styles: &StyleMap,
    natural_axes: [bool; 2],
) -> (Vec<[f32; 2]>, f32) {
    let axis = styles[&node_key(n)].layout.axis;
    let requested_gap = styles[&node_key(n)].layout.gap;
    let gap = if natural_axes[axis] {
        requested_gap
    } else {
        requested_gap.min(
            available[axis]
                / n.children
                    .iter()
                    .filter(|c| in_flow(c, styles))
                    .count()
                    .max(1) as f32,
        )
    };
    let room = (available[axis]
        - gap
            * n.children
                .iter()
                .filter(|c| in_flow(c, styles))
                .count()
                .saturating_sub(1) as f32)
        .max(0.);
    let mut sizes: Vec<_> = n
        .children
        .iter()
        .map(|child| {
            if !in_flow(child, styles) {
                [0.; 2]
            } else {
                intrinsic(child, available, v, m, s, memo, styles, natural_axes)
            }
        })
        .collect();
    let natural: f32 = sizes.iter().map(|size| size[axis]).sum();
    let total_flex: f32 = n
        .children
        .iter()
        .filter(|c| in_flow(c, styles))
        .map(|child| child.flex)
        .sum();
    for (size, child) in sizes.iter_mut().zip(&n.children) {
        if !in_flow(child, styles) {
            continue;
        }
        if natural > room
            && natural > 0.
            && !natural_axes[axis]
            && !n.surface.scroll.is_some_and(|mode| mode.axes()[axis])
        {
            size[axis] *= room / natural;
        } else if !natural_axes[axis] && total_flex > 0. && room > natural {
            size[axis] += (room - natural) * child.flex / total_flex;
        }
        size[axis] = clamp_measured_axis(
            &styles[&node_key(child)].layout,
            axis,
            size[axis],
            available[axis],
            natural_axes[axis],
        );
        if axis == 0 {
            let measured = intrinsic(
                child,
                [size[0], available[1]],
                v,
                m,
                s,
                memo,
                styles,
                natural_axes,
            );
            size[1] = measured[1];
        }
    }
    (sizes, gap)
}
/// Row heights of one variable-height list: measured when mounted,
/// estimated otherwise. Logical pixels.
#[derive(Clone, Debug, Default)]
pub(crate) struct LazyHeights {
    count: usize,
    generation: u64,
    /// Negative: not measured yet.
    measured: Vec<f32>,
    /// Last jump-to-index request handled.
    request: u32,
}
impl LazyHeights {
    fn sync(&mut self, count: usize, generation: u64) {
        if self.count != count || self.generation != generation || self.measured.len() != count {
            self.count = count;
            self.generation = generation;
            self.measured = vec![-1.; count];
        }
    }
    fn height(&self, i: usize, estimates: &[f32]) -> f32 {
        match self.measured.get(i) {
            Some(&h) if h >= 0. => h,
            _ => estimates.get(i).copied().unwrap_or(0.),
        }
    }
    /// Top of row `i` (or the total height for `i == count`) with `gap`
    /// between rows.
    fn top(&self, i: usize, estimates: &[f32], gap: f32) -> f32 {
        (0..i.min(self.count))
            .map(|j| self.height(j, estimates) + gap)
            .sum()
    }
    fn total(&self, estimates: &[f32], gap: f32) -> f32 {
        (self.top(self.count, estimates, gap) - gap).max(0.)
    }
    /// The row containing logical offset `y`.
    fn index_at(&self, y: f32, estimates: &[f32], gap: f32) -> usize {
        let mut top = 0.;
        for i in 0..self.count {
            top += self.height(i, estimates) + gap;
            if top > y {
                return i;
            }
        }
        self.count.saturating_sub(1)
    }
}
#[allow(clippy::too_many_arguments)]
fn place(
    n: &Node,
    area: Rect,
    ancestor: Rect,
    effect_ancestor: Rect,
    regions: &[ClipRegion],
    offsets: &mut BTreeMap<String, [f32; 2]>,
    host_scroll: &HostScroll,
    lazy: &mut BTreeMap<String, LazyHeights>,
    v: &Bindings,
    m: &mut impl TextMetrics,
    s: f32,
    out: &mut Vec<LayoutBox>,
    memo: &mut MeasureMemo,
    styles: &StyleMap,
    natural_axes: [bool; 2],
    visible: bool,
) {
    let [x, y, aw, ah] = area.bounds();
    let [w, h] = sized_box(&styles[&node_key(n)].layout, [aw, ah]);
    let Some(bounds) = Rect::new(x, y, w, h) else {
        return;
    };
    let intersection_clip = intersection(bounds, ancestor);
    let visible = visible && intersection_clip.is_some();
    let clip = intersection_clip.unwrap_or(ancestor);
    let mut resolved = styles[&node_key(n)].clone();
    if resolved.round_full {
        resolved.radius = Some(w.min(h) * 0.5);
    }
    if let Some(rules) = resolved.corner_rules {
        resolved.corners = Some(rules.map(|r| match r {
            Rounding::Radius(v) => v * s,
            Rounding::Full => w.min(h) * 0.5,
        }));
    }
    out.push(LayoutBox {
        id: n.id.clone(),
        hover_link: n.hover_link.clone(),
        kind: n.kind,
        bounds,
        clip,
        enabled: enabled(n, v),
        checked: checked(n, v),
        text_style: styles[&node_key(n)].text.clone(),
        style: resolved,
        text: if n.editor.as_ref().is_some_and(|o| o.password) {
            "<redacted>".into()
        } else {
            text(n, v)
        },
        editor: n.editor.clone(),
        #[cfg(feature = "rust-ui")]
        on_text_changed: n.on_text_changed.clone(),
        #[cfg(feature = "rust-ui")]
        on_submit: n.on_submit.clone(),
        #[cfg(feature = "rust-ui")]
        on_cancel: n.on_cancel.clone(),
        #[cfg(feature = "rust-ui")]
        on_selection: n.on_selection.clone(),
        #[cfg(feature = "rust-ui")]
        on_key: n.on_key.clone(),
        tab_stop: n.tab_stop,
        roving: n.roving.clone(),
        #[cfg(feature = "rust-ui")]
        on_activate_input: n.on_activate_input.clone(),
        #[cfg(feature = "rust-ui")]
        on_input_key: n.on_input_key.clone(),
        #[cfg(feature = "rust-ui")]
        on_key_press: n.on_key_press.clone(),
        #[cfg(feature = "rust-ui")]
        on_pointer: n.on_pointer.clone(),
        #[cfg(feature = "rust-ui")]
        on_width: n.on_width.clone(),
        #[cfg(feature = "rust-ui")]
        on_height: n.on_height.clone(),
        #[cfg(feature = "rust-ui")]
        on_drag: n.on_drag.clone(),
        #[cfg(feature = "rust-ui")]
        on_drag_start: n.on_drag_start.clone(),
        #[cfg(feature = "rust-ui")]
        on_drag_from: n.on_drag_from.clone(),
        #[cfg(feature = "rust-ui")]
        on_drag_end: n.on_drag_end.clone(),
        #[cfg(feature = "rust-ui")]
        on_hover: n.on_hover.clone(),
        #[cfg(feature = "rust-ui")]
        on_focus_within: n.on_focus_within.clone(),
        #[cfg(feature = "rust-ui")]
        on_escape: n.on_escape.clone(),
        slider: n.slider.clone(),
        action: n
            .on_activate
            .clone()
            .or_else(|| n.on_toggle_changed.clone()),
        tone: n.tone,
        primary: n.primary,
        label_flow: (n.kind == Kind::Button).then_some(n.flow).flatten(),
        disclosure: n.disclosure,
        #[cfg(feature = "rust-ui")]
        accessible_label: n.accessible_label.clone(),
        #[cfg(feature = "rust-ui")]
        access_role: n.access_role,
        #[cfg(feature = "rust-ui")]
        access_selected: n.access_selected,
        #[cfg(feature = "rust-ui")]
        access_expanded: n.access_expanded,
        #[cfg(feature = "rust-ui")]
        access_actions: n.access_actions.clone(),
        #[cfg(feature = "rust-ui")]
        access_hidden: n.access_hidden,
        #[cfg(feature = "rust-ui")]
        keeps_keyboard: n.keeps_keyboard,
        #[cfg(feature = "rust-ui")]
        access_level: n.access_level,
        #[cfg(feature = "rust-ui")]
        access_position: n.access_position,
        #[cfg(feature = "rust-ui")]
        access_set_size: n.access_set_size,
        #[cfg(feature = "rust-ui")]
        access_parent: n.access_parent.clone(),
        #[cfg(feature = "rust-ui")]
        access_table: n.access_table,
        effects: n.effects.clone(),
        depth: styles[&node_key(n)].depth,
        ancestor_clip: ancestor,
        effect_clip: effect_ancestor,
        clip_regions: regions.to_vec(),
        content_clip: None,
        image: n.surface.image.clone(),
        canvas: Arc::new(n.surface.canvas.clone()),
        transform_suppressed: false,
        #[cfg(feature = "rust-ui")]
        text_paint: None,
        frames: n.surface.frames.clone(),
        live: n.surface.live.clone(),
        embed: n.surface.embed.clone(),
        scroll_max: [0.; 2],
        scroll_offset: [0.; 2],
        scroll: n.surface.scroll,
        // Platform scroll views draw their own indicators.
        scrollbars: if host_scroll.native {
            super::Scrollbars::Hidden
        } else {
            n.surface.scrollbars
        },
        layout_visible: visible,
        split: n.split.clone(),
        split_handle: n.split_handle.clone(),
        virtual_list: n.virtual_list.clone(),
        progress: n.progress.clone(),
        detached_visual: None,
        detached_mount: 1.,
        detached_offset: [0.; 2],
        departing: false,
        detached_state: None,
        ext: BoxExtras {
            cursor: n.ext.cursor,
            offset: n.ext.offset,
            border_sides: n.ext.border_sides,
            border_style: n.ext.border_style,
            gradient: n.ext.gradient.clone(),
            pulse: None,
            label_inset: n.ext.label_inset,
            hides_with: n.ext.hides_with.clone(),
            paint_when_moved: n.ext.paint_when_moved.clone(),
            mask: n.ext.mask,
            masked: n.children.iter().any(|c| c.ext.mask.is_some()),
            reveal_handle: n.ext.reveal_handle,
            spans: n.ext.spans.clone(),
            on_link: n.ext.on_link.clone(),
            links: Vec::new(),
            #[cfg(feature = "rust-ui")]
            code: n.ext.code.clone(),
        },
    });
    let index = out.len() - 1;
    let content_clip = match n.surface.clip.as_ref() {
        Some(Clip::Bounds) => Some(ClipRegion::Rounded {
            bounds: bounds.bounds(),
            radii: [0.; 4],
        }),
        Some(Clip::Rounded) => Some(ClipRegion::Rounded {
            bounds: bounds.bounds(),
            radii: out[index].radii(s),
        }),
        Some(Clip::Circle) => Some(ClipRegion::Circle {
            bounds: bounds.bounds(),
        }),
        Some(Clip::Path(p)) => Some(ClipRegion::Path(
            p.clone().transformed([s, 0., 0., s, x, y]),
        )),
        None if n.surface.scroll.is_some() => Some(ClipRegion::Rounded {
            bounds: bounds.bounds(),
            radii: out[index].radii(s),
        }),
        None => None,
    };
    out[index].content_clip = content_clip.clone();
    let mut child_regions = regions.to_vec();
    if let Some(r) = content_clip {
        child_regions.push(r);
    }
    let child_effect = if out[index].content_clip.is_some() {
        clip
    } else {
        effect_ancestor
    };
    let [top, right, bottom, left] = styles[&node_key(n)].layout.padding;
    let mut start = [x + left, y + top];
    let mut available = [(w - (left + right)).max(0.), (h - (top + bottom)).max(0.)];
    let child_natural = natural_children(n, &styles[&node_key(n)].layout, natural_axes);
    if available.contains(&0.) {
        return;
    }
    let child_clip = Rect::new(start[0], start[1], available[0], available[1])
        .and_then(|r| intersection(r, clip));
    let child_visible = visible && child_clip.is_some();
    let child_clip = child_clip.unwrap_or(clip);
    if let Some(mode) = n.surface.scroll {
        let axes = mode.axes();
        let mut measure = available;
        // Finite measurement hints (especially for horizontal text wrapping),
        // not an extent ceiling: natural descendants retain their full size.
        for axis in 0..2 {
            if axes[axis] {
                measure[axis] = 16_384. * s;
            }
        }
        if mode == super::Scroll::Auto {
            let cross = 1 - styles[&node_key(n)].layout.axis;
            measure[cross] = n
                .children
                .iter()
                .filter_map(|child| styles[&node_key(child)].layout.size[cross])
                .fold(available[cross], |a, b| a.max(b));
        }
        let (sizes, gap) = child_sizes(n, measure, v, m, s, memo, styles, child_natural);
        let main = styles[&node_key(n)].layout.axis;
        let mut content = [0_f32; 2];
        let lay = &styles[&node_key(n)].layout;
        let arranged_height = if let Some(columns) = lay.grid {
            Some(
                grid_cells(
                    n,
                    columns,
                    available[0],
                    measure[1],
                    v,
                    m,
                    s,
                    memo,
                    styles,
                    child_natural,
                )
                .1,
            )
        } else if lay.wrap && lay.axis == 0 {
            Some(
                wrap_cells(
                    n,
                    available[0],
                    measure[1],
                    v,
                    m,
                    s,
                    memo,
                    styles,
                    child_natural,
                )
                .1[1],
            )
        } else {
            None
        };
        for size in &sizes {
            if n.kind == Kind::ZStack {
                for a in 0..2 {
                    content[a] = content[a].max(size[a]);
                }
            } else {
                content[main] += size[main];
                content[1 - main] = content[1 - main].max(size[1 - main]);
            }
        }
        if n.kind != Kind::ZStack {
            content[main] += gap
                * n.children
                    .iter()
                    .filter(|c| in_flow(c, styles))
                    .count()
                    .saturating_sub(1) as f32;
        }
        if let Some(height) = arranged_height {
            content = [available[0], height];
        }
        if let Some(list) = &n.virtual_list {
            match list.estimates.as_deref() {
                None => content[1] = list.count as f32 * list.row_height * s,
                Some(estimates) => {
                    let gap_l = gap / s;
                    let lz = lazy.entry(n.id.clone()).or_default();
                    lz.sync(list.count, list.generation);
                    // Measure the mounted rows; keep the first visible row
                    // where it was if rows above it changed height.
                    let current = offsets.get(&n.id).map(|o| o[1]);
                    let anchor = current.map(|y| lz.index_at(y, estimates, gap_l));
                    let before = anchor.map(|a| lz.top(a, estimates, gap_l));
                    for (k, size) in sizes.iter().enumerate() {
                        if let Some(slot) = lz.measured.get_mut(list.start + k) {
                            *slot = size[1] / s;
                        }
                    }
                    if let (Some(a), Some(before), Some(offset)) =
                        (anchor, before, offsets.get_mut(&n.id))
                    {
                        offset[1] += lz.top(a, estimates, gap_l) - before;
                    }
                    if let Some((row, request)) = list.scroll_to_index {
                        if request != lz.request {
                            if request != 0 {
                                let top = lz.top(row, estimates, gap_l);
                                let offset = offsets.entry(n.id.clone()).or_insert([0.; 2]);
                                offset[1] = if list.reveal_index {
                                    let height = available[1] / s;
                                    let bottom = top + lz.height(row, estimates);
                                    if top < offset[1] {
                                        top
                                    } else if bottom > offset[1] + height {
                                        (bottom - height).min(top)
                                    } else {
                                        offset[1]
                                    }
                                } else {
                                    top
                                };
                                if !list.reveal_index {
                                    offset[0] = 0.;
                                }
                            }
                            lz.request = request;
                        }
                    }
                    content[1] = lz.total(estimates, gap_l) * s;
                }
            }
        }
        let offset = offsets.entry(n.id.clone()).or_insert_with(|| {
            n.virtual_list
                .as_ref()
                .map_or([0.; 2], |list| match list.estimates.as_deref() {
                    None => [0., list.start as f32 * list.row_height],
                    Some(estimates) => [
                        0.,
                        lazy.get(&n.id)
                            .map_or(0., |lz| lz.top(list.start, estimates, gap / s)),
                    ],
                })
        });
        let inset = host_scroll.insets.get(&n.id).copied().unwrap_or([0.; 4]);
        for a in 0..2 {
            // Host insets: before (top/left) and after (bottom/right) the content.
            let (lead, trail) = match (axes[a], a) {
                (false, _) => (0., 0.),
                (true, 0) => (inset[3], inset[1]),
                (true, _) => (inset[0], inset[2]),
            };
            let max = if axes[a] {
                ((content[a] - available[a]) / s + lead + trail).max(0.)
            } else {
                0.
            };
            offset[a] = offset[a].clamp(0., max);
            out[index].scroll_max[a] = max;
            // A platform scroll view's bounce draws content past either end.
            let over = host_scroll.overscroll.get(&n.id).map_or(0., |o| o[a]);
            start[a] -= (offset[a] + over - lead) * s;
            if axes[a] {
                available[a] = available[a].max(content[a]);
            }
        }
        out[index].scroll_offset = *offset;
    }
    if let Some(list) = n.virtual_list.as_ref().filter(|l| l.estimates.is_some()) {
        let estimates = list.estimates.as_deref().unwrap_or(&[]);
        let measure = [available[0], 16_384. * s];
        let (sizes, gap) = child_sizes(n, measure, v, m, s, memo, styles, child_natural);
        let top = lazy
            .get(&n.id)
            .map_or(0., |lz| lz.top(list.start, estimates, gap / s));
        let mut y = start[1] + top * s;
        for (child, size) in n.children.iter().zip(sizes) {
            if let Some(r) = Rect::new(start[0], y, available[0], size[1].max(1.)) {
                place(
                    child,
                    r,
                    child_clip,
                    child_effect,
                    &child_regions,
                    offsets,
                    host_scroll,
                    lazy,
                    v,
                    m,
                    s,
                    out,
                    memo,
                    styles,
                    child_natural,
                    child_visible,
                );
            }
            y += size[1] + gap;
        }
        return;
    }
    if let Some(list) = &n.virtual_list {
        for (row, child) in n.children.iter().enumerate() {
            let height = list.row_height * s;
            if let Some(r) = Rect::new(
                start[0],
                start[1] + (list.start + row) as f32 * height,
                available[0],
                height,
            ) {
                place(
                    child,
                    r,
                    child_clip,
                    child_effect,
                    &child_regions,
                    offsets,
                    host_scroll,
                    lazy,
                    v,
                    m,
                    s,
                    out,
                    memo,
                    styles,
                    child_natural,
                    child_visible,
                );
            }
        }
        return;
    }
    #[cfg(feature = "rust-ui")]
    if let Some(split) = &n.split {
        let axis = if split.axis == super::Direction::Horizontal {
            0
        } else {
            1
        };
        // A responsively hidden first pane collapses the split: the second
        // pane takes the whole area and the handle is not placed.
        let collapsed = n.children.first().is_some_and(|c| !in_flow(c, styles));
        let sizes = if collapsed {
            [0., 0., available[axis]]
        } else {
            value_controls::split_sizes(available[axis], split, s)
        };
        let mut cursor = start[axis];
        for (i, (child, length)) in n.children.iter().zip(sizes).enumerate() {
            if collapsed && i < 2 {
                continue;
            }
            let mut pos = start;
            pos[axis] = cursor;
            let mut size = available;
            size[axis] = length;
            if let Some(r) = Rect::new(pos[0], pos[1], size[0], size[1]) {
                place(
                    child,
                    r,
                    child_clip,
                    child_effect,
                    &child_regions,
                    offsets,
                    host_scroll,
                    lazy,
                    v,
                    m,
                    s,
                    out,
                    memo,
                    styles,
                    child_natural,
                    child_visible,
                );
            }
            cursor += length;
        }
        return;
    }
    if n.kind == Kind::ZStack {
        let fractions = n.flow.map_or([0.5, 0.5], |flow| flow.fractions());
        for child in n.children.iter().filter(|c| in_flow(c, styles)) {
            let mut size = intrinsic(child, available, v, m, s, memo, styles, child_natural);
            if n.align == Align::Stretch {
                if !has_fixed(&styles[&node_key(child)].layout, 0) {
                    size[0] = available[0];
                }
                if !has_fixed(&styles[&node_key(child)].layout, 1) {
                    size[1] = available[1];
                }
            }
            let mut pos = [
                start[0] + (available[0] - size[0]).max(0.) * fractions[0],
                start[1] + (available[1] - size[1]).max(0.) * fractions[1],
            ];
            if let Some(options) = &n.overlay {
                if matches!(
                    options.kind,
                    super::document::OverlayKind::Popup | super::document::OverlayKind::Tooltip
                ) {
                    // Inside the layer's padding: on a phone, that keeps a
                    // menu clear of the tab bar and the keyboard.
                    let [x, y, w, h] = [start[0], start[1], available[0], available[1]];
                    if let Some(point) = options.position {
                        pos[0] = (point[0] * s).clamp(x, (x + w - size[0]).max(x));
                        let below = point[1] * s;
                        pos[1] = if below + size[1] <= y + h {
                            below
                        } else {
                            below - size[1]
                        };
                        pos[1] = pos[1].clamp(y, (y + h - size[1]).max(y));
                    } else if let Some(anchor) = options
                        .anchor
                        .as_deref()
                        .and_then(|id| out.iter().find(|b| b.id == id))
                    {
                        let [ax, ay, aw, ah] = anchor.bounds.bounds();
                        // Tooltips centre on their target; menus and
                        // popovers align with its leading edge.
                        let left = if options.kind == super::document::OverlayKind::Tooltip {
                            ax + (aw - size[0]) * 0.5
                        } else {
                            ax
                        };
                        pos[0] = left.clamp(x, (x + w - size[0]).max(x));
                        let below = ay + ah + 4. * s;
                        pos[1] = if below + size[1] <= y + h {
                            below
                        } else {
                            ay - size[1] - 4. * s
                        };
                        pos[1] = pos[1].clamp(y, (y + h - size[1]).max(y));
                    }
                }
            }
            if let Some(r) = Rect::new(pos[0], pos[1], size[0], size[1]) {
                place(
                    child,
                    r,
                    child_clip,
                    child_effect,
                    &child_regions,
                    offsets,
                    host_scroll,
                    lazy,
                    v,
                    m,
                    s,
                    out,
                    memo,
                    styles,
                    child_natural,
                    child_visible,
                );
            }
        }
        return;
    }
    let lay = &styles[&node_key(n)].layout;
    let arranged = if let Some(columns) = lay.grid {
        Some(
            grid_cells(
                n,
                columns,
                available[0],
                available[1],
                v,
                m,
                s,
                memo,
                styles,
                child_natural,
            )
            .0,
        )
    } else if lay.wrap && lay.axis == 0 {
        Some(
            wrap_cells(
                n,
                available[0],
                available[1],
                v,
                m,
                s,
                memo,
                styles,
                child_natural,
            )
            .0,
        )
    } else {
        None
    };
    if let Some(cells) = arranged {
        for (i, [cx, cy, cw, ch]) in cells {
            if let Some(r) = Rect::new(start[0] + cx, start[1] + cy, cw, ch) {
                place(
                    &n.children[i],
                    r,
                    child_clip,
                    child_effect,
                    &child_regions,
                    offsets,
                    host_scroll,
                    lazy,
                    v,
                    m,
                    s,
                    out,
                    memo,
                    styles,
                    child_natural,
                    child_visible,
                );
            }
        }
        return;
    }
    let axis = styles[&node_key(n)].layout.axis;
    let cross = 1 - axis;
    let (sizes, gap) = child_sizes(n, available, v, m, s, memo, styles, child_natural);
    let occupied = sizes.iter().map(|size| size[axis]).sum::<f32>()
        + gap
            * n.children
                .iter()
                .filter(|c| in_flow(c, styles))
                .count()
                .saturating_sub(1) as f32;
    let placement = n.flow.map(|flow| flow.fractions());
    let flowing = n.children.iter().filter(|c| in_flow(c, styles)).count();
    // Justify distributes free space; it applies when no `flow` placement is set.
    let (lead, extra) = if placement.is_none() {
        justify_spacing(lay.justify, available[axis] - occupied, flowing)
    } else {
        (0., 0.)
    };
    let mut cursor = start[axis]
        + lead
        + placement.map_or(0., |fraction| {
            (available[axis] - occupied).max(0.) * fraction[axis]
        });
    for (child, mut size) in n.children.iter().zip(sizes) {
        if !in_flow(child, styles) {
            continue;
        }
        if n.align == Align::Stretch
            || (child.kind == Kind::Spacer && !has_fixed(&styles[&node_key(child)].layout, cross))
        {
            size[cross] = available[cross];
        }
        // Columns stretch container/text by default to provide useful responsive layouts.
        if axis == 1
            && n.align == Align::Start
            && n.flow.is_none()
            && !has_fixed(&styles[&node_key(child)].layout, 0)
            && child.kind != Kind::Badge
        {
            size[cross] = available[cross];
        }
        let offset = if let Some(fraction) = placement {
            (available[cross] - size[cross]).max(0.) * fraction[cross]
        } else {
            match n.align {
                Align::Center => (available[cross] - size[cross]) * 0.5,
                Align::End => available[cross] - size[cross],
                _ => 0.,
            }
        };
        let mut pos = start;
        pos[axis] = cursor;
        pos[cross] += offset;
        if let Some(r) = Rect::new(pos[0], pos[1], size[0], size[1]) {
            place(
                child,
                r,
                child_clip,
                child_effect,
                &child_regions,
                offsets,
                host_scroll,
                lazy,
                v,
                m,
                s,
                out,
                memo,
                styles,
                child_natural,
                child_visible,
            );
        }
        cursor += size[axis] + gap + extra;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Metrics(usize);
    impl TextMetrics for Metrics {
        fn measure(&mut self, text: &str, size: f32, width: f32) -> [f32; 2] {
            self.0 += 1;
            let w = text.chars().count() as f32 * size * 0.5;
            [
                w.min(width),
                (w / width.max(0.1)).ceil().max(1.) * size * 1.2,
            ]
        }
    }
    #[cfg(feature = "rust-ui")]
    #[test]
    fn nested_scroll_natural_axes_survive_automatic_containers_but_fixed_panels_keep_spacers() {
        use crate::ui::prelude::*;
        for scale in [1., 2.] {
            for width in [600., 1120.] {
                let ui: Element<()> = vstack![vstack![
                    text("Introduction").key("intro"),
                    stack![
                        panel![text("First"), spacer(), text("Bottom").key("bottom")]
                            .key("first")
                            .height(100.)
                            .flex(1.),
                        panel![text("Second")].key("second").height(100.).flex(1.),
                    ]
                    .direction(
                        responsive(Direction::Vertical).at(Breakpoint::Md, Direction::Horizontal)
                    )
                    .gap(16., Axis::Both),
                ]
                .gap(12., Axis::Vertical)]
                .scroll(Scroll::Auto)
                .into();
                let (doc, callbacks) = ui.build().unwrap().into_parts();
                let values = Bindings::default();
                let mut runtime = Runtime::new(doc, &callbacks, &values).unwrap();
                let mut metrics = Metrics(0);
                runtime
                    .layout(
                        Viewport::new(width * scale, 760. * scale, scale).unwrap(),
                        &values,
                        &mut metrics,
                    )
                    .unwrap();
                let bounds = |id: &str| {
                    runtime
                        .boxes()
                        .iter()
                        .find(|b| b.id == id)
                        .unwrap()
                        .bounds
                        .bounds()
                        .map(|v| v / scale)
                };
                let first = bounds("first");
                let second = bounds("second");
                let axis = usize::from(width < 768.);
                assert!((second[axis] - first[axis] - first[axis + 2] - 16.).abs() < 0.01);
                assert_eq!(first[3], 100.);
                assert!(bounds("intro")[3] >= 14. * 1.2);
                // The fixed-height panel is bounded again: its spacer must fill
                // down to the panel's 12px bottom padding.
                let bottom = bounds("bottom");
                assert!((bottom[1] + bottom[3] + 12. - first[1] - first[3]).abs() < 0.01);
            }
        }
    }
    #[cfg(feature = "rust-ui")]
    #[test]
    fn long_nested_transcripts_keep_the_last_response_reachable() {
        use crate::ui::prelude::*;
        for scale in [1., 2.] {
            for compact in [false, true] {
                // Keep each label below the 8 KiB guard; use many messages
                // to test large aggregate scroll extents without invalid input.
                let replies: Vec<Element<()>> = (0..20)
                    .map(|i| {
                        vstack([vstack([text("Long response ".repeat(512))
                            .key(format!("reply-{i}"))
                            .into()])
                        .align(Align::Stretch)
                        .into()])
                        .gap(12., Axis::Vertical)
                        .align(Align::Stretch)
                        .into()
                    })
                    .collect();
                let thread: Element<()> = vstack(replies)
                    .gap(14., Axis::Vertical)
                    .align(Align::Stretch)
                    .width_fraction(1.)
                    .max_width(640.)
                    .into();
                let body = if compact {
                    thread
                } else {
                    hstack([spacer().into(), thread, spacer().into()]).into()
                };
                let ui: Element<()> = vstack([body])
                    .key("transcript")
                    .align(Align::Stretch)
                    .scroll(Scroll::Auto)
                    .into();
                let (doc, callbacks) = ui.build().unwrap().into_parts();
                let values = Bindings::default();
                let mut runtime = Runtime::new(doc, &callbacks, &values).unwrap();
                let viewport = Viewport::new(
                    if compact { 420. * scale } else { 960. * scale },
                    600. * scale,
                    scale,
                )
                .unwrap();
                let mut metrics = Metrics(0);
                runtime.layout(viewport, &values, &mut metrics).unwrap();
                let scroll = runtime
                    .boxes()
                    .iter()
                    .find(|b| b.id == "transcript")
                    .unwrap();
                // Offscreen paint boxes are culled; inspect full layout before scrolling.
                let last = runtime
                    .layout_boxes
                    .iter()
                    .find(|b| b.id == "reply-19")
                    .unwrap();
                let [_, y, _, h] = scroll.bounds.bounds();
                let [_, last_y, _, last_h] = last.bounds.bounds();
                assert!(scroll.scroll_max[1] > 16_384.);
                assert!(last_y + last_h <= y + h + scroll.scroll_max[1] * scale + 0.1);
                for _ in 0..8 {
                    runtime.scroll_at(5. * scale, 5. * scale, [0., 16_384.]);
                }
                runtime.layout(viewport, &values, &mut metrics).unwrap();
                let scroll = runtime
                    .boxes()
                    .iter()
                    .find(|b| b.id == "transcript")
                    .unwrap();
                let last = runtime.boxes().iter().find(|b| b.id == "reply-19").unwrap();
                let [_, y, _, h] = scroll.bounds.bounds();
                let [_, last_y, _, last_h] = last.bounds.bounds();
                assert!(last_y < y + h);
                assert!((last_y + last_h - y - h).abs() < 0.1);
            }
        }
    }
    const SOURCE: &str = r#"{"schema_version":1,"root":{"type":"column","id":"root","padding":10,"gap":10,"children":[{"type":"text","id":"status","bind_text":"status"},{"type":"button","id":"save","label":"Save","on_activate":"save"},{"type":"button","id":"disabled","label":"Disabled","enabled":false,"on_activate":"save"},{"type":"button","id":"reset","label":"Reset","on_activate":"reset","bind_enabled":"ready"}]}}"#;
    fn setup() -> (Runtime, Handlers<'static, usize>, Bindings) {
        let mut h = Handlers::default();
        h.on_activate("save", |c: &mut usize| *c += 1).unwrap();
        h.on_activate("reset", |c: &mut usize| *c = 0).unwrap();
        let mut v = Bindings::default();
        v.set_text("status", "Ready");
        v.set_bool("ready", true);
        (
            Runtime::new(Document::parse(SOURCE).unwrap(), &h, &v).unwrap(),
            h,
            v,
        )
    }
    fn center(r: &Runtime, id: &str) -> [f32; 2] {
        let [x, y, w, h] = r.boxes.iter().find(|b| b.id == id).unwrap().bounds.bounds();
        [x + w * 0.5, y + h * 0.5]
    }
    #[test]
    fn dpi_layout_hits_and_capture_cancellation() {
        for scale in [1., 1.5, 2., 3.] {
            let (mut r, mut h, v) = setup();
            r.layout(
                Viewport::new(400. * scale, 400. * scale, scale).unwrap(),
                &v,
                &mut Metrics(0),
            )
            .unwrap();
            let [x, y] = center(&r, "save");
            let mut count = 0;
            r.pointer_move(x, y);
            assert!(r.pointer_down(x, y));
            assert!(r.button_state("save").pressed);
            r.pointer_up(-1., -1., &mut h, &mut count).unwrap();
            assert_eq!(count, 0);
            r.pointer_down(x, y);
            r.cancel_input();
            r.pointer_up(x, y, &mut h, &mut count).unwrap();
            assert_eq!(count, 0);
            r.pointer_down(x, y);
            r.pointer_up(x, y, &mut h, &mut count).unwrap();
            assert_eq!(count, 1);
            let [x, y] = center(&r, "disabled");
            r.pointer_down(x, y);
            r.pointer_up(x, y, &mut h, &mut count).unwrap();
            assert_eq!(count, 1);
            for b in r.boxes() {
                let [x, y, w, h] = b.bounds.bounds();
                let [cx, cy, cw, ch] = b.clip.bounds();
                assert!(cx >= x && cy >= y && cx + cw <= x + w + 0.01 && cy + ch <= y + h + 0.01);
            }
        }
    }
    #[test]
    fn focus_skips_disabled_and_keyboard_repeats_do_not_activate_twice() {
        let (mut r, mut h, v) = setup();
        r.layout(Viewport::new(400., 400., 1.).unwrap(), &v, &mut Metrics(0))
            .unwrap();
        let mut count = 0;
        r.focus_next(false);
        assert_eq!(r.focused(), Some("save"));
        assert!(r.key_down());
        assert!(!r.key_down());
        r.key_up(&mut h, &mut count).unwrap();
        r.key_up(&mut h, &mut count).unwrap();
        assert_eq!(count, 1);
        r.focus_next(false);
        assert_eq!(r.focused(), Some("reset"));
        r.focus_next(false);
        assert_eq!(r.focused(), Some("save"));
        r.focus_next(true);
        assert_eq!(r.focused(), Some("reset"));
        r.key_down();
        r.focus_next(false);
        r.key_up(&mut h, &mut count).unwrap();
        assert_eq!(count, 1);
    }
    #[test]
    fn binding_updates_disable_focus_and_layout_is_cached() {
        let (mut r, _, mut v) = setup();
        let mut m = Metrics(0);
        let view = Viewport::new(400., 400., 1.).unwrap();
        assert!(r.layout(view, &v, &mut m).unwrap());
        let calls = m.0;
        assert!(!r.layout(view, &v, &mut m).unwrap());
        assert_eq!(calls, m.0);
        r.focus_next(true);
        assert_eq!(r.focused(), Some("reset"));
        v.set_bool("ready", false);
        v.set_text("status", "Changed");
        r.layout(view, &v, &mut m).unwrap();
        assert_eq!(r.focused(), None);
        assert!(r.button_state("reset").disabled);
        assert_eq!(
            r.boxes.iter().find(|b| b.id == "status").unwrap().text,
            "Changed"
        );
        v.set_text("ready", "wrong");
        assert!(r.layout(view, &v, &mut m).is_err());
    }
    #[test]
    fn reload_is_atomic_and_preserves_compatible_focus() {
        let (mut r, h, v) = setup();
        let view = Viewport::new(400., 400., 1.).unwrap();
        r.layout(view, &v, &mut Metrics(0)).unwrap();
        r.focus_next(false);
        let len = r.boxes.len();
        assert!(r.reload("{", &h, &v).is_err());
        assert_eq!(r.boxes.len(), len);
        assert_eq!(r.focused(), Some("save"));
        assert!(r
            .reload(&SOURCE.replace("\"save\"", "\"missing\""), &h, &v)
            .is_err());
        assert_eq!(r.boxes.len(), len);
        r.reload(SOURCE, &h, &v).unwrap();
        r.layout(view, &v, &mut Metrics(0)).unwrap();
        assert_eq!(r.focused(), Some("save"));
        assert!(!r.button_state("save").pressed);
    }
    #[test]
    fn narrowed_row_remeasures_wrapped_content() {
        let source=serde_json::json!({"schema_version":1,"root":{"type":"column","id":"root","children":[{"type":"row","id":"row","children":[{"type":"panel","id":"left","padding":10,"flex":1,"children":[{"type":"text","id":"left_text","text":"a".repeat(40),"font_size":10}]},{"type":"panel","id":"right","padding":10,"flex":1,"children":[{"type":"text","id":"right_text","text":"a".repeat(40),"font_size":10}]}]}]}}).to_string();
        let h = Handlers::<()>::default();
        let v = Bindings::default();
        let mut r = Runtime::new(Document::parse(&source).unwrap(), &h, &v).unwrap();
        r.layout(Viewport::new(300., 200., 1.).unwrap(), &v, &mut Metrics(0))
            .unwrap();
        let b = r.boxes.iter().find(|b| b.id == "left_text").unwrap();
        let [_, _, w, height] = b.bounds.bounds();
        assert_eq!(w, 130.);
        assert!(height >= 24., "{height}");
        assert!(
            r.boxes
                .iter()
                .find(|b| b.id == "row")
                .unwrap()
                .bounds
                .bounds()[3]
                >= 44.
        );
    }
    #[test]
    fn fixed_width_container_measures_before_height() {
        let source = r#"{"schema_version":1,"root":{"type":"column","id":"root","children":[{"type":"panel","id":"fixed","width":100,"children":[{"type":"text","id":"text","text":"abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz","font_size":10}]}]}}"#;
        let h = Handlers::<()>::default();
        let v = Bindings::default();
        let mut r = Runtime::new(Document::parse(source).unwrap(), &h, &v).unwrap();
        r.layout(Viewport::new(800., 600., 1.).unwrap(), &v, &mut Metrics(0))
            .unwrap();
        assert_eq!(
            r.boxes
                .iter()
                .find(|b| b.id == "text")
                .unwrap()
                .bounds
                .bounds()[3],
            36.
        );
    }
    #[test]
    fn invalid_scaled_viewport_does_not_panic() {
        let (mut r, _, v) = setup();
        for scale in [f32::MIN_POSITIVE, 0., 10.] {
            assert!(r
                .layout(
                    Viewport {
                        width: 100.,
                        height: 100.,
                        scale,
                        top: 0.
                    },
                    &v,
                    &mut Metrics(0)
                )
                .is_err());
        }
    }
}

#[cfg(test)]
mod style_component_tests {
    use super::*;
    #[derive(Clone, Debug, PartialEq)]
    enum Shape {
        Rectangle([f32; 4], [f32; 4]),
        Rounded([f32; 4], f32, [f32; 4]),
        Triangle([[f32; 2]; 3], [f32; 4]),
    }
    #[derive(Clone, Debug, PartialEq)]
    struct Glyph(String, TextStyle, [f32; 4]);
    struct Recorder;
    impl TextMetrics for Recorder {
        fn measure(&mut self, text: &str, size: f32, max_width: f32) -> [f32; 2] {
            [
                ((text.chars().count() as f32) * size * 0.5).min(max_width),
                size * 1.2,
            ]
        }
    }
    impl Painter for Recorder {
        type Shape = Shape;
        type Glyph = Glyph;
        fn viewport(&self) -> Viewport {
            Viewport::new(500., 500., 1.).unwrap()
        }
        fn draw_rect(&self, out: &mut Vec<Shape>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
            out.push(Shape::Rectangle([x, y, w, h], color));
        }
        fn card_round(&self, out: &mut Vec<Shape>, r: [f32; 4], radius: f32, color: [f32; 4]) {
            out.push(Shape::Rounded(r, radius, color));
        }
        fn card_triangle(&self, out: &mut Vec<Shape>, points: [[f32; 2]; 3], color: [f32; 4]) {
            out.push(Shape::Triangle(points, color));
        }
        fn card_text(&mut self, _: &mut Vec<Glyph>, _: &str, _: f32, _: f32, _: f32, _: [f32; 4]) {}
        fn draw_text_colored(
            &mut self,
            _: &mut Vec<Glyph>,
            _: &str,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: &dyn Fn(usize) -> [f32; 4],
        ) {
        }
    }
    impl DocumentPainter for Recorder {
        fn ui_text(
            &mut self,
            out: &mut Vec<Glyph>,
            text: &str,
            _: [f32; 4],
            size: f32,
            color: [f32; 4],
        ) {
            out.push(Glyph(
                text.into(),
                TextStyle {
                    size,
                    ..TextStyle::default()
                },
                color,
            ));
        }
        fn ui_text_styled(
            &mut self,
            out: &mut Vec<Glyph>,
            text: &str,
            _: [f32; 4],
            style: &TextStyle,
            color: [f32; 4],
        ) {
            out.push(Glyph(text.into(), style.clone(), color));
        }
    }
    fn center(r: &Runtime, id: &str) -> [f32; 2] {
        let [x, y, w, h] = r
            .boxes()
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .bounds
            .bounds();
        [x + w * 0.5, y + h * 0.5]
    }
    #[cfg(feature = "rust-ui")]
    #[test]
    fn padded_children_of_a_wrapping_row_keep_both_insets() {
        use crate::ui::prelude::*;
        let chip = |k: &str| -> crate::ui::Element<()> {
            hstack([text("Hello").key(format!("{k}-label")).into()])
                .key(k.to_string())
                .justify(Justify::Center)
                .align(Align::Center)
                .height(28.)
                .min_width(28.)
                .rounded(6.)
                .background("#00000010")
                .accessible_label("Hello")
                .padding(12., Edge::Left)
                .padding(12., Edge::Right)
                .hover_style(|s| s.background("#00000020"))
                .on_click_with(|_: &mut (), _| {})
                .into()
        };
        let tree: crate::ui::Element<()> = vstack([
            hstack([chip("a"), chip("b")])
                .key("plain")
                .gap(8., Axis::Horizontal)
                .into(),
            hstack([chip("c"), chip("d")])
                .key("wrapping")
                .gap(8., Axis::Horizontal)
                .wrap(true)
                .justify(Justify::Center)
                .into(),
        ])
        .key("root")
        .into();
        let (doc, h) = tree.build().unwrap().into_parts();
        let v = Bindings::default();
        let mut r = Runtime::new(doc, &h, &v).unwrap();
        r.layout(Viewport::new(800., 600., 1.).unwrap(), &v, &mut Recorder)
            .unwrap();
        let b = |id: &str| {
            r.boxes()
                .iter()
                .find(|b| b.id == id)
                .unwrap()
                .bounds
                .bounds()
        };
        for k in ["a", "c"] {
            let (outer, label) = (b(k), b(&format!("{k}-label")));
            let (left, right) = (
                label[0] - outer[0],
                outer[0] + outer[2] - label[0] - label[2],
            );
            assert!(
                (left - 12.).abs() < 0.5 && (right - 12.).abs() < 0.5,
                "{k}: insets {left} and {right}, outer {outer:?} label {label:?}"
            );
        }
    }
    #[cfg(feature = "rust-ui")]
    #[test]
    fn text_scale_multiplies_explicit_and_inherited_sizes_and_nests() {
        use crate::ui::prelude::*;
        let tree: crate::ui::Element<()> = vstack([
            text("Inherited").key("inherited").into(),
            text("Explicit").key("explicit").font_size(12.).into(),
            vstack([text("Nested").key("nested").font_size(10.).into()])
                .key("inner")
                .text_scale(2.)
                .into(),
        ])
        .key("root")
        .font_size(16.)
        .text_scale(1.25)
        .into();
        let (doc, h) = tree.build().unwrap().into_parts();
        let v = Bindings::default();
        let mut r = Runtime::new(doc, &h, &v).unwrap();
        r.layout(Viewport::new(800., 600., 1.).unwrap(), &v, &mut Recorder)
            .unwrap();
        let size = |id: &str| {
            r.boxes()
                .iter()
                .find(|b| b.id == id)
                .unwrap()
                .text_style
                .size
        };
        assert_eq!(size("inherited"), 20.);
        assert_eq!(size("explicit"), 15.);
        assert_eq!(size("nested"), 25.);
    }
    #[test]
    fn typography_inherits_and_local_overrides_take_precedence() {
        let source = r##"{"schema_version":1,"root":{"type":"column","id":"root","style":{"font_family":"serif","font_size":18,"font_weight":600,"font_style":"italic","color":"#aabbcc80","background":"#101820"},"children":[{"type":"text","id":"body","text":"Inherited"},{"type":"text","id":"override","text":"Override","font_size":24,"style":{"font_size":20,"font_style":"normal"}},{"type":"button","id":"button","label":"Apply","on_activate":"apply","style":{"font_weight":700,"color":"#ffffff","radius":12,"background":"#003366","border_color":"#abcdef","border_width":2}},{"type":"panel","id":"panel","height":40}]}}"##;
        let mut h = Handlers::<()>::default();
        h.on_activate("apply", |_| {}).unwrap();
        let v = Bindings::default();
        let mut r = Runtime::new(Document::parse(source).unwrap(), &h, &v).unwrap();
        r.layout(Viewport::new(1000., 1000., 2.).unwrap(), &v, &mut Recorder)
            .unwrap();
        let body = r.boxes().iter().find(|b| b.id == "body").unwrap();
        assert_eq!(
            body.text_style,
            TextStyle {
                family: "serif".into(),
                size: 36.,
                weight: 600,
                italic: true,
                ..Default::default()
            }
        );
        let local = r.boxes().iter().find(|b| b.id == "override").unwrap();
        assert_eq!(local.text_style.size, 40.);
        assert!(!local.text_style.italic);
        let button = r.boxes().iter().find(|b| b.id == "button").unwrap();
        assert_eq!(button.text_style.weight, 700);
        assert_eq!(button.style.radius, Some(24.));
        assert_eq!(
            r.boxes()
                .iter()
                .find(|b| b.id == "panel")
                .unwrap()
                .style
                .background,
            None
        );
        let paint = r.paint(&mut Recorder, &Theme::dark());
        assert!(
            matches!(paint[0].shapes[0], Shape::Rounded(_, _, [a, b, c, d]) if a == 16./255. && b == 24./255. && c == 32./255. && d == 1.)
        );
        assert_eq!(paint[1].glyphs[0].1, body.text_style);
        assert_eq!(
            paint[1].glyphs[0].2,
            [170. / 255., 187. / 255., 204. / 255., 128. / 255.]
        );
        let button_batch = &paint[r.boxes().iter().position(|b| b.id == "button").unwrap()];
        assert!(button_batch
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Rounded(_, radius, _) if *radius == 24.)));
        assert_eq!(button_batch.glyphs[0].2, [1.; 4]);
    }
    #[test]
    fn old_documents_keep_default_typography_and_styled_trait_defaults() {
        let source = r#"{"schema_version":1,"root":{"type":"column","id":"root","children":[{"type":"text","id":"text","text":"Body"},{"type":"button","id":"button","label":"Apply","on_activate":"apply"}]}}"#;
        let mut h = Handlers::<()>::default();
        h.on_activate("apply", |_| {}).unwrap();
        let v = Bindings::default();
        let mut r = Runtime::new(Document::parse(source).unwrap(), &h, &v).unwrap();
        r.layout(Viewport::new(500., 500., 1.).unwrap(), &v, &mut Recorder)
            .unwrap();
        assert_eq!(
            r.boxes()
                .iter()
                .find(|b| b.id == "text")
                .unwrap()
                .text_style,
            TextStyle::default()
        );
        assert_eq!(
            r.boxes()
                .iter()
                .find(|b| b.id == "button")
                .unwrap()
                .text_style
                .size,
            12.
        );
        let custom = TextStyle {
            family: "mono".into(),
            size: 30.,
            weight: 900,
            italic: true,
            ..Default::default()
        };
        assert_eq!(
            Recorder.measure_styled("test", &custom, 500.),
            Recorder.measure("test", 30., 500.)
        );
    }
    #[test]
    fn checkbox_and_toggle_emit_bool_without_mutating_host_bindings() {
        let source = r#"{"schema_version":1,"root":{"type":"column","id":"root","gap":10,"children":[{"type":"checkbox","id":"checkbox","label":"Check","bind_checked":"checked","on_toggle_changed":"change"},{"type":"toggle","id":"toggle","label":"Toggle","checked":true,"on_toggle_changed":"change"},{"type":"checkbox","id":"disabled","label":"Disabled","checked":false,"enabled":false,"on_toggle_changed":"change"},{"type":"badge","id":"badge","text":"Beta"},{"type":"separator","id":"separator"}]}}"#;
        let mut h = Handlers::default();
        h.on_toggle_changed("change", |events: &mut Vec<bool>, value| events.push(value))
            .unwrap();
        let mut values = Bindings::default();
        values.set_bool("checked", false);
        let mut r = Runtime::new(Document::parse(source).unwrap(), &h, &values).unwrap();
        let view = Viewport::new(500., 500., 1.).unwrap();
        r.layout(view, &values, &mut Recorder).unwrap();
        let mut events = vec![];
        let [x, y] = center(&r, "checkbox");
        r.pointer_down(x, y);
        assert!(r.button_state("checkbox").pressed);
        r.pointer_up(x, y, &mut h, &mut events).unwrap();
        assert_eq!(events, [true]);
        assert_eq!(values.get("checked"), Some(&Value::Bool(false)));
        assert!(
            !r.boxes()
                .iter()
                .find(|b| b.id == "checkbox")
                .unwrap()
                .checked
        );
        values.set_bool("checked", true);
        r.layout(view, &values, &mut Recorder).unwrap();
        assert!(
            r.boxes()
                .iter()
                .find(|b| b.id == "checkbox")
                .unwrap()
                .checked
        );
        r.focus_next(false);
        assert_eq!(r.focused(), Some("toggle"));
        r.key_down();
        assert!(!r.key_down());
        r.key_up(&mut h, &mut events).unwrap();
        assert_eq!(events, [true, false]);
        r.focus_next(false);
        assert_eq!(r.focused(), Some("checkbox"));
        let [x, y] = center(&r, "disabled");
        r.pointer_down(x, y);
        r.pointer_up(x, y, &mut h, &mut events).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(
            r.boxes()
                .iter()
                .find(|b| b.id == "separator")
                .unwrap()
                .bounds
                .bounds()[3],
            1.
        );
        assert!(
            r.boxes()
                .iter()
                .find(|b| b.id == "badge")
                .unwrap()
                .bounds
                .bounds()[2]
                < 500.
        );
    }
    #[test]
    fn style_radius_matches_hit_routing_and_cancellation_applies_to_checkables() {
        let source = r##"{"schema_version":1,"root":{"type":"toggle","id":"toggle","label":"Rounded","on_toggle_changed":"change","width":100,"height":40,"style":{"radius":20,"background":"#223344"}}}"##;
        let mut h = Handlers::default();
        h.on_toggle_changed("change", |events: &mut Vec<bool>, value| events.push(value))
            .unwrap();
        let values = Bindings::default();
        let mut events = vec![];
        let mut r = Runtime::new(Document::parse(source).unwrap(), &h, &values).unwrap();
        r.layout(
            Viewport::new(500., 500., 1.).unwrap(),
            &values,
            &mut Recorder,
        )
        .unwrap();
        assert!(!r.pointer_down(0., 0.));
        r.pointer_up(0., 0., &mut h, &mut events).unwrap();
        assert!(events.is_empty());
        let [x, y] = center(&r, "toggle");
        r.pointer_down(x, y);
        r.cancel_input();
        r.pointer_up(x, y, &mut h, &mut events).unwrap();
        assert!(events.is_empty());
        r.focus_next(false);
        r.key_down();
        r.cancel_input();
        r.key_up(&mut h, &mut events).unwrap();
        assert!(events.is_empty());
    }
    #[test]
    fn local_accent_colors_style_checked_controls_and_focus_without_inheriting() {
        let source = r##"{"schema_version":1,"root":{"type":"column","id":"root","style":{"accent_color":"#ff0000"},"children":[{"type":"checkbox","id":"check","label":"Checked","checked":true,"on_toggle_changed":"change","style":{"accent_color":"#a7b8fa"}},{"type":"toggle","id":"toggle","label":"Toggle","checked":true,"on_toggle_changed":"change","style":{"accent_color":"#85c8b3"}},{"type":"button","id":"button","label":"Focus","on_activate":"activate"}]}}"##;
        let mut h = Handlers::<()>::default();
        h.on_toggle_changed("change", |_, _| {}).unwrap();
        h.on_activate("activate", |_| {}).unwrap();
        let v = Bindings::default();
        let mut r = Runtime::new(Document::parse(source).unwrap(), &h, &v).unwrap();
        r.layout(Viewport::new(500., 500., 1.).unwrap(), &v, &mut Recorder)
            .unwrap();
        r.focus_next(false);
        let paint = r.paint(&mut Recorder, &Theme::dark());
        let blue = [167. / 255., 184. / 255., 250. / 255., 1.];
        let green = [133. / 255., 200. / 255., 179. / 255., 1.];
        assert!(paint[1]
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Rounded(_, _, c) if *c == blue)));
        assert!(paint[1]
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Triangle(_, c) if *c == blue)));
        assert!(paint[2]
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Rounded(_, _, c) if *c == green)));
        assert_eq!(
            r.boxes()
                .iter()
                .find(|b| b.id == "button")
                .unwrap()
                .style
                .accent_color,
            None
        );
    }
}

#[cfg(all(test, feature = "rust-ui"))]
mod scroll_shift_tests {
    use super::*;
    use crate::ui::prelude::*;
    struct Metrics;
    impl TextMetrics for Metrics {
        fn measure(&mut self, value: &str, size: f32, width: f32) -> [f32; 2] {
            let w = value.chars().count() as f32 * size * 0.5;
            [
                w.min(width),
                size * 1.2 * (w / width.max(1.)).ceil().max(1.),
            ]
        }
    }
    #[derive(Default)]
    struct App {
        text: String,
    }
    fn page(app: &App) -> Element<App> {
        let rows = (0..30).map(|i| -> Element<App> {
            if i % 7 == 3 {
                // A nested horizontal scroller inside a rounded, clipped card.
                hstack((0..12).map(|j| {
                    Element::from(
                        button(format!("Chip {i}.{j}"))
                            .key(format!("chip-{i}-{j}"))
                            .on_click(|_: &mut App| {}),
                    )
                }))
                .key(format!("strip-{i}"))
                .height(60.)
                .gap(8., Axis::Horizontal)
                .padding(10., Edge::All)
                .scroll(Scroll::Horizontal)
                .rounded(12.)
                .clip(Clip::Rounded)
                .into()
            } else {
                vstack![
                    crate::ui::text(format!("Row {i} with a longer description that wraps"))
                        .key(format!("label-{i}")),
                    button(format!("Action {i}"))
                        .key(format!("action-{i}"))
                        .on_click(|_: &mut App| {}),
                ]
                .key(format!("row-{i}"))
                .padding(12., Edge::All)
                .rounded(8.)
                .border_width(1.)
                .border_color("#888888")
                .into()
            }
        });
        let mut items: Vec<Element<App>> = vec![text_field(&app.text)
            .key("field")
            .on_change(|a: &mut App, v| a.text = v)
            .into()];
        items.extend(rows);
        hstack![
            vstack![crate::ui::text("Sidebar").key("side")]
                .key("sidebar")
                .width(120.),
            vstack(items)
                .key("page")
                .flex(1.)
                .gap(10., Axis::Vertical)
                .padding(24., Edge::Horizontal)
                .padding(16., Edge::Top)
                .scroll(Scroll::Vertical),
        ]
        .key("root")
        .align(Align::Stretch)
        .into()
    }
    fn snapshot(r: &Runtime) -> Vec<String> {
        let round = |v: f32| (v * 100.).round() / 100.;
        let rect = |r: Rect| r.bounds().map(round);
        r.layout_boxes
            .iter()
            .map(|b| {
                format!(
                    "{} {:?} {:?} {} {:?} {:?} {:?} {:?} {:?}",
                    b.id,
                    rect(b.bounds),
                    rect(b.clip),
                    b.layout_visible,
                    rect(b.ancestor_clip),
                    rect(b.effect_clip),
                    b.clip_regions.len(),
                    b.content_clip.as_ref().map(|c| match c {
                        ClipRegion::Rounded { bounds, .. } | ClipRegion::Circle { bounds } =>
                            bounds.map(round),
                        ClipRegion::Path(_) => [0.; 4],
                    }),
                    b.scroll_offset.map(round),
                )
            })
            .collect()
    }
    #[test]
    fn shifting_a_scrolled_subtree_matches_a_full_layout() {
        for scale in [1., 2.] {
            let app = App::default();
            let (d, h) = page(&app).build().unwrap().into_parts();
            let mut r = Runtime::new(d, &h, &Bindings::default()).unwrap();
            let vp = Viewport::new(640. * scale, 480. * scale, scale).unwrap();
            r.layout(vp, &Bindings::default(), &mut Metrics).unwrap();
            let (x, y) = (400. * scale, 300. * scale);
            for (i, delta) in [
                [0., 37.],
                [0., 290.5],
                [0., 1000.],
                [0., -333.],
                [0., 12.25],
            ]
            .into_iter()
            .enumerate()
            {
                assert!(r.scroll_at(x, y, delta));
                assert!(r.cache.is_some(), "fast path kept the layout ({i})");
                // Nested horizontal scroll inside the moved subtree, too.
                let strip = r.layout_boxes.iter().find(|b| b.id == "strip-3").unwrap();
                if strip.layout_visible {
                    let [sx, sy, _, sh] = strip.clip.bounds();
                    r.scroll_at(sx + 20., sy + sh * 0.5, [55., 0.]);
                }
                let shifted = snapshot(&r);
                r.invalidate_layout();
                r.layout(vp, &Bindings::default(), &mut Metrics).unwrap();
                let full = snapshot(&r);
                for (a, b) in shifted.iter().zip(&full) {
                    assert_eq!(a, b, "scale {scale}, step {i}");
                }
                assert_eq!(shifted.len(), full.len());
            }
        }
    }
}

#[cfg(all(test, feature = "rust-ui"))]
mod ambient_tests {
    use super::*;
    use crate::ui::prelude::*;
    struct Metrics;
    impl TextMetrics for Metrics {
        fn measure(&mut self, value: &str, size: f32, width: f32) -> [f32; 2] {
            [
                (value.chars().count() as f32 * size * 0.5).min(width),
                size * 1.2,
            ]
        }
    }
    fn mount(reduced: bool) -> Runtime {
        let e: Element<()> = vstack![
            vstack![crate::ui::text("Card").key("label")]
                .key("card")
                .width(100.)
                .height(60.)
                .ambient(Ambient::float(10., 6.).period_ms(4000)),
            canvas::<()>(|c| c.fill(VectorPath::rectangle(0., 0., 40., 10.), "#ff0000"))
                .key("ring")
                .width(40.)
                .height(40.)
                .ambient(Ambient::spin().period_ms(4000)),
        ]
        .key("root")
        .into();
        let (d, h) = e.build().unwrap().into_parts();
        let mut r = Runtime::new(d, &h, &Bindings::default()).unwrap();
        r.set_reduced_motion(reduced);
        r.layout(
            Viewport::new(300., 200., 1.).unwrap(),
            &Bindings::default(),
            &mut Metrics,
        )
        .unwrap();
        r
    }
    fn painted_rect(r: &Runtime, at_ms: u64) -> Vec<LayoutBox> {
        let mut motion = r.motion.borrow_mut();
        motion.now = Duration::from_millis(at_ms);
        let mut list = r.boxes.clone();
        apply_ambient(&mut list, motion.now, r.scale, false);
        list
    }
    #[test]
    fn ambient_drift_moves_paint_only_and_keeps_frames_coming() {
        let r = mount(false);
        assert!(r.is_animating());
        let card = |list: &[LayoutBox], id: &str| {
            list.iter().find(|b| b.id == id).unwrap().bounds.bounds()
        };
        let laid_out = card(&r.boxes, "card");
        // A quarter period: full x amplitude; the child moves with it.
        let quarter = painted_rect(&r, 1000);
        let moved = card(&quarter, "card");
        assert!((moved[0] - laid_out[0] - 10.).abs() < 0.01, "{moved:?}");
        let label = card(&quarter, "label");
        assert!((label[0] - card(&r.boxes, "label")[0] - 10.).abs() < 0.01);
        // Hit testing and layout still use the laid-out place.
        assert_eq!(card(&r.boxes, "card"), laid_out);
        // The spun canvas's square has rotated a quarter turn about its centre.
        let ring = quarter.iter().find(|b| b.id == "ring").unwrap();
        let original = r.boxes.iter().find(|b| b.id == "ring").unwrap();
        assert_ne!(ring.canvas, original.canvas);
    }
    #[test]
    fn a_card_drifting_into_its_parents_padding_keeps_every_edge() {
        let e: Element<()> = vstack![vstack![]
            .key("card")
            .width(100.)
            .height(40.)
            .ambient(Ambient::float(10., 0.).period_ms(4000))]
        .key("wrapper")
        .width(140.)
        .height(80.)
        .padding(20., Edge::All)
        .into();
        let (d, h) = e.build().unwrap().into_parts();
        let mut r = Runtime::new(d, &h, &Bindings::default()).unwrap();
        r.layout(
            Viewport::new(300., 200., 1.).unwrap(),
            &Bindings::default(),
            &mut Metrics,
        )
        .unwrap();
        let moved = painted_rect(&r, 1000);
        let card = moved.iter().find(|b| b.id == "card").unwrap();
        assert_eq!(
            card.clip.bounds(),
            card.bounds.bounds(),
            "not cut by padding"
        );
    }
    #[test]
    fn ambient_frames_preserve_semantic_values_and_hit_geometry() {
        let mut r = mount(false);
        let semantic = r.accessibility_nodes();
        for at in [16, 500, 1000, 2999, 4000, 8000] {
            r.advance_animations(Duration::from_millis(at));
            let _ = painted_rect(&r, at);
            assert_eq!(semantic, r.accessibility_nodes());
        }
    }

    #[test]
    fn paint_snapshots_share_vector_artwork_until_a_spin_changes_it() {
        let r = mount(false);
        let copy = r.boxes.clone();
        for (original, snapshot) in r.boxes.iter().zip(&copy) {
            assert!(Arc::ptr_eq(&original.canvas, &snapshot.canvas));
        }
        let spun = painted_rect(&r, 1000);
        let original = r.boxes.iter().find(|b| b.id == "ring").unwrap();
        let changed = spun.iter().find(|b| b.id == "ring").unwrap();
        assert!(!Arc::ptr_eq(&original.canvas, &changed.canvas));
        assert_ne!(original.canvas, changed.canvas);
        assert!(Arc::ptr_eq(
            &original.canvas,
            &copy.iter().find(|b| b.id == "ring").unwrap().canvas,
        ));
    }

    #[test]
    fn reduced_motion_stops_ambient_frames() {
        let r = mount(true);
        assert!(!r.is_animating());
    }
    #[test]
    fn invalid_ambient_is_rejected_at_build() {
        let e: Element<()> = vstack![]
            .key("bad")
            .ambient(Ambient::float(f32::NAN, 0.))
            .into();
        assert!(e.build().is_err());
        let e: Element<()> = vstack![]
            .key("bad")
            .ambient(Ambient::spin().period_ms(10))
            .into();
        assert!(e.build().is_err());
    }
}

#[cfg(all(test, feature = "rust-ui"))]
mod foundation_tests {
    use super::*;
    use crate::ui::prelude::*;
    #[derive(Clone, Debug, PartialEq)]
    enum S {
        Rect([f32; 4], [f32; 4]),
        Tri([[f32; 2]; 3], [f32; 4]),
        Layer(f32),
        Gradient([f32; 4], usize),
    }
    struct Rec;
    impl TextMetrics for Rec {
        fn measure(&mut self, value: &str, size: f32, max: f32) -> [f32; 2] {
            [
                ((value.chars().count() as f32) * size * 0.5).min(max),
                size * 1.2,
            ]
        }
    }
    impl Painter for Rec {
        type Shape = S;
        type Glyph = ();
        fn viewport(&self) -> Viewport {
            Viewport::new(400., 400., 1.).unwrap()
        }
        fn draw_rect(&self, out: &mut Vec<S>, x: f32, y: f32, w: f32, h: f32, c: [f32; 4]) {
            out.push(S::Rect([x, y, w, h], c));
        }
        fn card_triangle(&self, out: &mut Vec<S>, p: [[f32; 2]; 3], c: [f32; 4]) {
            out.push(S::Tri(p, c));
        }
        fn card_text(&mut self, _: &mut Vec<()>, _: &str, _: f32, _: f32, _: f32, _: [f32; 4]) {}
        fn draw_text_colored(
            &mut self,
            _: &mut Vec<()>,
            _: &str,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: &dyn Fn(usize) -> [f32; 4],
        ) {
        }
    }
    impl DocumentPainter for Rec {
        fn ui_text(&mut self, _: &mut Vec<()>, _: &str, _: [f32; 4], _: f32, _: [f32; 4]) {}
        fn ui_layer_begin(&mut self, out: &mut Vec<S>, opacity: f32) {
            out.push(S::Layer(opacity));
        }
        fn ui_gradient(
            &mut self,
            out: &mut Vec<S>,
            bounds: [f32; 4],
            _: [f32; 4],
            _: &Gradient,
            stops: &[(f32, [f32; 4])],
        ) {
            out.push(S::Gradient(bounds, stops.len()));
        }
    }
    struct App;
    fn mount(e: Element<App>) -> (Runtime, Handlers<'static, App>) {
        let (d, h) = e.build().unwrap().into_parts();
        let mut r = Runtime::new(d, &h, &Bindings::default()).unwrap();
        r.layout(
            Viewport::new(400., 400., 1.).unwrap(),
            &Bindings::default(),
            &mut Rec,
        )
        .unwrap();
        (r, h)
    }
    fn shapes(r: &Runtime) -> Vec<S> {
        r.paint_ui(&mut Rec, &UiTheme::light())
            .into_iter()
            .flat_map(|b| b.shapes)
            .collect()
    }
    const RED: &str = "#ff0000";
    fn red_rects(r: &Runtime) -> Vec<[f32; 4]> {
        shapes(r)
            .into_iter()
            .filter_map(|s| match s {
                S::Rect(b, [1., 0., 0., 1.]) if b[2] > 0. && b[3] > 0. => Some(b),
                _ => None,
            })
            .collect()
    }
    #[test]
    fn offset_moves_paint_but_not_layout() {
        let (r, _) = mount(
            vstack![vstack![]
                .key("box")
                .width(50.)
                .height(20.)
                .background(RED)
                .offset(10., 5.)]
            .key("root")
            .into(),
        );
        assert_eq!(red_rects(&r), vec![[10., 5., 50., 20.]]);
        assert_eq!(
            r.boxes()
                .iter()
                .find(|b| b.id == "box")
                .unwrap()
                .bounds
                .bounds()[0],
            0.
        );
    }
    #[test]
    fn hover_lift_animates_to_its_offset() {
        let (mut r, _) = mount(
            vstack![vstack![]
                .key("card")
                .width(50.)
                .height(20.)
                .background(RED)
                .hover_style(|s| s.offset(0., -4.))
                .animate_on(Interaction::Hover, Animation::linear().duration_ms(100))]
            .key("root")
            .padding(10., Edge::All)
            .into(),
        );
        r.advance_animations(Duration::ZERO);
        assert_eq!(red_rects(&r)[0][1], 10.);
        r.visual_hover.insert("card".into());
        r.advance_animations(Duration::from_millis(1));
        shapes(&r);
        r.advance_animations(Duration::from_millis(51));
        let mid = red_rects(&r)[0][1];
        assert!(mid < 10. && mid > 6., "{mid}");
        r.advance_animations(Duration::from_millis(200));
        assert_eq!(red_rects(&r)[0][1], 6.);
    }
    #[test]
    fn slide_transition_rises_into_place() {
        let (mut r, _) = mount(
            vstack![vstack![]
                .key("toast")
                .width(50.)
                .height(20.)
                .background(RED)
                .transition(
                    Transition::slide(0., 20.)
                        .duration_ms(200)
                        .easing(Easing::Linear)
                )]
            .key("root")
            .into(),
        );
        r.advance_animations(Duration::ZERO);
        let start = red_rects(&r);
        r.advance_animations(Duration::from_millis(100));
        let middle = red_rects(&r);
        r.advance_animations(Duration::from_millis(400));
        let end = red_rects(&r);
        assert_eq!(start[0][1], 20.);
        assert_eq!(middle[0][1], 10.);
        assert_eq!(end[0][1], 0.);
    }
    #[test]
    fn pulse_breathes_opacity() {
        let (mut r, _) = mount(
            vstack![vstack![]
                .key("skeleton")
                .height(20.)
                .background(RED)
                .ambient(Ambient::pulse(0.4).period_ms(1000))]
            .key("root")
            .into(),
        );
        assert!(r.is_animating());
        r.advance_animations(Duration::from_millis(500));
        let layer = shapes(&r).into_iter().find_map(|s| match s {
            S::Layer(o) => Some(o),
            _ => None,
        });
        assert!((layer.unwrap() - 0.4).abs() < 0.01, "{layer:?}");
    }
    #[test]
    fn easing_curves_and_delays() {
        let ease = Animation::linear()
            .duration_ms(100)
            .easing(Easing::CubicBezier(0.25, 0.1, 0.25, 1.));
        assert!(ease.progress(50.) > 0.7, "CSS `ease` front-loads");
        assert_eq!(ease.progress(100.), 1.);
        let delayed = Animation::linear().duration_ms(100).delay_ms(50);
        assert_eq!(delayed.progress(40.), 0.);
        assert_eq!(delayed.progress(100.), 0.5);
        assert!(Animation::ease_in().progress(50.) < 0.5);
    }
    #[test]
    fn disabled_style_applies_only_when_disabled() {
        let make = |enabled| -> Element<App> {
            vstack![button("Go")
                .key("go")
                .enabled(enabled)
                .disabled_style(|s| s.background(RED))
                .on_click(|_: &mut App| {})]
            .key("root")
            .into()
        };
        assert!(red_rects(&mount(make(true)).0).is_empty());
        assert!(!red_rects(&mount(make(false)).0).is_empty());
    }
    #[test]
    fn focus_rings_follow_the_keyboard_not_clicks() {
        let (mut r, _) = mount(
            vstack![
                button("A").key("a").on_click(|_: &mut App| {}),
                text_field("x").key("f").on_change(|_: &mut App, _| {}),
            ]
            .key("root")
            .into(),
        );
        let centre = |r: &Runtime, id: &str| {
            let [x, y, w, h] = r
                .boxes()
                .iter()
                .find(|b| b.id == id)
                .unwrap()
                .bounds
                .bounds();
            (x + w * 0.5, y + h * 0.5)
        };
        let focused = |r: &Runtime, id: &str| {
            let b = r.boxes().iter().find(|b| b.id == id).unwrap().clone();
            r.state_for_box(&b).focused
        };
        let (x, y) = centre(&r, "a");
        r.pointer_down(x, y);
        assert_eq!(r.focused(), Some("a"));
        assert!(!focused(&r, "a"), "a click focuses quietly");
        r.focus_next(false);
        assert!(focused(&r, "f"), "Tab shows focus");
        let (x, y) = centre(&r, "f");
        r.pointer_down(x, y);
        assert!(focused(&r, "f"), "text fields show focus on click");
    }
    #[test]
    fn scroll_to_brings_a_key_to_the_top_once_per_request() {
        let make =
            |request| -> Element<App> {
                vstack((0..20).map(|i| -> Element<App> {
                    vstack![].key(format!("item-{i}")).height(40.).into()
                }))
                .key("list")
                .height(200.)
                .scroll(Scroll::Vertical)
                .scroll_to("item-8", request)
                .into()
            };
        let (mut r, _) = mount(make(0));
        assert_eq!(r.scroll_offset("list")[1], 0., "initial 0 does nothing");
        let (d, h) = make(1).build().unwrap().into_parts();
        r.replace_document(d, &h, &Bindings::default()).unwrap();
        r.layout(
            Viewport::new(400., 400., 1.).unwrap(),
            &Bindings::default(),
            &mut Rec,
        )
        .unwrap();
        assert_eq!(r.scroll_offset("list")[1], 320.);
        // The reader scrolls away; the same request does not pull them back.
        r.scroll_at(10., 10., [0., -100.]);
        r.layout(
            Viewport::new(400., 400., 1.).unwrap(),
            &Bindings::default(),
            &mut Rec,
        )
        .unwrap();
        assert_eq!(r.scroll_offset("list")[1], 220.);
    }
    #[test]
    fn scroll_to_after_a_wheel_scroll_lands_on_the_key_not_off_by_the_scroll() {
        let make =
            |request| -> Element<App> {
                vstack((0..20).map(|i| -> Element<App> {
                    vstack![].key(format!("item-{i}")).height(40.).into()
                }))
                .key("list")
                .height(200.)
                .scroll(Scroll::Vertical)
                .scroll_to("item-0", request)
                .into()
            };
        let (mut r, _) = mount(make(0));
        // Wheel to the end: boxes shift in place, without a full layout.
        r.scroll_at(10., 10., [0., 600.]);
        assert_eq!(r.scroll_offset("list")[1], 600.);
        let (d, h) = make(1).build().unwrap().into_parts();
        r.replace_document(d, &h, &Bindings::default()).unwrap();
        r.layout(
            Viewport::new(400., 400., 1.).unwrap(),
            &Bindings::default(),
            &mut Rec,
        )
        .unwrap();
        assert_eq!(r.scroll_offset("list")[1], 0., "back at the top, as asked");
    }
    #[test]
    fn gradients_and_single_side_dashed_borders_paint() {
        let (r, _) = mount(
            vstack![
                vstack![]
                    .key("hero")
                    .height(40.)
                    .background_gradient(Gradient::linear(
                        90.,
                        [(0., ColorToken::Primary.into()), (1., "#00ff00".to_owned())]
                    )),
                vstack![]
                    .key("rule")
                    .height(20.)
                    .width(100.)
                    .border_color(RED)
                    .border_width(2.)
                    .border_sides(Sides::BOTTOM)
                    .border_style(BorderStyle::Dashed),
            ]
            .key("root")
            .into(),
        );
        let all = shapes(&r);
        assert!(all.contains(&S::Gradient([0., 0., 400., 40.], 2)));
        let reds: Vec<_> = all
            .iter()
            .filter_map(|s| match s {
                S::Tri(p, [1., 0., 0., 1.]) => Some(p[0][1]),
                _ => None,
            })
            .collect();
        // Dashes along the bottom edge only (y ≈ 40 + 20 − 1), several of them.
        assert!(
            reds.len() >= 10 && reds.iter().all(|y| (*y - 59.).abs() <= 1.5),
            "{reds:?}"
        );
    }
    #[test]
    fn buttons_paint_only_their_chosen_border_sides() {
        let red_ys = |sides: Option<Sides>| -> Vec<f32> {
            let mut b = crate::ui::button("Tab")
                .key("tab")
                .width(100.)
                .height(30.)
                .rounded(0.)
                .border_color(RED)
                .border_width(2.)
                .on_click(|_: &mut App| {});
            if let Some(sides) = sides {
                b = b.border_sides(sides);
            }
            let (r, _) = mount(vstack![b].key("root").into());
            shapes(&r)
                .into_iter()
                .filter_map(|s| match s {
                    S::Tri(p, [1., 0., 0., 1.]) => Some(p.map(|v| v[1])),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        // An underline: every red vertex sits on the bottom edge (y ≈ 30 − 1).
        let underline = red_ys(Some(Sides::BOTTOM));
        assert!(
            !underline.is_empty() && underline.iter().all(|y| (*y - 29.).abs() <= 1.5),
            "{underline:?}"
        );
        // Without sides the full box is still drawn, top edge included.
        assert!(red_ys(None).iter().any(|y| *y < 3.));
    }
}

#[cfg(all(test, feature = "rust-ui"))]
mod linked_hover_tests {
    use super::*;
    use crate::ui::prelude::*;
    use crate::ui::text;
    struct Metrics;
    impl TextMetrics for Metrics {
        fn measure(&mut self, text: &str, size: f32, width: f32) -> [f32; 2] {
            [(text.len() as f32 * size * 0.5).min(width), size * 1.2]
        }
    }
    fn mount(ui: Element<usize>, scale: f32) -> (Runtime, Handlers<'static, usize>) {
        let (doc, handlers) = ui.build().unwrap().into_parts();
        let mut runtime = Runtime::new(doc, &handlers, &Bindings::default()).unwrap();
        layout(&mut runtime, scale);
        (runtime, handlers)
    }
    fn layout(runtime: &mut Runtime, scale: f32) {
        runtime
            .layout(
                Viewport::new(600. * scale, 400. * scale, scale).unwrap(),
                &Bindings::default(),
                &mut Metrics,
            )
            .unwrap();
    }
    fn center(runtime: &Runtime, id: &str) -> [f32; 2] {
        let [x, y, w, h] = runtime
            .boxes
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .bounds
            .bounds();
        [x + w / 2., y + h / 2.]
    }
    fn hovered(runtime: &Runtime, id: &str) -> bool {
        let b = runtime.boxes.iter().find(|b| b.id == id).unwrap();
        runtime.state_for_box(b).hovered
    }
    fn peers() -> Element<usize> {
        vstack![
            button("Tile")
                .on_click(|_: &mut usize| {})
                .key("tile")
                .hover_link("path")
                .on_click(|n| *n += 1),
            hstack![
                text("Peer"),
                checkbox("Child", false)
                    .key("child")
                    .on_change(|n, _| *n += 10)
            ]
            .key("row")
            .hover_link("path")
            .height(40.)
            .hover_style(|s| s.background("#123456")),
            button("Other")
                .on_click(|_: &mut usize| {})
                .key("other")
                .hover_link("other")
                .on_click(|n| *n += 100),
            button("Disabled")
                .on_click(|_: &mut usize| {})
                .key("disabled")
                .hover_link("path")
                .enabled(false),
        ]
        .width(400.)
        .into()
    }
    #[test]
    fn linked_hover_is_bidirectional_paint_only_and_edge_triggered_at_both_scales() {
        for scale in [1., 2.] {
            let (mut runtime, mut handlers) = mount(peers(), scale);
            let mut app = 0;
            let focus = runtime.focused.clone();
            let [x, y] = center(&runtime, "tile");
            let outcome = runtime
                .pointer_move_outcome(x, y, &mut handlers, &mut app)
                .unwrap();
            assert!(outcome.changed && !outcome.activated);
            assert!(hovered(&runtime, "tile") && hovered(&runtime, "row"));
            assert!(!hovered(&runtime, "disabled") && !hovered(&runtime, "other"));
            assert!(!runtime.pointer_move(x + 1., y));
            assert_eq!(app, 0);
            assert_eq!(runtime.focused, focus);
            assert!(runtime.capture.is_none());
            let [x, y] = center(&runtime, "child");
            runtime.pointer_move(x, y);
            assert!(hovered(&runtime, "tile") && hovered(&runtime, "row"));
            assert_eq!(app, 0, "hovering a nested checkbox must not toggle it");
            assert!(runtime.pointer_leave());
            assert!(!hovered(&runtime, "tile") && !hovered(&runtime, "row"));
            assert!(!runtime.pointer_leave());
        }
    }
    #[test]
    fn nearest_nested_group_wins_and_cancel_clears_all_peers() {
        let (mut r, _) = mount(
            vstack![
                vstack![button("inner")
                    .on_click(|_: &mut usize| {})
                    .key("inner")
                    .hover_link("inner")]
                .key("outer")
                .hover_link("outer"),
                text("a").key("a").hover_link("outer"),
                text("b").key("b").hover_link("inner"),
            ]
            .into(),
            1.,
        );
        let [x, y] = center(&r, "inner");
        r.pointer_move(x, y);
        assert!(hovered(&r, "b"));
        assert!(!hovered(&r, "a"));
        assert!(r.cancel_input());
        assert!(!hovered(&r, "b"));
    }
    #[test]
    fn disabled_hidden_and_clipped_sources_do_not_link() {
        let ui = vstack![
            vstack![button("Cut off")
                .on_click(|_: &mut usize| {})
                .key("cut")
                .hover_link("path")]
            .height(0.)
            .clip_contents(true),
            button("hidden")
                .on_click(|_: &mut usize| {})
                .key("hidden")
                .hover_link("path")
                .visible(false),
            button("disabled")
                .on_click(|_: &mut usize| {})
                .key("disabled")
                .hover_link("path")
                .enabled(false),
            text("Peer").key("peer").hover_link("path"),
        ];
        let (mut r, _) = mount(ui.into(), 1.);
        assert!(!r.boxes.iter().any(|b| b.id == "hidden"));
        let [x, y] = center(&r, "disabled");
        r.pointer_move(x, y);
        assert!(!hovered(&r, "peer"));
        r.pointer_move(550., 350.);
        assert!(!hovered(&r, "peer"));
    }
    #[test]
    fn replacing_tree_never_retains_old_group_or_disabled_peer() {
        let (mut r, _) = mount(peers(), 1.);
        let [x, y] = center(&r, "tile");
        r.pointer_move(x, y);
        assert!(hovered(&r, "row"));
        let next: Element<usize> = vstack![
            button("new")
                .on_click(|_: &mut usize| {})
                .key("tile")
                .hover_link("new"),
            text("peer").key("row").hover_link("path")
        ]
        .into();
        let (doc, h) = next.build().unwrap().into_parts();
        r.replace_document(doc, &h, &Bindings::default()).unwrap();
        layout(&mut r, 1.);
        assert!(!hovered(&r, "row"));
        let [x, y] = center(&r, "tile");
        r.pointer_move(x, y);
        assert!(!hovered(&r, "row"));
    }
    #[test]
    fn popup_scope_blocks_background_hover_peers() {
        let (mut r, _) = mount(
            vstack![
                button("background")
                    .on_click(|_: &mut usize| {})
                    .key("background")
                    .hover_link("path"),
                context_menu(
                    button("anchor").on_click(|_: &mut usize| {}).key("anchor"),
                    [menu_item(1, "Action").key("action")]
                )
                .key("menu")
                .open(true)
                .position([200., 100.])
                .on_action(|_: &mut usize, _| {})
                .on_open_change(|_: &mut usize, _| {})
                .on_context_open(|_: &mut usize, _| {})
            ]
            .into(),
            1.,
        );
        let [x, y] = center(&r, "background");
        r.pointer_move(x, y);
        assert!(!hovered(&r, "background"));
        let [x, y] = center(&r, "action");
        r.pointer_move(x, y);
        assert!(!hovered(&r, "background"));
    }
    #[test]
    fn keys_are_bounded_and_linking_does_not_create_callbacks() {
        for key in [String::new(), "x".repeat(129)] {
            let ui: Element<usize> = text("bad").hover_link(key).into();
            assert!(ui.build().is_err());
        }
        let ui: Element<usize> = text("valid").hover_link("folder/Unicode-☀").into();
        assert!(ui.build().is_ok());
        let (mut r, mut h) = mount(text("passive").key("passive").hover_link("path").into(), 1.);
        let [x, y] = center(&r, "passive");
        let mut app = 0;
        let outcome = r.pointer_move_outcome(x, y, &mut h, &mut app).unwrap();
        assert!(!outcome.activated);
        assert_eq!(app, 0);
    }
}

#[cfg(all(test, feature = "rust-ui", feature = "rendering"))]
mod ambient_rendering_tests;
