use super::{responsive::ResponsiveLayout, Direction};
use super::{EventKind, Handlers};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_DOCUMENT_BYTES: usize = 262_144;
/// Per-document limits. Large collections should use virtual lists, which mount
/// only their visible window of rows.
pub(crate) const MAX_NODES: usize = 16384;
pub(crate) const MAX_DEPTH: usize = 48;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Panel,
    Row,
    Column,
    Stack,
    #[serde(rename = "zstack")]
    ZStack,
    Text,
    Button,
    Checkbox,
    Toggle,
    Badge,
    Separator,
    Spacer,
    #[serde(skip)]
    Canvas,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Body,
    Muted,
    Accent,
    Title,
}
/// Placement of a container's content group, not a wrapping-flow layout.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}
impl Flow {
    pub(crate) fn fractions(self) -> [f32; 2] {
        match self {
            Self::TopLeft => [0., 0.],
            Self::Top => [0.5, 0.],
            Self::TopRight => [1., 0.],
            Self::Left => [0., 0.5],
            Self::Center => [0.5, 0.5],
            Self::Right => [1., 0.5],
            Self::BottomLeft => [0., 1.],
            Self::Bottom => [0.5, 1.],
            Self::BottomRight => [1., 1.],
        }
    }
}
/// Corner radius in logical pixels, or a pill/circle based on laid-out dimensions.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(from = "RoundingInput")]
pub enum Rounding {
    Radius(f32),
    Full,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum RoundingInput {
    Radius(f32),
    Preset(FullRounding),
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum FullRounding {
    Full,
}
impl From<RoundingInput> for Rounding {
    fn from(value: RoundingInput) -> Self {
        match value {
            RoundingInput::Radius(v) => Self::Radius(v),
            RoundingInput::Preset(_) => Self::Full,
        }
    }
}
macro_rules! numeric_rounding {
    ($($number:ty),+ $(,)?) => { $(
        impl From<$number> for Rounding {
            fn from(value: $number) -> Self { Self::Radius(value as f32) }
        }
    )+ };
}
numeric_rounding!(f32, f64, i32, i64, isize, u32, u64, usize, i16, u16, i8, u8);
/// Editable visual overrides. Text color and typography inherit; surfaces do not.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct NodeStyle {
    pub color: Option<String>,
    pub background: Option<String>,
    pub border_color: Option<String>,
    pub accent_color: Option<String>,
    pub border_width: Option<f32>,
    #[serde(skip)]
    pub background_opacity: Option<f32>,
    pub radius: Option<Rounding>,
    #[serde(skip)]
    pub corners: Option<[Rounding; 4]>,
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    /// Rust-only: multiplies every font size beneath, including explicit
    /// ones, so one setting can enlarge an interface; schema 1 unchanged.
    #[serde(skip)]
    pub text_scale: Option<f32>,
    pub font_weight: Option<u16>,
    pub font_style: Option<FontSlant>,
    /// Rust-only tracking in em (fraction of the font size); schema 1 unchanged.
    #[serde(skip)]
    pub letter_spacing: Option<f32>,
    /// Rust-only: equal-width digits (OpenType `tnum`) so columns of
    /// figures line up and changing values don't shift; schema 1 unchanged.
    #[serde(skip)]
    pub tabular_figures: Option<bool>,
    #[serde(skip)]
    pub text_align: Option<super::extras::TextAlign>,
    #[serde(skip)]
    pub line_height: Option<f32>,
    #[serde(skip)]
    pub max_lines: Option<u16>,
    #[serde(skip)]
    pub no_wrap: Option<bool>,
    #[serde(skip)]
    pub underline: Option<bool>,
    #[serde(skip)]
    pub strikethrough: Option<bool>,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FontSlant {
    Normal,
    Italic,
}
pub(crate) fn parse_color(value: &str) -> Option<[f32; 4]> {
    let hex = value.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut color = [1.; 4];
    for (index, channel) in color.iter_mut().enumerate().take(hex.len() / 2) {
        *channel = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok()? as f32 / 255.;
    }
    Some(color)
}
/// Opt-in logical neighbors for one roving-focus control. Private and
/// serde-skipped: schema-v1 and public event enums remain unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RovingNavigation {
    pub group: String,
    pub member: String,
    pub left: Option<String>,
    pub right: Option<String>,
    pub parent: Option<String>,
    pub child: Option<String>,
    pub first: Option<String>,
    pub last: Option<String>,
}
#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Node {
    #[serde(rename = "type")]
    pub(crate) kind: Kind,
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) children: Vec<Node>,
    #[serde(default)]
    pub(crate) width: Option<f32>,
    #[serde(default)]
    pub(crate) height: Option<f32>,
    #[serde(default)]
    pub(crate) flex: f32,
    #[serde(default)]
    pub(crate) padding: f32,
    #[serde(default)]
    pub(crate) gap: f32,
    #[serde(default)]
    pub(crate) padding_horizontal: Option<f32>,
    #[serde(default)]
    pub(crate) padding_vertical: Option<f32>,
    #[serde(default)]
    pub(crate) padding_top: Option<f32>,
    #[serde(default)]
    pub(crate) padding_right: Option<f32>,
    #[serde(default)]
    pub(crate) padding_bottom: Option<f32>,
    #[serde(default)]
    pub(crate) padding_left: Option<f32>,
    #[serde(default)]
    pub(crate) gap_horizontal: Option<f32>,
    #[serde(default)]
    pub(crate) gap_vertical: Option<f32>,
    #[serde(default)]
    pub(crate) align: Align,
    #[serde(default)]
    pub(crate) flow: Option<Flow>,
    #[serde(default)]
    pub(crate) direction: Direction,
    #[serde(skip)]
    pub(crate) responsive: ResponsiveLayout,
    #[serde(default)]
    pub(crate) text: Option<String>,
    #[serde(default)]
    pub(crate) bind_text: Option<String>,
    #[serde(default)]
    pub(crate) label: Option<String>,
    #[serde(default = "yes")]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) bind_enabled: Option<String>,
    #[serde(default)]
    pub(crate) on_activate: Option<String>,
    #[serde(default)]
    pub(crate) font_size: Option<f32>,
    #[serde(default)]
    pub(crate) tone: Tone,
    #[serde(default)]
    pub(crate) primary: bool,
    #[serde(default)]
    pub(crate) checked: bool,
    #[serde(default)]
    pub(crate) bind_checked: Option<String>,
    #[serde(default)]
    pub(crate) on_toggle_changed: Option<String>,
    #[serde(default)]
    pub(crate) style: NodeStyle,
    #[serde(skip)]
    pub(crate) effects: super::effects::Effects,
    #[serde(skip)]
    pub(crate) surface: SurfaceContent,
    // Rust composite opt-in only; legacy JSON buttons keep their keyboard contract.
    #[serde(skip)]
    pub(crate) selection_group: bool,
    /// Buttons that open something draw a chevron; `Some(true)` while open.
    #[serde(skip)]
    pub(crate) disclosure: Option<bool>,
    // Rust-only semantics; schema-v1 JSON and legacy Painter stay unchanged.
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) accessible_label: Option<String>,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_role: Option<super::AccessRole>,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_selected: Option<bool>,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_expanded: Option<bool>,
    /// Actions a screen reader offers on this node besides activating it.
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_actions: Vec<super::AccessAction>,
    /// Left out of the accessibility tree with everything inside it.
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_hidden: bool,
    /// Phones: pressing it while typing leaves the keyboard up (a message
    /// box's Send).
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) keeps_keyboard: bool,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_level: Option<usize>,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_position: Option<usize>,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_set_size: Option<usize>,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_parent: Option<String>,
    #[serde(skip)]
    #[cfg(feature = "rust-ui")]
    pub(crate) access_table: Option<super::AccessTableInfo>,
    #[serde(skip)]
    pub(crate) editor: Option<EditorOptions>,
    #[serde(skip)]
    pub(crate) on_text_changed: Option<String>,
    #[serde(skip)]
    pub(crate) on_submit: Option<String>,
    /// Escape while the field has focus.
    #[serde(skip)]
    pub(crate) on_cancel: Option<String>,
    #[serde(skip)]
    pub(crate) on_selection: Option<String>,
    /// Selected read-only text changed (selectable containers).
    #[serde(skip)]
    pub(crate) on_select_text: Option<String>,
    /// Reports the laid-out width when it changes.
    #[serde(skip)]
    pub(crate) on_width: Option<String>,
    /// Reports the laid-out height when it changes.
    #[serde(skip)]
    pub(crate) on_height: Option<String>,
    /// Reports a drag that began on this container: the offset from the press.
    #[serde(skip)]
    pub(crate) on_drag: Option<String>,
    #[serde(skip)]
    pub(crate) on_drag_start: Option<String>,
    /// Where a drag began, inside the container (see `on_drag_from`).
    #[serde(skip)]
    pub(crate) on_drag_from: Option<String>,
    /// The drag that began on this container ended (the button was released).
    #[serde(skip)]
    pub(crate) on_drag_end: Option<String>,
    /// Reports the pointer entering (true) or leaving (false) the bounds.
    #[serde(skip)]
    pub(crate) on_hover: Option<String>,
    /// Reports keyboard focus entering (true) or leaving (false) the subtree.
    #[serde(skip)]
    pub(crate) on_focus_within: Option<String>,
    /// Takes an Escape nothing else used.
    #[serde(skip)]
    pub(crate) on_escape: Option<String>,
    #[serde(skip)]
    pub(crate) on_key: Option<String>,
    #[serde(skip)]
    pub(crate) on_activate_input: Option<String>,
    #[serde(skip)]
    pub(crate) on_input_key: Option<String>,
    /// Takes application keys nothing else used (`on_key_press`).
    #[serde(skip)]
    pub(crate) on_key_press: Option<String>,
    /// A pointer surface's events (`on_pointer`).
    #[serde(skip)]
    pub(crate) on_pointer: Option<String>,
    #[serde(skip)]
    pub(crate) input_focus: bool,
    #[serde(skip)]
    pub(crate) input_focus_epoch: u64,
    #[serde(skip, default = "yes")]
    pub(crate) tab_stop: bool,
    #[serde(skip)]
    pub(crate) roving: Option<RovingNavigation>,
    /// Rust-only paint linkage; no callback, selection or accessibility semantics.
    #[serde(skip)]
    pub(crate) hover_link: Option<String>,
    #[serde(skip)]
    pub(crate) access_multiselectable: bool,
    /// Link semantics, separate from the public AccessRole enum for compatibility.
    #[serde(skip)]
    pub(crate) access_link: Option<String>,
    #[serde(skip)]
    pub(crate) slider: Option<SliderProps>,
    #[serde(skip)]
    pub(crate) overlay: Option<Overlay>,
    #[serde(skip)]
    pub(crate) on_context: Option<String>,
    /// Drop zones: receives files dragged in from the system.
    #[serde(skip)]
    pub(crate) on_files_dropped: Option<String>,
    #[serde(skip)]
    pub(crate) virtual_list: Option<VirtualListProps>,
    #[serde(skip)]
    pub(crate) split: Option<SplitProps>,
    #[serde(skip)]
    pub(crate) split_handle: Option<String>,
    #[serde(skip)]
    pub(crate) progress: Option<ProgressProps>,
    /// Rust-only Tailwind-style extensions; schema 1 is unchanged.
    #[serde(skip)]
    pub(crate) ext: super::extras::NodeExtras,
}
impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = if self.editor.as_ref().is_some_and(|options| options.password) {
            self.text.as_ref().map(|_| "<redacted>")
        } else {
            self.text.as_deref()
        };
        f.debug_struct("Node")
            .field("kind", &self.kind)
            .field("id", &self.id)
            .field("children", &self.children)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("flex", &self.flex)
            .field("padding", &self.padding)
            .field("gap", &self.gap)
            .field("align", &self.align)
            .field("flow", &self.flow)
            .field("direction", &self.direction)
            .field("text", &text)
            .field("label", &self.label)
            .field("enabled", &self.enabled)
            .field("on_activate", &self.on_activate)
            .field("on_toggle_changed", &self.on_toggle_changed)
            .field("style", &self.style)
            .field("effects", &self.effects)
            .field("surface", &self.surface)
            .field("editor", &self.editor)
            .field("slider", &self.slider)
            .field("overlay", &self.overlay)
            .finish_non_exhaustive()
    }
}
/// Rust-only editable role; schema-v1 remains unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
pub(crate) struct EditorOptions {
    pub multiline: bool,
    pub read_only: bool,
    pub password: bool,
    pub placeholder: String,
    pub soft_wrap: bool,
    /// Multiline only: Enter submits and Shift+Enter inserts a newline.
    pub enter_submits: bool,
    /// Extra logical inset (leading, trailing) for icons inside the field.
    pub inset: [f32; 2],
    /// Take keyboard focus when the field first appears.
    pub autofocus: bool,
    /// Multiline only: Tab indents instead of moving focus.
    pub tab_indents: bool,
    /// Phones: no Done button above the keyboard. Dragging the page's
    /// content puts the keyboard away instead.
    pub hide_done: bool,
    /// A search field: a host may draw its own (iOS's search field).
    pub search: bool,
    /// What's typed, so a phone shows the right keyboard and suggestions.
    pub kind: InputKind,
    /// Keys the application handles instead of the editor.
    #[cfg(feature = "rust-ui")]
    pub keys: Vec<super::runtime::editing::EditKey>,
    /// Select `start..end` (caret at `end`) when the request number changes.
    pub select: Option<(usize, usize, u32)>,
    /// Scroll so the line holding this byte is at the top, when the request
    /// number changes.
    pub scroll_to: Option<(usize, u32)>,
    /// Text colours by byte range, e.g. syntax highlighting.
    pub highlights: Option<std::sync::Arc<EditorHighlights>>,
}
/// What a field holds: a phone picks its keyboard, autofill and
/// capitalisation from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputKind {
    /// Words and sentences.
    #[default]
    Text,
    /// A name: each word capitalised, names suggested.
    Name,
    Email,
    Url,
    /// Digits only.
    Number,
    /// Numbers with a decimal point.
    Decimal,
    Phone,
    /// A new or saved password: the password manager offers one.
    Password,
    /// A code sent by text message: offered above the keyboard.
    OneTimeCode,
    /// An API key or other secret that isn't a password: no suggestions.
    Secret,
}
impl InputKind {
    /// The name hosts read.
    pub fn as_str(self) -> &'static str {
        match self {
            InputKind::Text => "text",
            InputKind::Name => "name",
            InputKind::Email => "email",
            InputKind::Url => "url",
            InputKind::Number => "number",
            InputKind::Decimal => "decimal",
            InputKind::Phone => "phone",
            InputKind::Password => "password",
            InputKind::OneTimeCode => "one_time_code",
            InputKind::Secret => "secret",
        }
    }
}
/// Coloured byte ranges for an editor: sorted, non-overlapping ranges that
/// each name a colour in `palette` (theme tokens or hex).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorHighlights {
    pub palette: Vec<String>,
    pub ranges: Vec<(usize, usize, u8)>,
}
/// Text a multiline editor may hold: whole documents, not just fields.
pub(crate) const MAX_EDITOR_TEXT: usize = 4 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SliderProps {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub on_change: Option<String>,
    /// Range sliders: the lower thumb (`value` is the upper one).
    pub lower: Option<f32>,
    pub on_lower_change: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
pub(crate) enum OverlayKind {
    Modal,
    Popup,
    Tooltip,
}
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
pub(crate) struct Overlay {
    pub kind: OverlayKind,
    pub dismiss_action: Option<String>,
    pub backdrop_dismiss: bool,
    pub escape_dismiss: bool,
    pub anchor: Option<String>,
    pub position: Option<[f32; 2]>,
    /// The anchor stays in the input scope (combobox fields keep typing).
    pub keep_anchor: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VirtualListProps {
    pub count: usize,
    pub start: usize,
    pub end: usize,
    pub row_height: f32,
    pub overscan: usize,
    pub on_window_change: Option<String>,
    /// Variable-height rows: an estimated logical height per row (one per
    /// row). Mounted rows are measured; estimates stand in for the rest.
    pub estimates: Option<std::sync::Arc<[f32]>>,
    /// Bumped by the app when row contents change; resets measurements.
    pub generation: u64,
    /// Scroll so row `.0` is at the top whenever `.1` changes.
    pub scroll_to_index: Option<(usize, u32)>,
    /// Minimal reveal rather than top alignment (opt-in).
    pub reveal_index: bool,
}
/// Most rows a variable-height list mounts at once.
pub(crate) const MAX_LAZY_WINDOW: usize = 256;
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
pub(crate) struct SplitProps {
    pub axis: Direction,
    pub ratio: f32,
    pub min_first: f32,
    pub min_second: f32,
    pub handle_size: f32,
    pub on_change: Option<String>,
    /// Pixel mode: the first pane's logical size and its maximum. The
    /// pane keeps this size when the window resizes; callbacks report it.
    pub pixels: Option<[f32; 2]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
pub(crate) enum ProgressKind {
    Bar,
    Spinner,
}
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
pub(crate) struct ProgressProps {
    pub value: Option<f32>,
    pub kind: ProgressKind,
    pub period_ms: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SurfaceContent {
    pub image: Option<crate::graphics::BackgroundImage>,
    pub canvas: crate::graphics::Canvas,
    /// Optional frames played over `canvas` (which holds the final frame).
    pub frames: Option<crate::graphics::CanvasFrames>,
    /// Drawn afresh each frame at paint time, over `canvas`.
    pub live: Option<crate::graphics::CanvasLive>,
    pub clip: Option<crate::graphics::Clip>,
    pub scroll: Option<Scroll>,
    pub scrollbars: Scrollbars,
    /// Vertical scroll views that follow their end while the reader is there.
    pub anchor_end: bool,
    /// Platform content a host places over this element (see `embed`).
    pub embed: Option<super::embed::Embed>,
}
/// Indicator policy only; Hidden retains wheel/trackpad scrolling and clipping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scrollbars {
    #[default]
    Auto,
    Hidden,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroll {
    Vertical,
    Horizontal,
    Both,
    Auto,
}
impl Scroll {
    /// Whether it scrolls horizontally and vertically, as `[x, y]`.
    pub fn axes(self) -> [bool; 2] {
        match self {
            Self::Vertical => [false, true],
            Self::Horizontal => [true, false],
            Self::Both | Self::Auto => [true, true],
        }
    }
}
fn yes() -> bool {
    true
}
impl Node {
    #[cfg(feature = "rust-ui")]
    pub(crate) fn new(kind: Kind) -> Self {
        Self {
            kind,
            id: String::new(),
            children: vec![],
            width: None,
            height: None,
            flex: 0.,
            padding: 0.,
            gap: 0.,
            padding_horizontal: None,
            padding_vertical: None,
            padding_top: None,
            padding_right: None,
            padding_bottom: None,
            padding_left: None,
            gap_horizontal: None,
            gap_vertical: None,
            align: Align::Start,
            flow: None,
            direction: Direction::Vertical,
            responsive: ResponsiveLayout::default(),
            text: None,
            bind_text: None,
            label: None,
            enabled: true,
            bind_enabled: None,
            on_activate: None,
            font_size: None,
            tone: Tone::Body,
            primary: false,
            checked: false,
            bind_checked: None,
            on_toggle_changed: None,
            style: NodeStyle::default(),
            effects: super::effects::Effects::default(),
            surface: SurfaceContent::default(),
            selection_group: false,
            disclosure: None,
            #[cfg(feature = "rust-ui")]
            accessible_label: None,
            #[cfg(feature = "rust-ui")]
            access_role: None,
            #[cfg(feature = "rust-ui")]
            access_selected: None,
            #[cfg(feature = "rust-ui")]
            access_expanded: None,
            #[cfg(feature = "rust-ui")]
            access_actions: Vec::new(),
            #[cfg(feature = "rust-ui")]
            access_hidden: false,
            #[cfg(feature = "rust-ui")]
            keeps_keyboard: false,
            #[cfg(feature = "rust-ui")]
            access_level: None,
            #[cfg(feature = "rust-ui")]
            access_position: None,
            #[cfg(feature = "rust-ui")]
            access_set_size: None,
            #[cfg(feature = "rust-ui")]
            access_parent: None,
            #[cfg(feature = "rust-ui")]
            access_table: None,
            editor: None,
            on_text_changed: None,
            on_submit: None,
            on_cancel: None,
            on_selection: None,
            on_select_text: None,
            on_width: None,
            on_height: None,
            on_drag: None,
            on_drag_start: None,
            on_drag_from: None,
            on_drag_end: None,
            on_hover: None,
            on_focus_within: None,
            on_escape: None,
            on_key: None,
            on_activate_input: None,
            on_input_key: None,
            on_key_press: None,
            on_pointer: None,
            input_focus: false,
            input_focus_epoch: 0,
            tab_stop: true,
            roving: None,
            hover_link: None,
            access_multiselectable: false,
            access_link: None,
            slider: None,
            overlay: None,
            on_context: None,
            on_files_dropped: None,
            virtual_list: None,
            split: None,
            split_handle: None,
            progress: None,
            ext: super::extras::NodeExtras::default(),
        }
    }
    /// Logical insets in top/right/bottom/left order. JSON precedence is explicit
    /// edge > axis > all; Rust modifiers clear any older affected overrides.
    pub(crate) fn padding_sides(&self) -> [f32; 4] {
        let horizontal = self.padding_horizontal.unwrap_or(self.padding);
        let vertical = self.padding_vertical.unwrap_or(self.padding);
        [
            self.padding_top.unwrap_or(vertical),
            self.padding_right.unwrap_or(horizontal),
            self.padding_bottom.unwrap_or(vertical),
            self.padding_left.unwrap_or(horizontal),
        ]
    }
    pub(crate) fn main_gap(&self, axis: usize) -> f32 {
        if axis == 0 {
            self.gap_horizontal.unwrap_or(self.gap)
        } else {
            self.gap_vertical.unwrap_or(self.gap)
        }
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn children(&self) -> &[Node] {
        &self.children
    }
}
#[derive(Clone, Debug)]
pub struct Document {
    root: Node,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDocument {
    schema_version: u32,
    root: Node,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentError(pub String);
impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for DocumentError {}
fn error(path: &str, reason: &str) -> DocumentError {
    DocumentError(format!("{path}: {reason}"))
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Bool(bool),
}
/// Named, application-owned values. Documents never evaluate expressions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bindings(BTreeMap<String, Value>);
impl Bindings {
    pub fn set_text(&mut self, name: impl Into<String>, text: impl Into<String>) {
        self.0.insert(name.into(), Value::Text(text.into()));
    }
    pub fn set_bool(&mut self, name: impl Into<String>, value: bool) {
        self.0.insert(name.into(), Value::Bool(value));
    }
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }
}
impl Document {
    pub fn root(&self) -> &Node {
        &self.root
    }
    /// Layout reuse temporarily detaches child lists to compare nodes
    /// shallowly; every list is restored before returning.
    pub(crate) fn root_mut_for_reuse(&mut self) -> &mut Node {
        &mut self.root
    }
    /// Runtime-owned edits (e.g. a divider drag) between recompositions.
    #[cfg_attr(not(feature = "rust-ui"), allow(dead_code))]
    pub(crate) fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        fn find<'a>(node: &'a mut Node, id: &str) -> Option<&'a mut Node> {
            if node.id == id {
                return Some(node);
            }
            node.children.iter_mut().find_map(|child| find(child, id))
        }
        find(&mut self.root, id)
    }
    pub fn parse(source: &str) -> Result<Self, DocumentError> {
        if source.len() > MAX_DOCUMENT_BYTES {
            return Err(error("document", "exceeds 256 KiB limit"));
        }
        let raw: serde_json::Value =
            serde_json::from_str(source).map_err(|e| error("document", &e.to_string()))?;
        check_raw(&raw["root"], "root", 0, &mut 0)?;
        let mut doc: RawDocument =
            serde_json::from_value(raw.clone()).map_err(|e| error("document", &e.to_string()))?;
        if doc.schema_version != 1 {
            return Err(error("schema_version", "only version 1 is supported"));
        }
        // This new component is flexible by default in both frontends. Preserve
        // explicit zero (fixed spacers) and every existing component's defaults.
        fn spacer_defaults(node: &mut Node, raw: &serde_json::Value) {
            if node.kind == Kind::Spacer && raw.get("flex").is_none() {
                node.flex = 1.;
            }
            if let Some(children) = raw.get("children").and_then(|v| v.as_array()) {
                for (child, source) in node.children.iter_mut().zip(children) {
                    spacer_defaults(child, source);
                }
            }
        }
        spacer_defaults(&mut doc.root, &raw["root"]);
        let mut ids = BTreeSet::new();
        let mut count = 0;
        check_node(
            &doc.root,
            "root",
            0,
            &mut count,
            &mut ids,
            &mut BTreeSet::new(),
        )?;
        Ok(Self { root: doc.root })
    }
    /// Constructs the same validated tree as JSON, without serializing Rust UI.
    #[cfg(feature = "rust-ui")]
    pub(crate) fn from_node(root: Node) -> Result<Self, DocumentError> {
        let mut ids = BTreeSet::new();
        check_node(&root, "root", 0, &mut 0, &mut ids, &mut BTreeSet::new())?;
        fn references(
            node: &Node,
            ids: &BTreeSet<String>,
            root: &Node,
        ) -> Result<(), DocumentError> {
            fn contains(node: &Node, id: &str) -> bool {
                node.id == id || node.children.iter().any(|child| contains(child, id))
            }
            fn find<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
                if node.id == id {
                    Some(node)
                } else {
                    node.children.iter().find_map(|child| find(child, id))
                }
            }
            if let Some(anchor) = node.overlay.as_ref().and_then(|o| o.anchor.as_ref()) {
                if !ids.contains(anchor) || contains(node, anchor) {
                    return Err(error(
                        &node.id,
                        "overlay anchor must exist outside its own subtree",
                    ));
                }
            }
            if let Some(parent) = &node.split_handle {
                if !find(root, parent).is_some_and(|p| {
                    p.split.is_some() && p.children.get(1).is_some_and(|child| child.id == node.id)
                }) {
                    return Err(error(
                        &node.id,
                        "split handle must reference its owning pane",
                    ));
                }
            }
            for child in &node.children {
                references(child, ids, root)?;
            }
            Ok(())
        }
        references(&root, &ids, &root)?;
        Ok(Self { root })
    }
    /// Called before installation and after host binding updates.
    pub fn validate_bindings(&self, values: &Bindings) -> Result<(), DocumentError> {
        fn visit(n: &Node, v: &Bindings) -> Result<(), DocumentError> {
            for (binding, text) in [
                (&n.bind_text, true),
                (&n.bind_enabled, false),
                (&n.bind_checked, false),
            ] {
                if let Some(name) = binding {
                    let valid = match (v.get(name), text) {
                        (Some(Value::Text(value)), true) => value.len() <= 8192,
                        (Some(Value::Bool(_)), false) => true,
                        _ => false,
                    };
                    if !valid {
                        return Err(error(
                            &n.id,
                            &format!("missing, incorrectly typed or oversized binding `{name}`"),
                        ));
                    }
                }
            }
            for child in &n.children {
                visit(child, v)?;
            }
            Ok(())
        }
        visit(&self.root, values)
    }
    pub fn validate_connections<C>(
        &self,
        handlers: &Handlers<'_, C>,
        values: &Bindings,
    ) -> Result<(), DocumentError> {
        fn visit<C>(
            n: &Node,
            handlers: &Handlers<'_, C>,
            values: &Bindings,
        ) -> Result<(), DocumentError> {
            for (name, kind) in [
                (&n.on_activate, EventKind::Activate),
                (&n.on_toggle_changed, EventKind::ToggleChanged),
                (&n.on_text_changed, EventKind::TextChanged),
                (&n.on_submit, EventKind::Activate),
                (&n.on_cancel, EventKind::Activate),
                (&n.on_selection, EventKind::SelectionChanged),
                (&n.on_select_text, EventKind::TextChanged),
                (&n.on_width, EventKind::ValueChanged),
                (&n.on_height, EventKind::ValueChanged),
                (&n.on_drag, EventKind::ContextRequested),
                (&n.on_drag_start, EventKind::Activate),
                (&n.on_drag_from, EventKind::ContextRequested),
                (&n.on_drag_end, EventKind::Activate),
                (&n.on_hover, EventKind::ToggleChanged),
                (&n.on_focus_within, EventKind::ToggleChanged),
                (&n.on_escape, EventKind::Activate),
                (&n.on_key, EventKind::Key),
                (&n.on_context, EventKind::ContextRequested),
                (&n.on_files_dropped, EventKind::FilesDropped),
                (&n.ext.on_refresh, EventKind::Activate),
                (&n.ext.on_end_away, EventKind::ToggleChanged),
            ] {
                if let Some(name) = name {
                    handlers
                        .validate(name, kind)
                        .map_err(|e| error(&n.id, &e.to_string()))?;
                }
            }
            #[cfg(feature = "rust-ui")]
            for (name, key) in [(&n.on_activate_input, false), (&n.on_input_key, true)] {
                if let Some(name) = name {
                    handlers
                        .validate_input(name, key)
                        .map_err(|e| error(&n.id, &e.to_string()))?;
                }
            }
            #[cfg(feature = "rust-ui")]
            if let Some(name) = &n.on_key_press {
                handlers
                    .validate_key_press(name)
                    .map_err(|e| error(&n.id, &e.to_string()))?;
            }
            #[cfg(feature = "rust-ui")]
            if let Some(name) = &n.on_pointer {
                handlers
                    .validate_pointer(name)
                    .map_err(|e| error(&n.id, &e.to_string()))?;
            }
            if let Some(slider) = &n.slider {
                for name in [&slider.on_change, &slider.on_lower_change]
                    .into_iter()
                    .flatten()
                {
                    handlers
                        .validate(name, EventKind::ValueChanged)
                        .map_err(|e| error(&n.id, &e.to_string()))?;
                }
            }
            if let Some(list) = &n.virtual_list {
                if let Some(name) = &list.on_window_change {
                    handlers
                        .validate(name, EventKind::WindowChanged)
                        .map_err(|e| error(&n.id, &e.to_string()))?;
                }
            }
            if let Some(split) = &n.split {
                if let Some(name) = &split.on_change {
                    handlers
                        .validate(name, EventKind::ValueChanged)
                        .map_err(|e| error(&n.id, &e.to_string()))?;
                }
            }
            if let Some(overlay) = &n.overlay {
                if let Some(name) = &overlay.dismiss_action {
                    handlers
                        .validate(name, EventKind::Activate)
                        .map_err(|e| error(&n.id, &e.to_string()))?;
                }
            }
            for (binding, text) in [
                (&n.bind_text, true),
                (&n.bind_enabled, false),
                (&n.bind_checked, false),
            ] {
                if let Some(name) = binding {
                    let valid = matches!(
                        (values.get(name), text),
                        (Some(Value::Text(_)), true) | (Some(Value::Bool(_)), false)
                    );
                    if !valid {
                        return Err(error(
                            &n.id,
                            &format!("missing or incorrectly typed binding `{name}`"),
                        ));
                    }
                }
            }
            for child in &n.children {
                visit(child, handlers, values)?;
            }
            Ok(())
        }
        self.validate_bindings(values)?;
        visit(&self.root, handlers, values)
    }
}
fn check_raw(
    raw: &serde_json::Value,
    path: &str,
    depth: usize,
    count: &mut usize,
) -> Result<(), DocumentError> {
    *count += 1;
    if depth > MAX_DEPTH || *count > MAX_NODES {
        return Err(error(path, "node count or depth limit exceeded"));
    }
    let obj = raw
        .as_object()
        .ok_or_else(|| error(path, "expected node object"))?;
    let kind = obj
        .get("type")
        .and_then(|v| v.as_str())
        .ok_or_else(|| error(path, "type must be a string"))?;
    if !matches!(
        kind,
        "panel"
            | "row"
            | "column"
            | "stack"
            | "zstack"
            | "text"
            | "button"
            | "checkbox"
            | "toggle"
            | "badge"
            | "separator"
            | "spacer"
    ) {
        return Err(error(path, &format!("unknown component `{kind}`")));
    }
    for (key, value) in obj {
        let common = matches!(
            key.as_str(),
            "type" | "id" | "width" | "height" | "flex" | "style"
        );
        let allowed = common
            || match kind {
                "panel" | "row" | "column" | "stack" | "zstack" => {
                    matches!(
                        key.as_str(),
                        "children"
                            | "padding"
                            | "gap"
                            | "align"
                            | "flow"
                            | "padding_horizontal"
                            | "padding_vertical"
                            | "padding_top"
                            | "padding_right"
                            | "padding_bottom"
                            | "padding_left"
                            | "gap_horizontal"
                            | "gap_vertical"
                    ) || (kind == "stack" && key == "direction")
                }
                "text" | "badge" => {
                    matches!(key.as_str(), "text" | "bind_text" | "font_size" | "tone")
                }
                "button" => matches!(
                    key.as_str(),
                    "label" | "enabled" | "bind_enabled" | "on_activate" | "primary"
                ),
                "checkbox" | "toggle" => matches!(
                    key.as_str(),
                    "label"
                        | "enabled"
                        | "bind_enabled"
                        | "checked"
                        | "bind_checked"
                        | "on_toggle_changed"
                ),
                _ => false,
            };
        if !allowed {
            return Err(error(&format!("{path}.{key}"), "unsupported property"));
        }
        let valid = match key.as_str() {
            "width" | "height" | "flex" | "padding" | "gap" | "font_size"
            | "padding_horizontal" | "padding_vertical" | "padding_top" | "padding_right"
            | "padding_bottom" | "padding_left" | "gap_horizontal" | "gap_vertical" => {
                value.is_number()
            }
            "enabled" | "primary" | "checked" => value.is_boolean(),
            "children" => value.is_array(),
            "style" => value.is_object(),
            _ => value.is_string(),
        };
        if !valid {
            return Err(error(&format!("{path}.{key}"), "incorrect property type"));
        }
    }
    if matches!(kind, "checkbox" | "toggle")
        && obj.contains_key("checked")
        && obj.contains_key("bind_checked")
    {
        return Err(error(
            path,
            "checked and bind_checked are mutually exclusive",
        ));
    }
    if let Some(style) = obj.get("style") {
        check_style_raw(style, &format!("{path}.style"))?;
    }
    if let Some(children) = obj.get("children").and_then(|v| v.as_array()) {
        for (i, child) in children.iter().enumerate() {
            check_raw(child, &format!("{path}.children[{i}]"), depth + 1, count)?;
        }
    }
    Ok(())
}
fn check_style_raw(raw: &serde_json::Value, path: &str) -> Result<(), DocumentError> {
    let obj = raw
        .as_object()
        .ok_or_else(|| error(path, "expected style object"))?;
    for (key, value) in obj {
        let field = format!("{path}.{key}");
        let valid = match key.as_str() {
            "color" | "background" | "border_color" | "accent_color" => {
                value.as_str().and_then(parse_color).is_some()
            }
            "font_family" => value.as_str().is_some_and(|v| {
                !v.trim().is_empty() && v.len() <= 128 && !v.chars().any(char::is_control)
            }),
            "font_size" => value.as_f64().is_some_and(|v| (8. ..=96.).contains(&v)),
            "border_width" => value.as_f64().is_some_and(|v| (0. ..=16.).contains(&v)),
            "radius" => {
                value.as_str() == Some("full")
                    || value.as_f64().is_some_and(|v| (0. ..=256.).contains(&v))
            }
            "font_weight" => value
                .as_u64()
                .is_some_and(|v| (100..=900).contains(&v) && v % 100 == 0),
            "font_style" => value
                .as_str()
                .is_some_and(|v| matches!(v, "normal" | "italic")),
            _ => return Err(error(&field, "unsupported style property")),
        };
        if !valid {
            return Err(error(&field, "invalid style value"));
        }
    }
    Ok(())
}
fn check_style(style: &NodeStyle, path: &str) -> Result<(), DocumentError> {
    for (name, value) in [
        ("color", &style.color),
        ("background", &style.background),
        ("border_color", &style.border_color),
        ("accent_color", &style.accent_color),
    ] {
        if value
            .as_ref()
            .is_some_and(|v| !crate::theme::is_color_value(v))
        {
            return Err(error(&format!("{path}.{name}"), "invalid style value"));
        }
    }
    if style
        .font_family
        .as_ref()
        .is_some_and(|v| v.trim().is_empty() || v.len() > 128 || v.chars().any(char::is_control))
    {
        return Err(error(&format!("{path}.font_family"), "invalid style value"));
    }
    for (name, value, min, max) in [
        ("font_size", style.font_size, 8., 96.),
        ("border_width", style.border_width, 0., 16.),
        ("letter_spacing", style.letter_spacing, -0.2, 1.),
        ("line_height", style.line_height, 0.5, 4.),
    ] {
        if value.is_some_and(|v| !v.is_finite() || !(min..=max).contains(&v)) {
            return Err(error(&format!("{path}.{name}"), "invalid style value"));
        }
    }
    for radius in style.radius.iter().chain(style.corners.iter().flatten()) {
        if let Rounding::Radius(value) = *radius {
            if !value.is_finite() || !(0. ..=256.).contains(&value) {
                return Err(error(&format!("{path}.radius"), "invalid style value"));
            }
        }
    }
    if style
        .font_weight
        .is_some_and(|v| !(100..=900).contains(&v) || v % 100 != 0)
    {
        return Err(error(&format!("{path}.font_weight"), "invalid style value"));
    }
    Ok(())
}
fn check_node(
    n: &Node,
    path: &str,
    depth: usize,
    count: &mut usize,
    ids: &mut BTreeSet<String>,
    shared: &mut BTreeSet<String>,
) -> Result<(), DocumentError> {
    n.effects.validate(path)?;
    if n.effects
        .shared
        .as_ref()
        .is_some_and(|key| !shared.insert(key.clone()))
    {
        return Err(error(path, "duplicate shared element identity"));
    }
    if n.effects.text_effect.is_some()
        && (n.kind != Kind::Text
            || !n.ext.spans.is_empty()
            || n.text.as_ref().is_some_and(|t| t.len() > 8192))
    {
        return Err(error(path, "text effects require plain text up to 8 KiB"));
    }

    if n.hover_link
        .as_ref()
        .is_some_and(|key| key.is_empty() || key.len() > 128)
    {
        return Err(error(path, "hover link requires 1..128 bytes"));
    }
    if !n.ext.valid() {
        return Err(error(path, "invalid layout or style extension value"));
    }
    // A mask is painted into its parent's mask layer after everything
    // else, so it must be the parent's last child, and only one.
    if let Some(i) = n.children.iter().position(|c| c.ext.mask.is_some()) {
        if i + 1 != n.children.len() {
            return Err(error(path, "a mask must be its container's last child"));
        }
    }
    *count += 1;
    if *count > MAX_NODES || depth > MAX_DEPTH {
        return Err(error(path, "node count or depth limit exceeded"));
    }
    if !valid_name(&n.id) || !ids.insert(n.id.clone()) {
        // Name the id: a path alone is hard to map back to the view code.
        let id: String = n.id.chars().take(64).collect();
        return Err(error(path, &format!("invalid or duplicate id {id:?}")));
    }
    for (name, value, positive) in [
        ("width", n.width, false),
        ("height", n.height, false),
        ("flex", Some(n.flex), false),
        ("padding", Some(n.padding), false),
        ("gap", Some(n.gap), false),
        ("padding_horizontal", n.padding_horizontal, false),
        ("padding_vertical", n.padding_vertical, false),
        ("padding_top", n.padding_top, false),
        ("padding_right", n.padding_right, false),
        ("padding_bottom", n.padding_bottom, false),
        ("padding_left", n.padding_left, false),
        ("gap_horizontal", n.gap_horizontal, false),
        ("gap_vertical", n.gap_vertical, false),
        ("font_size", n.font_size, true),
    ] {
        if let Some(v) = value {
            if !v.is_finite()
                || !(0. ..=16_384.).contains(&v)
                || (positive && !(8. ..=96.).contains(&v))
            {
                return Err(error(path, &format!("invalid {name}")));
            }
        }
    }
    if n.style
        .background_opacity
        .is_some_and(|a| !a.is_finite() || !(0. ..=1.).contains(&a))
    {
        return Err(error(path, "invalid background opacity"));
    }
    if n.surface
        .image
        .as_ref()
        .is_some_and(|i| !i.opacity.is_finite() || !(0. ..=1.).contains(&i.opacity))
    {
        return Err(error(path, "invalid image opacity"));
    }
    if n.surface.canvas.paths.len() > crate::graphics::MAX_CANVAS_PATHS
        || n.surface.canvas.paths.iter().any(|p| {
            !p.path.is_valid()
                || !crate::theme::is_color_value(&p.color)
                || p.stroke
                    .is_some_and(|w| !w.is_finite() || !(0. ..=256.).contains(&w))
        })
    {
        return Err(error(
            path,
            "invalid canvas path/color/stroke or exceeds 256 paths",
        ));
    }
    if matches!(&n.surface.clip,Some(crate::graphics::Clip::Path(p)) if !p.is_valid()) {
        return Err(error(path, "invalid clip path"));
    }
    check_style(&n.style, &format!("{path}.style"))?;
    n.responsive.validate(path)?;
    #[cfg(feature = "rust-ui")]
    if n.accessible_label.as_ref().is_some_and(|label| {
        label.trim().is_empty() || label.len() > 8192 || label.chars().any(char::is_control)
    }) {
        return Err(error(
            path,
            "accessible label must be nonempty, control-free and at most 8 KiB",
        ));
    }
    let text_limit = if n.editor.as_ref().is_some_and(|e| e.multiline) {
        MAX_EDITOR_TEXT
    } else {
        8192
    };
    if n.text.as_ref().is_some_and(|v| v.len() > text_limit)
        || n.label.as_ref().is_some_and(|v| v.len() > 8192)
    {
        return Err(error(path, "text exceeds 8 KiB limit"));
    }
    if !n.ext.spans.is_empty()
        && (n.kind != Kind::Text
            || !super::extras::TextSpan::validate_all(
                &n.ext.spans,
                n.text.as_deref().unwrap_or(""),
            ))
    {
        return Err(error(
            path,
            "rich text spans must be sorted, disjoint, on character boundaries of literal text, at most 1024, with valid styles",
        ));
    }
    if matches!(n.kind, Kind::Text | Kind::Badge) && (n.text.is_some() == n.bind_text.is_some()) {
        return Err(error(
            path,
            "Text/Badge requires exactly one of text or bind_text",
        ));
    }
    if n.kind == Kind::Button
        && (n.label.is_none() || (n.on_activate.is_none() && n.on_activate_input.is_none()))
    {
        return Err(error(path, "Button requires label and on_activate"));
    }
    if matches!(n.kind, Kind::Checkbox | Kind::Toggle)
        && (n.label.is_none() || n.on_toggle_changed.is_none())
    {
        return Err(error(
            path,
            "Checkbox/Toggle requires label and on_toggle_changed",
        ));
    }
    if let Some(editor) = &n.editor {
        if n.kind != Kind::Text
            || editor.placeholder.len() > 8192
            || (!editor.read_only && n.on_text_changed.is_none())
            || (!editor.multiline && editor.soft_wrap)
            || (!editor.multiline && n.text.as_ref().is_some_and(|t| t.contains(['\n', '\r'])))
        {
            return Err(error(
                path,
                "invalid editable text role or missing on_change",
            ));
        }
        if let Some(h) = &editor.highlights {
            let len = n.text.as_ref().map_or(0, String::len);
            let mut last = 0;
            let ordered = h.ranges.iter().all(|&(start, end, color)| {
                let ok = start >= last
                    && start < end
                    && end <= len
                    && usize::from(color) < h.palette.len();
                last = end;
                ok
            });
            if h.ranges.len() > 200_000
                || h.palette.len() > 64
                || !ordered
                || h.palette
                    .iter()
                    .any(|c| parse_color(c).is_none() && crate::ColorToken::parse(c).is_none())
            {
                return Err(error(
                    path,
                    "editor highlights must be ordered, disjoint ranges inside the text with palette colours",
                ));
            }
        }
    }
    if let Some(slider) = &n.slider {
        if n.kind != Kind::Panel
            || ![slider.value, slider.min, slider.max, slider.step]
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 1e9)
            || slider.min >= slider.max
            || slider.value < slider.min
            || slider.value > slider.max
            || slider.step <= 0.
            || slider.step > slider.max - slider.min
            || (f64::from(slider.min) + f64::from(slider.step)) as f32 == slider.min
            || (f64::from(slider.max) - f64::from(slider.step)) as f32 == slider.max
            || slider.on_change.is_none()
            || slider
                .lower
                .is_some_and(|l| !l.is_finite() || l < slider.min || l > slider.value)
            || slider.lower.is_some() != slider.on_lower_change.is_some()
        {
            return Err(error(
                path,
                "invalid slider range/value/step or missing on_change",
            ));
        }
        if !slider.on_change.as_deref().is_some_and(valid_name) {
            return Err(error(path, "invalid slider handler name"));
        }
    }
    if let Some(list) = &n.virtual_list {
        let variable = list.estimates.as_ref().is_some_and(|e| {
            e.len() == list.count
                && e.iter()
                    .all(|h| h.is_finite() && (1. ..=100_000.).contains(h))
        });
        if list.estimates.is_some() && !variable {
            return Err(error(
                path,
                "variable list needs one finite estimate (1–100000) per row",
            ));
        }
        let max_window = if variable { MAX_LAZY_WINDOW } else { 96 };
        if n.kind != Kind::Panel
            || list.start > list.end
            || list.end > list.count
            || list.end - list.start > max_window
            || list
                .scroll_to_index
                .is_some_and(|(i, _)| i >= list.count.max(1))
            || list.overscan > 16
            || list.count > 10_000_000
            || !list.row_height.is_finite()
            || list.row_height <= 0.
            || list.row_height > 1e6
            || (list.count as f64 * list.row_height as f64) > 1e9
            || !list.on_window_change.as_deref().is_some_and(valid_name)
        {
            return Err(error(path, "invalid virtual list window or callback"));
        }
    }
    if let Some(split) = &n.split {
        if !matches!(n.kind, Kind::Row | Kind::Column)
            || n.children.len() != 3
            || ![
                split.ratio,
                split.min_first,
                split.min_second,
                split.handle_size,
            ]
            .iter()
            .all(|v| v.is_finite())
            || !(0.0..=1.0).contains(&split.ratio)
            || split.min_first < 0.
            || split.min_second < 0.
            || split.min_first > 1e6
            || split.min_second > 1e6
            || !(1.0..=64.0).contains(&split.handle_size)
            || split.pixels.is_some_and(|[size, max]| {
                !(size.is_finite() && max.is_finite() && size >= 0. && (0. ..=1e6).contains(&max))
            })
            || !split.on_change.as_deref().is_some_and(valid_name)
        {
            return Err(error(path, "invalid split pane geometry or callback"));
        }
    }
    if n.split_handle.as_deref().is_some_and(|id| !valid_name(id)) {
        return Err(error(path, "invalid split handle reference"));
    }
    if let Some(progress) = &n.progress {
        if n.kind != Kind::Panel
            || !(100..=60_000).contains(&progress.period_ms)
            || progress
                .value
                .is_some_and(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
        {
            return Err(error(path, "invalid progress value or period"));
        }
    }
    if let Some(overlay) = &n.overlay {
        if n.kind != Kind::ZStack
            || n.children.len() != 1
            || (overlay.kind != OverlayKind::Tooltip
                && !overlay.dismiss_action.as_deref().is_some_and(valid_name))
            || overlay
                .position
                .is_some_and(|p| !p.iter().all(|v| v.is_finite() && v.abs() <= 1e9))
            || overlay.anchor.as_deref().is_some_and(|a| !valid_name(a))
        {
            return Err(error(
                path,
                "invalid overlay role or missing dismiss callback",
            ));
        }
    }
    for name in [
        &n.bind_text,
        &n.bind_enabled,
        &n.on_activate,
        &n.bind_checked,
        &n.on_toggle_changed,
        &n.on_text_changed,
        &n.on_submit,
        &n.on_cancel,
        &n.on_selection,
        &n.on_select_text,
        &n.on_width,
        &n.on_height,
        &n.on_drag,
        &n.on_drag_start,
        &n.on_drag_from,
        &n.on_drag_end,
        &n.on_hover,
        &n.on_focus_within,
        &n.on_escape,
        &n.on_key,
        &n.on_activate_input,
        &n.on_input_key,
        &n.on_key_press,
        &n.on_pointer,
        &n.on_context,
        &n.on_files_dropped,
    ]
    .into_iter()
    .flatten()
    {
        if !valid_name(name) {
            return Err(error(path, "invalid binding or handler name"));
        }
    }
    for (i, child) in n.children.iter().enumerate() {
        check_node(
            child,
            &format!("{path}.children[{i}]"),
            depth + 1,
            count,
            ids,
            shared,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(n: &str) -> Result<Document, DocumentError> {
        Document::parse(&format!(r#"{{"schema_version":1,"root":{n}}}"#))
    }
    #[test]
    fn strict_properties_and_ids() {
        assert!(parse(r#"{"type":"text","id":"a","text":"ok"}"#).is_ok());
        for n in [
            r#"{"type":"text","id":"a","text":"ok","typo":1}"#,
            r#"{"type":"text","id":"a","text":"ok","children":[]}"#,
            r#"{"type":"column","id":"a","children":[{"type":"column","id":"a"}]}"#,
            r#"{"type":"button","id":"a","label":"Save"}"#,
            r#"{"type":"column","id":"a","padding":-1}"#,
            r#"{"type":"text","id":"a","text":"hi","bind_text":"x"}"#,
        ] {
            assert!(parse(n).is_err(), "{n}");
        }
        assert!(
            Document::parse(r#"{"schema_version":2,"root":{"type":"column","id":"a"}}"#).is_err()
        );
        assert!(Document::parse("{").unwrap_err().0.contains("line"));
    }
    #[test]
    fn bindings_and_signatures_are_validated() {
        let d = parse(r#"{"type":"button","id":"a","label":"Save","on_activate":"save","bind_enabled":"ready"}"#).unwrap();
        let mut h = Handlers::default();
        let mut b = Bindings::default();
        assert!(d.validate_connections(&h, &b).is_err());
        h.on_activate("save", |_: &mut ()| {}).unwrap();
        b.set_text("ready", "wrong");
        assert!(d.validate_connections(&h, &b).is_err());
        b.set_bool("ready", true);
        assert!(d.validate_connections(&h, &b).is_ok());
    }
    #[test]
    fn bounded_depth_and_size() {
        assert!(Document::parse(&" ".repeat(MAX_DOCUMENT_BYTES + 1)).is_err());
        let mut n = serde_json::json!({"type":"column","id":"leaf"});
        for i in 0..MAX_DEPTH + 2 {
            n = serde_json::json!({"type":"column","id":format!("node{i}"),"children":[n]});
        }
        assert!(
            Document::parse(&serde_json::json!({"schema_version":1,"root":n}).to_string()).is_err()
        );
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn font_and_node_budget() {
        for size in [0.0000001, 0., 7., 97., 16384.] {
            let doc = serde_json::json!({"schema_version":1,"root":{"type":"text","id":"t","text":"Budget","font_size":size}});
            assert!(Document::parse(&doc.to_string()).is_err());
        }
        let children: Vec<_> = (0..=MAX_NODES)
            .map(|i| serde_json::json!({"type":"text","id":format!("t{i}"),"text":"x"}))
            .collect();
        assert!(Document::parse(&serde_json::json!({"schema_version":1,"root":{"type":"column","id":"root","children":children}}).to_string()).is_err());
    }
    #[test]
    fn property_errors_have_tree_path() {
        let err=Document::parse(r#"{"schema_version":1,"root":{"type":"column","id":"root","children":[{"type":"text","id":"t","text":"hi","typo":2}]}}"#).unwrap_err();
        assert!(err.0.contains("root.children[0].typo"));
    }
}

#[cfg(test)]
mod style_component_tests {
    use super::*;
    fn parse(node: serde_json::Value) -> Result<Document, DocumentError> {
        Document::parse(&serde_json::json!({"schema_version":1,"root":node}).to_string())
    }
    #[test]
    fn styles_are_strict_and_errors_name_the_field() {
        let valid = serde_json::json!({"type":"text","id":"text","text":"Styled","font_size":24,"style":{"color":"#c0ffee80","background":"#112233","border_color":"#aabbcc","accent_color":"#ff886680","border_width":1.5,"radius":8,"font_family":"Avenir Next","font_size":20,"font_weight":600,"font_style":"italic"}});
        assert!(parse(valid.clone()).is_ok());
        for (name, value) in [
            ("color", serde_json::json!("red")),
            ("color", serde_json::json!("#xyzxyz")),
            ("color", serde_json::json!("#12345")),
            ("color", serde_json::Value::Null),
            ("accent_color", serde_json::json!("amber")),
            ("font_size", serde_json::json!(7.)),
            ("font_size", serde_json::json!(97.)),
            ("font_family", serde_json::json!(" ")),
            ("font_family", serde_json::json!("bad\nfont")),
            ("font_family", serde_json::json!("a".repeat(129))),
            ("font_weight", serde_json::json!(450)),
            ("font_weight", serde_json::json!(1000)),
            ("font_weight", serde_json::json!(400.5)),
            ("font_style", serde_json::json!("oblique")),
            ("border_width", serde_json::json!(-1)),
            ("border_width", serde_json::json!(17)),
            ("radius", serde_json::json!(257)),
            ("unknown", serde_json::json!(true)),
        ] {
            let mut node = valid.clone();
            node["style"][name] = value;
            let err = parse(node).unwrap_err();
            assert!(err.0.contains(&format!("root.style.{name}")), "{err}");
        }
        assert_eq!(
            parse_color("#ff008080"),
            Some([1., 0., 128. / 255., 128. / 255.])
        );
        assert_eq!(
            parse_color("#112233"),
            Some([17. / 255., 34. / 255., 51. / 255., 1.])
        );
    }
    #[test]
    fn checkable_components_validate_typed_bindings_and_handlers() {
        for kind in ["checkbox", "toggle"] {
            let node = serde_json::json!({"type":kind,"id":"check","label":"Checked","bind_checked":"value","on_toggle_changed":"change"});
            let doc = parse(node.clone()).unwrap();
            let mut wrong = Handlers::<()>::default();
            wrong.on_activate("change", |_| {}).unwrap();
            let mut values = Bindings::default();
            values.set_bool("value", false);
            assert!(doc.validate_connections(&wrong, &values).is_err());
            let mut correct = Handlers::<()>::default();
            correct.on_toggle_changed("change", |_, _| {}).unwrap();
            assert!(doc.validate_connections(&correct, &values).is_ok());
            values.set_text("value", "not boolean");
            assert!(doc.validate_connections(&correct, &values).is_err());
            let mut invalid = node.clone();
            invalid["checked"] = serde_json::json!(true);
            assert!(parse(invalid).is_err());
            let mut missing = node;
            missing.as_object_mut().unwrap().remove("on_toggle_changed");
            assert!(parse(missing).is_err());
        }
        assert!(parse(serde_json::json!({"type":"badge","id":"badge","text":"Beta"})).is_ok());
        assert!(parse(serde_json::json!({"type":"separator","id":"separator","style":{"background":"#334455"}})).is_ok());
        assert!(parse(
            serde_json::json!({"type":"badge","id":"badge","on_activate":"x","text":"Beta"})
        )
        .is_err());
        assert!(
            parse(serde_json::json!({"type":"separator","id":"separator","text":"line"})).is_err()
        );
    }
}
