//! Rust-first UI: ordinary Rust functions, state, conditionals and typed closures.
//!
//! The native host calls `view(&state)` initially and after dispatched actions.
//! This is whole-tree composition, not dependency-tracked signals. Do not perform
//! I/O or mutate state in view bodies. Callback captures must be owned (`'static`).
//!
//! ```
//! use volt_ui_kit::ui::{column, prelude::*};
//! #[derive(Default)]
//! struct App { count: usize }
//! fn view(app: &App) -> Element<App> {
//!     column![
//!         text(format!("Count: {}", app.count)).font_size(24.),
//!         button("Add").key("add").on_click(|app: &mut App| app.count += 1),
//!     ].padding(24., Edge::All).gap(12., Axis::Both).into()
//! }
//! let (document, handlers) = view(&App::default()).build()?.into_parts();
//! # Ok::<(), volt_ui_kit::declarative::DocumentError>(())
//! ```
//! Directional spacing uses logical pixels; these are property setters (last
//! write to an edge/axis wins), not accumulating wrapper layers:
//! ```
//! use volt_ui_kit::ui::{column, prelude::*};
//! let screen: Element<()> = column![
//!     text("Title"),
//!     row![text("Left"), text("Right")].gap(12., Axis::Horizontal),
//! ].padding(24., Edge::Horizontal).padding(16., Edge::Vertical).padding(8., Edge::Top)
//!  .gap(10., Axis::Vertical).into();
//! screen.build()?;
//! # Ok::<(), volt_ui_kit::declarative::DocumentError>(())
//! ```
//! Adaptive direction belongs to `stack!`, not the fixed-direction aliases:
//! ```compile_fail
//! use volt_ui_kit::ui::prelude::*;
//! vstack![text::<()>("Fixed vertical")].direction(Direction::Horizontal);
//! ```
//! Responsive properties resolve during layout without composing new callbacks:
//! ```
//! use volt_ui_kit::ui::prelude::*;
//! let screen: Element<()> = stack![
//!     text("Navigation"),
//!     zstack![text("Back"), badge("Front")].height(80.),
//! ].direction(responsive(Direction::Vertical).at(Breakpoint::Md, Direction::Horizontal))
//!  .padding(responsive(12.).at(Breakpoint::Md, 24.), Edge::Horizontal)
//!  .gap(responsive(8.).at(Breakpoint::Md, 16.), Axis::Both).into();
//! screen.build()?;
//! # Ok::<(), volt_ui_kit::declarative::DocumentError>(())
//! ```
//!
//! Button callbacks cannot accept a boolean change value:
//! ```compile_fail
//! use volt_ui_kit::ui::{column, prelude::*};
//! button("Add").on_click(|_: &mut (), _: bool| {});
//! ```
//! Checkable callbacks require the proposed boolean value:
//! ```compile_fail
//! use volt_ui_kit::ui::{column, prelude::*};
//! toggle("Preview", false).on_change(|_: &mut ()| {});
//! ```
//! Component-only modifiers remain typed:
//! ```compile_fail
//! use volt_ui_kit::ui::{column, prelude::*};
//! text::<()>("Title").on_click(|_: &mut ()| {});
//! ```
//! Gaps select an axis, not an outer edge:
//! ```compile_fail
//! use volt_ui_kit::ui::prelude::*;
//! vstack![text::<()>("Title")].gap(12., Edge::Top);
//! ```
//! Familiar stack aliases and content placement work inside any container:
//! ```
//! use volt_ui_kit::ui::prelude::*;
//! let screen: Element<()> = panel![
//!     vstack![
//!         text("Centered content").font_weight(700),
//!         hstack![text("Left"), spacer(), badge("Right").rounded(Rounding::Full)]
//!             .width(220.).gap(12., Axis::Horizontal),
//!         divider(),
//!     ].gap(12., Axis::Vertical).flow(Flow::Center),
//! ].height(240.).padding(20.5, Edge::Horizontal).flow(Flow::Center).rounded(4).into();
//! screen.build()?;
//! # Ok::<(), volt_ui_kit::declarative::DocumentError>(())
//! ```
//! Select multiple edges/corners and opt into paint-only effects:
//! ```
//! use volt_ui_kit::ui::prelude::*;
//! let ui: Element<usize> = vstack![
//!     button("Save").key("save").rounded_on(12., [Corner::TopLeft, Corner::BottomRight])
//!         .shadow(Shadow::new().blur(8.).offset(0., 2.))
//!         .hover_style(|s| s.glow(Glow::new().color("#60a5fa80")).opacity(0.8))
//!         .animate_on(Interaction::Hover, Animation::ease_out().duration_ms(120))
//!         .on_click(|count: &mut usize| *count += 1),
//!     text("Notice").key("notice").transition(Transition::fade().duration_ms(180)),
//! ].padding(20.5, [Edge::Top, Edge::Left]).gap(12., [Axis::Horizontal, Axis::Vertical]).into();
//! ui.build()?;
//! # Ok::<(), volt_ui_kit::declarative::DocumentError>(())
//! ```
//!
//! The guides in `docs/` (also the `guide` module with the `native` feature)
//! cover every component, styling and application services in depth.
use crate::declarative::{
    document::{FontSlant, MAX_DEPTH, MAX_NODES},
    AccessRole, Bindings, Document, DocumentError, Handlers, Kind, Node,
};

// Generated composite names must not reject otherwise-valid Unicode cell text.
fn bounded_semantic_name(text: &str, fallback: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        let ch = if ch.is_control() { ' ' } else { ch };
        if out.len() + ch.len_utf8() > 8192 {
            break;
        }
        out.push(ch);
    }
    if out.trim().is_empty() {
        fallback.into()
    } else {
        out
    }
}
pub use crate::declarative::{
    responsive, Align, Ambient, Animation, Breakpoint, Direction, Easing, Flow, Glow, Interaction,
    Motion, Responsive, Rounding, Scroll, Scrollbars, Shadow, Spring, Tone, Transition,
    VisualStyle,
};
pub use crate::declarative::{
    BorderStyle, Cursor, Gradient, GridColumns, Justify, Sides, SplitHandle, TextAlign,
};

pub use crate::graphics::{
    BackgroundImage, BlendMode, Canvas, CanvasFrames, Clip, DialStyle, Image, ImageFit,
    ImagePosition, LineCap, LineJoin, MaskMode, PathStyle, StrokeStyle, VectorPath,
};
pub use crate::{ColorToken, Palette, ThemeMode, UiTheme};

/// Inner edges selected by `.padding(value, edge)`; left/right are absolute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    All,
    Horizontal,
    Vertical,
    Top,
    Right,
    Bottom,
    Left,
}
/// Inter-child gap axes; edges are deliberately not accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Both,
    Horizontal,
    Vertical,
}

/// Individual corners, clockwise from top-left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}
/// Convenient corner groups selected by side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corners {
    All,
    Top,
    Right,
    Bottom,
    Left,
}
/// Union of edge selections. Empty arrays are a no-op.
#[derive(Clone, Copy, Debug)]
pub struct Edges(u8);
/// Union of gap axes. Empty arrays are a no-op.
#[derive(Clone, Copy, Debug)]
pub struct Axes(u8);
/// Union of corners. Unselected corners are square on the first rounded_on call.
#[derive(Clone, Copy, Debug)]
pub struct CornerSet(u8);
impl From<Edge> for Edges {
    fn from(v: Edge) -> Self {
        Self(match v {
            Edge::All => 15,
            Edge::Horizontal => 10,
            Edge::Vertical => 5,
            Edge::Top => 1,
            Edge::Right => 2,
            Edge::Bottom => 4,
            Edge::Left => 8,
        })
    }
}
impl From<Axis> for Axes {
    fn from(v: Axis) -> Self {
        Self(match v {
            Axis::Both => 3,
            Axis::Horizontal => 1,
            Axis::Vertical => 2,
        })
    }
}
impl From<Corner> for CornerSet {
    fn from(v: Corner) -> Self {
        Self(1 << v as u8)
    }
}
impl From<Corners> for CornerSet {
    fn from(v: Corners) -> Self {
        Self(match v {
            Corners::All => 15,
            Corners::Top => 3,
            Corners::Right => 6,
            Corners::Bottom => 12,
            Corners::Left => 9,
        })
    }
}
macro_rules! selection_arrays {
    ($selector:ty, $item:ty) => {
        impl<const N: usize> From<[$item; N]> for $selector {
            fn from(v: [$item; N]) -> Self {
                Self(v.into_iter().fold(0, |m, x| m | Self::from(x).0))
            }
        }
        impl From<&[$item]> for $selector {
            fn from(v: &[$item]) -> Self {
                Self(v.iter().fold(0, |m, x| m | Self::from(*x).0))
            }
        }
        impl<const N: usize> From<&[$item; N]> for $selector {
            fn from(v: &[$item; N]) -> Self {
                Self::from(v.as_slice())
            }
        }
        impl From<Vec<$item>> for $selector {
            fn from(v: Vec<$item>) -> Self {
                Self::from(v.as_slice())
            }
        }
    };
}
selection_arrays!(Edges, Edge);
selection_arrays!(Axes, Axis);
selection_arrays!(CornerSet, Corner);
selection_arrays!(CornerSet, Corners);

/// Explicit normal/italic font selection. The host resolves available families.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontStyle {
    Normal,
    Italic,
}

type Click<C> = Box<dyn FnMut(&mut C)>;
type ClickWith<C> = Box<dyn FnMut(&mut C, PointerActivation, u8)>;
type InputKeyCallback<C> = Box<dyn FnMut(&mut C, InputKeyEvent) -> bool>;
type KeyPressCallback<C> = Box<dyn FnMut(&mut C, KeyPress) -> bool>;
type PointerCallback<C> = Box<dyn FnMut(&mut C, Pointer)>;
type Change<C> = Box<dyn FnMut(&mut C, bool)>;
type ChangeText<C> = Box<dyn FnMut(&mut C, String)>;
type ChangeNumber<C> = Box<dyn FnMut(&mut C, f32)>;
type ContextCallback<C> = Box<dyn FnMut(&mut C, [f32; 2])>;
type WindowCallback<C> = Box<dyn FnMut(&mut C, std::ops::Range<usize>)>;
type FilesCallback<C> = Box<dyn FnMut(&mut C, Vec<std::path::PathBuf>)>;
type SelectionCallback<C> = Box<dyn FnMut(&mut C, crate::declarative::TextSelection)>;
type KeyCallback<C> = Box<dyn FnMut(&mut C, crate::declarative::EditKey)>;
type CodeCallback<C> = Box<dyn FnMut(&mut C, crate::declarative::CodeInput) -> Option<String>>;
type CodeFoldCallback<C> = Box<dyn FnMut(&mut C, usize)>;
type CodeCaretCallback<C> = Box<dyn FnMut(&mut C, Option<[f32; 4]>)>;
type DragCallback<C> = Box<dyn FnMut(&mut C, [f32; 2])>;
enum Callback<C> {
    Click(Click<C>),
    Change(Change<C>),
    Text {
        change: Option<ChangeText<C>>,
        submit: Option<Click<C>>,
        cancel: Option<Click<C>>,
        selection: Option<SelectionCallback<C>>,
        key: Option<KeyCallback<C>>,
    },
    Number(ChangeNumber<C>),
    Range {
        lower: ChangeNumber<C>,
        upper: ChangeNumber<C>,
    },
    Dismiss(Click<C>),
    Context(ContextCallback<C>),
    Window(WindowCallback<C>),
    Files(FilesCallback<C>),
    Link(ChangeText<C>),
    Code {
        input: CodeCallback<C>,
        caret: Option<CodeCaretCallback<C>>,
        fold: Option<CodeFoldCallback<C>>,
    },
}
// `Element::map_state` re-targets every callback at a part of a larger state.
type Access<P, C> = std::rc::Rc<dyn Fn(&mut P) -> &mut C>;
type Handler1<S, A, R> = Box<dyn FnMut(&mut S, A) -> R>;
type Handler2<S, A, B> = Box<dyn FnMut(&mut S, A, B)>;
fn lift0<P: 'static, C: 'static>(mut f: Click<C>, access: &Access<P, C>) -> Click<P> {
    let access = access.clone();
    Box::new(move |parent| f(access(parent)))
}
fn lift1<P: 'static, C: 'static, A: 'static, R: 'static>(
    mut f: Handler1<C, A, R>,
    access: &Access<P, C>,
) -> Handler1<P, A, R> {
    let access = access.clone();
    Box::new(move |parent, a| f(access(parent), a))
}
fn lift2<P: 'static, C: 'static, A: 'static, B: 'static>(
    mut f: Handler2<C, A, B>,
    access: &Access<P, C>,
) -> Handler2<P, A, B> {
    let access = access.clone();
    Box::new(move |parent, a, b| f(access(parent), a, b))
}
impl<C: 'static> Callback<C> {
    fn map_state<P: 'static>(self, a: &Access<P, C>) -> Callback<P> {
        match self {
            Callback::Click(f) => Callback::Click(lift0(f, a)),
            Callback::Change(f) => Callback::Change(lift1(f, a)),
            Callback::Text {
                change,
                submit,
                cancel,
                selection,
                key,
            } => Callback::Text {
                change: change.map(|f| lift1(f, a)),
                submit: submit.map(|f| lift0(f, a)),
                cancel: cancel.map(|f| lift0(f, a)),
                selection: selection.map(|f| lift1(f, a)),
                key: key.map(|f| lift1(f, a)),
            },
            Callback::Number(f) => Callback::Number(lift1(f, a)),
            Callback::Range { lower, upper } => Callback::Range {
                lower: lift1(lower, a),
                upper: lift1(upper, a),
            },
            Callback::Dismiss(f) => Callback::Dismiss(lift0(f, a)),
            Callback::Context(f) => Callback::Context(lift1(f, a)),
            Callback::Window(f) => Callback::Window(lift1(f, a)),
            Callback::Files(f) => Callback::Files(lift1(f, a)),
            Callback::Link(f) => Callback::Link(lift1(f, a)),
            Callback::Code { input, caret, fold } => Callback::Code {
                input: lift1(input, a),
                caret: caret.map(|f| lift1(f, a)),
                fold: fold.map(|f| lift1(f, a)),
            },
        }
    }
}
// Opt-in spacing for composites whose public builder is not an Element wrapper.
// Empty overrides leave every constructor default intact.
#[derive(Clone, Default)]
struct RootSpacing {
    padding: [Option<Responsive<f32>>; 4],
    gap: [Option<Responsive<f32>>; 2],
}
impl RootSpacing {
    fn padding(&mut self, value: impl Into<Responsive<f32>>, edges: impl Into<Edges>) {
        let value = value.into();
        let mask = edges.into().0;
        for i in (0..4).filter(|i| mask & (1 << i) != 0) {
            self.padding[i] = Some(value.clone());
        }
    }
    fn gap(&mut self, value: impl Into<Responsive<f32>>, axes: impl Into<Axes>) {
        let value = value.into();
        let mask = axes.into().0;
        for i in (0..2).filter(|i| mask & (1 << i) != 0) {
            self.gap[i] = Some(value.clone());
        }
    }
    fn apply<C>(self, mut element: Element<C>) -> Element<C> {
        for (dst, rule) in element.node.responsive.padding.iter_mut().zip(self.padding) {
            if rule.is_some() {
                *dst = rule;
            }
        }
        for (dst, rule) in element.node.responsive.gap.iter_mut().zip(self.gap) {
            if rule.is_some() {
                *dst = rule;
            }
        }
        element
    }
}
macro_rules! wrapper_spacing_methods {
    ($target:ident $(, [$($generic:ident),*])?) => {
        impl<C $(, $($generic),*)?> $target<C $(, $($generic),*)?> {
            /// Content padding, independent of the overlay backdrop.
            pub fn padding(mut self, value: impl Into<Responsive<f32>>, edges: impl Into<Edges>) -> Self {
                let mut spacing = RootSpacing::default();
                spacing.padding(value, edges);
                self.0 = spacing.apply(self.0); self
            }
            /// Space between immediate content children; does not change label/icon insets.
            pub fn gap(mut self, value: impl Into<Responsive<f32>>, axes: impl Into<Axes>) -> Self {
                let mut spacing = RootSpacing::default();
                spacing.gap(value, axes);
                self.0 = spacing.apply(self.0); self
            }
        }
    };
}
macro_rules! root_spacing_methods {
    () => {
        /// Override the composite's outer content padding; defaults stay intact
        /// until explicitly set. The last setter affecting an edge wins.
        pub fn padding(
            mut self,
            value: impl Into<Responsive<f32>>,
            edges: impl Into<Edges>,
        ) -> Self {
            self.spacing.padding(value, edges);
            self
        }
        /// Override spacing between the composite's immediate content children.
        /// Does not change icon/text insets or logical cell/row geometry.
        pub fn gap(mut self, value: impl Into<Responsive<f32>>, axes: impl Into<Axes>) -> Self {
            self.spacing.gap(value, axes);
            self
        }
    };
}
mod window_chrome;
pub use window_chrome::{
    window_controls, window_controls_with_style, window_header, WindowAction, WindowControlStyle,
    WindowControlsState,
};
mod bars;
mod charts;
mod hierarchy;
mod selection;
mod sunburst;
pub use crate::declarative::{
    InputKey, InputKeyEvent, InputModifiers, InputSource, KeyPress, Pointer, PointerActivation,
    PointerPhase, PressedKey,
};
pub use hierarchy::{
    icicle_chart, icicle_layout, treemap_chart, treemap_layout, HierarchyChart, HierarchyNode,
    HierarchyRect,
};
pub use selection::{
    selectable_list, selectable_row, SelectableList, SelectableRow, SelectionAction,
    SelectionError, SelectionModel, SelectionModifiers, SelectionMove,
};
pub use sunburst::{rainbow, sunburst_chart, sunburst_layout, SunburstArc, SunburstChart};
mod data;
mod dates;
mod dialogs;
mod disclosure;
mod display;
pub use media::{video_player, VideoPlayer};
mod rich_text;
pub use charts::{
    area_chart, candlestick_chart, donut_chart, line_plot, nice_ticks, range_chart, short_number,
    stacked_bar_chart, timeline_chart, AreaChart, Candle, CandlestickChart, DonutChart, LinePlot,
    RangeChart, StackedBarChart, TimelineChart, TimelineSpan, ValueRange,
};
pub use rich_text::{rich_text, span, Span};
mod forms;
pub use disclosure::{
    accordion, collapsible, command, command_palette, drawer, toaster, Accordion, Collapsible,
    Command, CommandPalette, CommandPaletteState, Drawer, DrawerSide, Toast, ToastPosition,
    Toaster,
};
pub use display::{
    alert, avatar, avatar_group, bar_chart, breadcrumb, carousel, empty_state, image_view, kbd,
    line_chart, pagination, skeleton, skeleton_text, sparkline, stat, steps, timeline, Alert,
    Avatar, Breadcrumb, Carousel, Pagination, Presence, Severity, Stat, TimelineItem,
};
mod code_view;
mod icons;
mod inputs;
mod menus;
mod navigation;
mod routing;
pub use routing::{
    link, navigation_link, navigation_stack, ExternalUrl, Link, NavigationError, NavigationHistory,
    NavigationLink, NavigationSnapshot, NavigationStack, UrlError,
};
mod action_dock;
mod composer;
pub use composer::{composer, Composer};
mod flows;
pub use flows::{
    ago, flow_step, freshness_line, quick_picks, sheet_flow, FlowStep, FreshnessLine, QuickPicks,
    SheetFlow,
};
mod jump;
pub use jump::jump_to_latest;
mod work;
pub use work::{activity_pill, work_card, ActivityPill, WorkCard, WorkState};
mod flow_graph;
pub use flow_graph::{
    flow_edge, flow_graph, flow_layout, flow_node, EdgeState, FlowEdge, FlowGraph, FlowNode,
    NodeState,
};
mod meters;
pub use meters::{allocation_bar, key_values, share, status_dot, AllocationBar, Share};
mod snackbar;
pub use snackbar::{snackbar, Snackbar};
mod search;
pub use search::{search_field, SearchField};
mod prompts;
pub use prompts::{action_sheet, alert_dialog, prompt_action, Prompt, PromptAction};
mod list_row;
pub use list_row::{
    list_row, list_section, swipe_action, ListRow, SwipeAction, SwipeSide, SwipeTone,
};
mod popovers;
mod progress;
mod sheet;
mod speed_dial;
mod tab_view;
pub use action_dock::{action_dock, dock_action, dock_search, ActionDock, DockAction, DockSearch};
pub use sheet::{bottom_sheet, BottomSheet, SheetDetent};
pub use speed_dial::{speed_dial, SpeedDial};
pub use tab_view::{tab_destination, tab_view, TabDestination, TabView};
mod split;
mod split_view;
pub mod tokens;
pub use dates::{
    calendar, date_picker, date_range_picker, days_in_month, time_picker, Calendar, CalendarDate,
    DatePicker, DatePickerState, DateRange, DateRangePicker, TimeOfDay, TimePicker,
};
pub use forms::{
    color_picker, combobox, drop_zone, form_field, number_input, otp_input, radio_group, rating,
    tag_input, ColorPicker, Combobox, ComboboxState, DropZone, FormField, Hsl, Hsva, NumberInput,
    OtpInput, RadioGroup, Rating, TagInput, TagInputState,
};
pub use icons::{icon, svg_icon, Icon, IconElement, IconSet, SvgIcon, ALL_ICONS};
mod value_controls;
pub use bars::{
    button_bar, segmented_control, tab, tab_bar, tab_item, tabs, toolbar, ButtonBar,
    SelectionControl, Tab, TabItem, TabPlacement, TabVariant, Tabs, Toolbar,
};
pub use code_view::{code_view, CodeView};
pub use data::{
    data_item, lazy_list, table, table_column, table_row, tree_node, tree_view, virtual_list,
    DataItem, LazyList, SortDirection, Table, TableColumn, TableRow, TreeNode, TreeView,
    VirtualList,
};
pub use dialogs::{dialog, Dialog};
pub use inputs::{text_area, text_field, TextInput};
pub use menus::{
    context_menu, menu, menu_item, menu_separator, menu_submenu, ContextMenu, Menu, MenuItem,
};
pub use navigation::{
    navigation, navigation_item, Navigation, NavigationItem, NavigationPlacement,
};
pub use popovers::{hover_card, popover, tooltip, Popover, Tooltip};
pub use progress::{gauge, loading, progress, progress_indeterminate, spinner, Progress};
pub use split::{split, SplitPane};
pub use split_view::{navigation_split_view, NavigationSplitView, SidebarPlace};
pub use value_controls::{
    knob, range_slider, select, select_item, slider, RangeSlider, Select, SelectItem, Slider,
};
/// A composed, owned UI description. No callback is run while building it.
pub struct Element<C> {
    node: Node,
    auto_id: bool,
    children: Vec<Element<C>>,
    callback: Option<Callback<C>>,
    /// Selectable containers: the selected text changed.
    select_text: Option<ChangeText<C>>,
    /// Containers: the laid-out width changed.
    width: Option<ChangeNumber<C>>,
    /// Containers: the laid-out height changed.
    height: Option<ChangeNumber<C>>,
    /// Containers: the pointer entered (true) or left (false) the bounds.
    hover: Option<Change<C>>,
    /// Containers: keyboard focus entered (true) or left (false) the subtree.
    focus_within: Option<Change<C>>,
    /// Containers: Escape that nothing else used.
    escape: Option<Click<C>>,
    /// Scroll containers: pulled past the top and let go.
    refresh: Option<Click<C>>,
    /// End-anchored scroll containers: left (true) or back at (false) the end.
    end_away: Option<Change<C>>,
    validation_error: Option<String>,
    input_activation: Option<ClickWith<C>>,
    input_key: Option<InputKeyCallback<C>>,
    /// Containers: application keys nothing else used.
    key_press: Option<KeyPressCallback<C>>,
    /// Containers: pointer surface events.
    pointer: Option<PointerCallback<C>>,
    /// Containers: a drag began on them; the offset from the press.
    drag: Option<DragCallback<C>>,
    drag_start: Option<Click<C>>,
    drag_from: Option<DragCallback<C>>,
    drag_end: Option<Click<C>>,
    /// Pages: the title and buttons a `navigation_stack` puts in its bar.
    navigation: Option<Box<PageNavigation<C>>>,
}
/// What a page shows in its navigation bar; read by `navigation_stack`.
struct PageNavigation<C> {
    title: String,
    large_title: bool,
    buttons: Vec<(String, Click<C>)>,
}
impl<C> Element<C> {
    /// The page's title in its `navigation_stack` bar. On iOS it is the
    /// navigation bar's title; elsewhere Volt draws the bar.
    pub fn navigation_title(mut self, title: impl Into<String>) -> Self {
        self.page_navigation().title = title.into();
        self
    }
    /// Show the title large above the page, as iOS top-level pages do.
    pub fn large_title(mut self, large: bool) -> Self {
        self.page_navigation().large_title = large;
        self
    }
    /// A trailing button in the page's navigation bar.
    pub fn bar_button(
        mut self,
        label: impl Into<String>,
        on_click: impl FnMut(&mut C) + 'static,
    ) -> Self {
        self.page_navigation()
            .buttons
            .push((label.into(), Box::new(on_click)));
        self
    }
    fn page_navigation(&mut self) -> &mut PageNavigation<C> {
        self.navigation.get_or_insert_with(|| {
            Box::new(PageNavigation {
                title: String::new(),
                large_title: false,
                buttons: Vec::new(),
            })
        })
    }
    /// Whether a tab view's bar is in this tree.
    #[cfg(feature = "mobile")]
    pub(crate) fn has_tab_bar(&self) -> bool {
        self.node.ext.tab_bar.is_some() || self.children.iter().any(|c| c.has_tab_bar())
    }
    /// Volt draws the bars (Android): keep them clear of the system's. The
    /// navigation bar starts below the status bar; the tab bar ends above
    /// the gesture handle, and steps aside while the keyboard is up.
    #[cfg(feature = "mobile")]
    pub(crate) fn inset_drawn_bars(&mut self, [top, _, bottom, _]: [f32; 4], keyboard: bool) {
        let n = &mut self.node;
        if n.ext.navigation_bar.is_some() && top > 0. {
            if let Some(h) = n.height.as_mut() {
                *h += top;
            }
            let vertical = n.padding_vertical.unwrap_or(n.padding);
            n.padding_top = Some(n.padding_top.unwrap_or(vertical) + top);
        }
        if n.ext.tab_bar.is_some() {
            if keyboard {
                n.ext.visible = Some(false.into());
            } else if bottom > 0. {
                if let Some(h) = n.height.as_mut() {
                    *h += bottom;
                }
                let vertical = n.padding_vertical.unwrap_or(n.padding);
                n.padding_bottom = Some(n.padding_bottom.unwrap_or(vertical) + bottom);
            }
        }
        for child in &mut self.children {
            child.inset_drawn_bars([top, 0., bottom, 0.], keyboard);
        }
    }
    /// Native controls are on: hide Volt's drawing of the parts the host
    /// draws itself.
    #[cfg(feature = "mobile")]
    pub(crate) fn hide_native_parts(&mut self) {
        if self.node.ext.native_hidden {
            self.node.ext.visible = Some(false.into());
        }
        for child in &mut self.children {
            child.hide_native_parts();
        }
    }
    /// Hide Volt's navigation bars for a host that draws them natively. Their
    /// controls still run through `Runtime::activate_navigation`.
    #[cfg(feature = "mobile")]
    pub(crate) fn hide_navigation_bars(&mut self) {
        if self.node.ext.navigation_bar.is_some() || self.node.ext.tab_bar.is_some() {
            self.node.ext.visible = Some(false.into());
        }
        // The host shows its own alert: Volt's copy draws nothing and takes
        // no input, but its buttons stay for the host to run.
        if self.node.ext.prompt.is_some() {
            self.node.overlay = None;
            self.node.ext.visible = Some(false.into());
        }
        for child in &mut self.children {
            child.hide_navigation_bars();
        }
    }
    /// Keep overlays (sheets, dialogs, menus) inside the screen's safe area,
    /// [top, right, bottom, left] in logical points, when the page itself
    /// runs under the status bar and home indicator.
    #[cfg(feature = "mobile")]
    pub(crate) fn inset_overlays(&mut self, [top, right, bottom, left]: [f32; 4]) {
        if self.node.overlay.is_some() {
            let n = &mut self.node;
            let base = n.padding;
            let vertical = n.padding_vertical.unwrap_or(base);
            let horizontal = n.padding_horizontal.unwrap_or(base);
            n.padding_top = Some(n.padding_top.unwrap_or(vertical) + top);
            // A bottom sheet meets the bottom edge; dialogs and menus don't.
            if n.flow != Some(Flow::Bottom) {
                n.padding_bottom = Some(n.padding_bottom.unwrap_or(vertical) + bottom);
            }
            n.padding_left = Some(n.padding_left.unwrap_or(horizontal) + left);
            n.padding_right = Some(n.padding_right.unwrap_or(horizontal) + right);
        }
        for child in &mut self.children {
            child.inset_overlays([top, right, bottom, left]);
        }
    }
    /// Give nodes that sit above the host's bottom bars that much more
    /// height (a spacer) or bottom padding.
    #[cfg(feature = "mobile")]
    pub(crate) fn inset_above_bars(&mut self, bottom: f32) {
        if self.node.ext.above_bars {
            // A fixed-height spacer grows; anything else gains padding.
            let n = &mut self.node;
            if let Some(h) = n.height.as_mut() {
                *h += bottom;
            } else {
                let vertical = n.padding_vertical.unwrap_or(n.padding);
                n.padding_bottom = Some(n.padding_bottom.unwrap_or(vertical) + bottom);
            }
        }
        for child in &mut self.children {
            child.inset_above_bars(bottom);
        }
    }
    /// Bottom sheets make room for the keyboard: as on iOS, a sheet goes to
    /// its full height while you type, and keeps its content above the
    /// keyboard with its surface running on behind it.
    #[cfg(feature = "mobile")]
    pub(crate) fn lift_sheets(&mut self, keyboard: f32) {
        if self.node.ext.keyboard_room {
            let n = &mut self.node;
            n.height = None;
            n.ext.fraction[1] = Some(1.);
            let vertical = n.padding_vertical.unwrap_or(n.padding);
            n.padding_bottom = Some(n.padding_bottom.unwrap_or(vertical) + keyboard);
        }
        for child in &mut self.children {
            child.lift_sheets(keyboard);
        }
    }
    #[cfg(feature = "mobile")]
    pub(crate) fn host_font(mut self, family: &str) -> Self {
        self.node
            .style
            .font_family
            .get_or_insert_with(|| family.to_owned());
        self
    }
    fn new(kind: Kind) -> Self {
        Self {
            node: {
                let mut node = Node::new(kind);
                if kind == Kind::Button {
                    node.style.radius = Some(Rounding::Radius(6.));
                }
                node
            },
            auto_id: true,
            children: vec![],
            callback: None,
            select_text: None,
            width: None,
            height: None,
            hover: None,
            focus_within: None,
            escape: None,
            refresh: None,
            end_away: None,
            validation_error: None,
            input_activation: None,
            input_key: None,
            key_press: None,
            pointer: None,
            drag: None,
            drag_start: None,
            drag_from: None,
            drag_end: None,
            navigation: None,
        }
    }
}
/// Validated layout tree and its directly connected Rust closures.
pub struct BuiltUi<C> {
    document: Document,
    handlers: Handlers<'static, C>,
}
impl<C> BuiltUi<C> {
    pub fn into_parts(self) -> (Document, Handlers<'static, C>) {
        (self.document, self.handlers)
    }
}

/// The most bytes one text or label node may hold (the document limit).
const MAX_DISPLAY_TEXT: usize = 8192;

/// Shorten display text over the document limit instead of rejecting the whole
/// tree: an app showing a long message, file or error should lose the tail of
/// that one node, not its window. Editable text is left alone (cutting it would
/// change what the person typed) and stays under the document's own checks.
fn fit_display_text(node: &mut Node, path: &str) {
    if node.editor.is_some() {
        return;
    }
    let mut cut = false;
    if let Some(text) = node.text.as_mut().filter(|t| t.len() > MAX_DISPLAY_TEXT) {
        let kept = shorten(text, MAX_DISPLAY_TEXT);
        node.ext.spans.retain(|s| s.end <= kept);
        cut = true;
    }
    if let Some(label) = node.label.as_mut().filter(|t| t.len() > MAX_DISPLAY_TEXT) {
        shorten(label, MAX_DISPLAY_TEXT);
        cut = true;
    }
    if cut {
        static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("volt-ui-kit: {path}: text over {MAX_DISPLAY_TEXT} bytes was shortened to fit (shown once per run)");
        }
    }
}

/// Cut `text` to at most `limit` bytes on a character boundary, ending in an
/// ellipsis. Returns the length kept before the ellipsis.
fn shorten(text: &mut String, limit: usize) -> usize {
    let mut end = limit - '…'.len_utf8();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.push('…');
    end
}

impl<C: 'static> Element<C> {
    /// Embed a view written for its own state inside a larger app.
    ///
    /// `access` finds the view's state inside the parent state; every callback
    /// in the tree then runs against that part. A self-contained screen, or a
    /// whole example program's `view`, can be reused without rewriting its
    /// callbacks:
    ///
    /// ```
    /// use volt_ui_kit::ui::prelude::*;
    ///
    /// #[derive(Default)]
    /// struct Counter { count: u32 }
    /// fn counter(state: &Counter, key: &str) -> Element<Counter> {
    ///     button(format!("Clicked {}", state.count))
    ///         .key(key)
    ///         .on_click(|state: &mut Counter| state.count += 1)
    ///         .into()
    /// }
    ///
    /// #[derive(Default)]
    /// struct App { left: Counter, right: Counter }
    /// fn view(app: &App) -> Element<App> {
    ///     hstack![
    ///         counter(&app.left, "left").map_state(|app: &mut App| &mut app.left),
    ///         counter(&app.right, "right").map_state(|app: &mut App| &mut app.right),
    ///     ]
    ///     .into()
    /// }
    /// # view(&App::default()).build().unwrap();
    /// ```
    ///
    /// Keys are not renamed and are unique across the whole window, so each
    /// copy of a view needs keys of its own.
    pub fn map_state<P: 'static>(self, access: impl Fn(&mut P) -> &mut C + 'static) -> Element<P> {
        let access: Access<P, C> = std::rc::Rc::new(access);
        self.map_state_with(&access)
    }
    fn map_state_with<P: 'static>(self, a: &Access<P, C>) -> Element<P> {
        Element {
            node: self.node,
            auto_id: self.auto_id,
            children: self
                .children
                .into_iter()
                .map(|child| child.map_state_with(a))
                .collect(),
            callback: self.callback.map(|f| f.map_state(a)),
            select_text: self.select_text.map(|f| lift1(f, a)),
            width: self.width.map(|f| lift1(f, a)),
            height: self.height.map(|f| lift1(f, a)),
            hover: self.hover.map(|f| lift1(f, a)),
            focus_within: self.focus_within.map(|f| lift1(f, a)),
            escape: self.escape.map(|f| lift0(f, a)),
            refresh: self.refresh.map(|f| lift0(f, a)),
            end_away: self.end_away.map(|f| lift1(f, a)),
            validation_error: self.validation_error,
            input_activation: self.input_activation.map(|f| lift2(f, a)),
            input_key: self.input_key.map(|f| lift1(f, a)),
            key_press: self.key_press.map(|f| lift1(f, a)),
            pointer: self.pointer.map(|f| lift1(f, a)),
            drag: self.drag.map(|f| lift1(f, a)),
            drag_start: self.drag_start.map(|f| lift0(f, a)),
            drag_from: self.drag_from.map(|f| lift1(f, a)),
            drag_end: self.drag_end.map(|f| lift0(f, a)),
            navigation: self.navigation.map(|n| {
                let PageNavigation {
                    title,
                    large_title,
                    buttons,
                } = *n;
                Box::new(PageNavigation {
                    title,
                    large_title,
                    buttons: buttons
                        .into_iter()
                        .map(|(label, f)| (label, lift0(f, a)))
                        .collect(),
                })
            }),
        }
    }
    /// Lower to the shared runtime directly; no JSON serialization or parsing.
    /// Rejects missing callbacks, duplicate keys and invalid geometry/styles.
    pub fn build(self) -> Result<BuiltUi<C>, DocumentError> {
        fn lower<C: 'static>(
            element: Element<C>,
            path: String,
            depth: usize,
            count: &mut usize,
            handlers: &mut Handlers<'static, C>,
        ) -> Result<Node, DocumentError> {
            *count += 1;
            if depth > MAX_DEPTH || *count > MAX_NODES {
                return Err(DocumentError(format!(
                    "{path}: node count or depth limit exceeded"
                )));
            }
            let Element {
                mut node,
                auto_id,
                children,
                callback,
                select_text,
                width,
                height,
                hover,
                focus_within,
                escape,
                refresh,
                end_away,
                validation_error,
                input_activation,
                input_key,
                key_press,
                pointer,
                drag,
                drag_start,
                drag_from,
                drag_end,
                // Read by navigation_stack; a page outside a stack has no bar.
                navigation: _,
            } = element;
            if let Some(message) = validation_error {
                return Err(DocumentError(format!("{path}: {message}")));
            }
            fit_display_text(&mut node, &path);
            if auto_id {
                node.id = path.clone();
            }
            if let Some(f) = select_text {
                let name = format!("rust-select-{}", *count);
                handlers
                    .on_text_changed(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_select_text = Some(name);
            }
            if let Some(f) = width {
                let name = format!("rust-width-{}", *count);
                handlers
                    .on_value_changed(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_width = Some(name);
            }
            if let Some(f) = height {
                let name = format!("rust-height-{}", *count);
                handlers
                    .on_value_changed(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_height = Some(name);
            }
            if let Some(f) = drag_start {
                let name = format!("rust-drag-start-{}", *count);
                handlers
                    .on_activate(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_drag_start = Some(name);
            }
            if let Some(f) = drag_end {
                let name = format!("rust-drag-end-{}", *count);
                handlers
                    .on_activate(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_drag_end = Some(name);
            }
            if let Some(f) = drag_from {
                let name = format!("rust-drag-from-{}", *count);
                handlers
                    .on_context_requested(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_drag_from = Some(name);
            }
            if let Some(f) = drag {
                let name = format!("rust-drag-{}", *count);
                handlers
                    .on_context_requested(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_drag = Some(name);
            }
            if let Some(f) = hover {
                let name = format!("rust-hover-{}", *count);
                handlers
                    .on_toggle_changed(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_hover = Some(name);
            }
            if let Some(f) = focus_within {
                let name = format!("rust-focus-within-{}", *count);
                handlers
                    .on_toggle_changed(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_focus_within = Some(name);
            }
            if let Some(f) = escape {
                let name = format!("rust-escape-{}", *count);
                handlers
                    .on_activate(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_escape = Some(name);
            }
            if let Some(f) = refresh {
                let name = format!("rust-refresh-{}", *count);
                handlers
                    .on_activate(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.ext.on_refresh = Some(name);
            }
            if let Some(f) = end_away {
                let name = format!("rust-end-away-{}", *count);
                handlers
                    .on_toggle_changed(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.ext.on_end_away = Some(name);
            }
            if let Some(f) = input_activation {
                let name = format!("rust-input-{}", *count);
                handlers
                    .on_activate_counted(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_activate_input = Some(name);
            }
            if let Some(f) = input_key {
                let name = format!("rust-key-input-{}", *count);
                handlers
                    .on_input_key(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_input_key = Some(name);
            }
            if let Some(f) = key_press {
                let name = format!("rust-key-press-{}", *count);
                handlers
                    .on_key_press(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_key_press = Some(name);
            }
            if let Some(f) = pointer {
                let name = format!("rust-pointer-{}", *count);
                handlers
                    .on_pointer(&name, f)
                    .map_err(|e| DocumentError(e.to_string()))?;
                node.on_pointer = Some(name);
            }
            if let Some(callback) = callback {
                let name = format!("rust-action-{}", *count);
                match callback {
                    Callback::Click(f) => {
                        handlers
                            .on_activate(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        node.on_activate = Some(name);
                    }
                    Callback::Change(f) => {
                        handlers
                            .on_toggle_changed(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        node.on_toggle_changed = Some(name);
                    }
                    Callback::Text {
                        change,
                        submit,
                        cancel,
                        selection,
                        key,
                    } => {
                        if let Some(f) = selection {
                            let action = format!("{name}-selection");
                            handlers
                                .on_selection_changed(&action, f)
                                .map_err(|e| DocumentError(e.to_string()))?;
                            node.on_selection = Some(action);
                        }
                        if let Some(f) = key {
                            let action = format!("{name}-key");
                            handlers
                                .on_key(&action, f)
                                .map_err(|e| DocumentError(e.to_string()))?;
                            node.on_key = Some(action);
                        }
                        if let Some(f) = change {
                            let action = format!("{name}-change");
                            handlers
                                .on_text_changed(&action, f)
                                .map_err(|e| DocumentError(e.to_string()))?;
                            node.on_text_changed = Some(action);
                        }
                        if let Some(f) = submit {
                            let action = format!("{name}-submit");
                            handlers
                                .on_activate(&action, f)
                                .map_err(|e| DocumentError(e.to_string()))?;
                            node.on_submit = Some(action);
                        }
                        if let Some(f) = cancel {
                            let action = format!("{name}-cancel");
                            handlers
                                .on_activate(&action, f)
                                .map_err(|e| DocumentError(e.to_string()))?;
                            node.on_cancel = Some(action);
                        }
                    }
                    Callback::Number(f) => {
                        handlers
                            .on_value_changed(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        if let Some(slider) = node.slider.as_mut() {
                            slider.on_change = Some(name.clone());
                        }
                        if let Some(split) = node.split.as_mut() {
                            split.on_change = Some(name);
                        }
                    }
                    Callback::Range { lower, upper } => {
                        let low = format!("{name}-lower");
                        handlers
                            .on_value_changed(&name, upper)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        handlers
                            .on_value_changed(&low, lower)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        if let Some(slider) = node.slider.as_mut() {
                            slider.on_change = Some(name);
                            slider.on_lower_change = Some(low);
                        }
                    }
                    Callback::Context(f) => {
                        handlers
                            .on_context_requested(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        node.on_context = Some(name);
                    }
                    Callback::Window(f) => {
                        handlers
                            .on_window_changed(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        if let Some(list) = node.virtual_list.as_mut() {
                            list.on_window_change = Some(name);
                        }
                    }
                    Callback::Files(f) => {
                        handlers
                            .on_files_dropped(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        node.on_files_dropped = Some(name);
                    }
                    Callback::Link(f) => {
                        handlers
                            .on_link(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        node.ext.on_link = Some(name);
                    }
                    Callback::Code { input, caret, fold } => {
                        handlers
                            .on_code_input(&name, input)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        if let Some(code) = node.ext.code.as_mut() {
                            let code = std::sync::Arc::make_mut(code);
                            if let Some(fold) = fold {
                                let fold_name = format!("{name}-fold");
                                handlers
                                    .on_code_fold(&fold_name, fold)
                                    .map_err(|e| DocumentError(e.to_string()))?;
                                code.on_fold = Some(fold_name);
                            }
                            if let Some(caret) = caret {
                                let caret_name = format!("{name}-caret");
                                handlers
                                    .on_code_caret(&caret_name, caret)
                                    .map_err(|e| DocumentError(e.to_string()))?;
                                code.on_caret_rect = Some(caret_name);
                            }
                            code.on_input = Some(name);
                        }
                    }
                    Callback::Dismiss(f) => {
                        handlers
                            .on_activate(&name, f)
                            .map_err(|e| DocumentError(e.to_string()))?;
                        if let Some(overlay) = node.overlay.as_mut() {
                            overlay.dismiss_action = Some(name);
                        }
                    }
                }
            }
            node.children = children
                .into_iter()
                .enumerate()
                .map(|(i, child)| lower(child, format!("{path}-{i}"), depth + 1, count, handlers))
                .collect::<Result<_, _>>()?;
            Ok(node)
        }
        let mut handlers = Handlers::default();
        let root = lower(self, "auto-root".into(), 0, &mut 0, &mut handlers)?;
        let document = Document::from_node(root)?;
        document.validate_connections(&handlers, &Bindings::default())?;
        Ok(BuiltUi { document, handlers })
    }
}

pub struct Text<C>(Element<C>);
pub struct Badge<C>(Element<C>);
pub struct Separator<C>(Element<C>);
pub struct Spacer<C>(Element<C>);
pub struct Button<C>(Element<C>);
pub struct Checkable<C>(Element<C>);
pub struct Container<C>(Element<C>);
impl<C> Container<C> {
    /// Mask the container's content with `mask`: content shows only where
    /// the mask is opaque (`MaskMode::Alpha`) or bright
    /// (`MaskMode::Luminance`), so a gradient mask fades it and an image
    /// mask cuts it out. The mask is laid out like the container's other
    /// children (in a `zstack`, over them; place it with `.offset`), is
    /// never painted on its own, and takes no pointer input. Call it after
    /// the container has all its children: the mask must stay the last.
    /// For a plain outline, `.clip(Clip::Path(..))` is cheaper.
    pub fn mask(mut self, mask: impl Into<Element<C>>, mode: MaskMode) -> Self {
        let mut mask = mask.into();
        mask.node.ext.mask = Some(mode);
        self.0.children.push(mask);
        self
    }
}
/// A stack whose horizontal/vertical direction can change at viewport breakpoints.
pub struct Stack<C>(Element<C>);
macro_rules! element_from {
    ($($name:ident),+ $(,)?) => { $(
        impl<C> From<$name<C>> for Element<C> {
            fn from(value: $name<C>) -> Self { value.0 }
        }
    )+ };
}
element_from!(Text, Badge, Separator, Spacer, Button, Checkable, Container, Stack);

// Deliberately common visual/layout modifiers, not a stringly property map.
macro_rules! modifiers {
    ($target:ident, [$($field:tt)*], [$($auto:tt)*]) => {
        modifiers!($target, [], [$($field)*], [$($auto)*]);
    };
    ($target:ident, [$($generic:ident),*], [$($field:tt)*], [$($auto:tt)*]) => {
        impl<C $(, $generic)*> $target<C $(, $generic)*> {
            /// Stable, globally unique identity. Required on dynamic interactive items.
            /// Must be 1..=128 ASCII letters/digits/underscore/hyphen; checked at build.
            pub fn key(mut self, key: impl Into<String>) -> Self {
                self.$($field)*.id = key.into(); self.$($auto)* = false; self
            }
            /// A screen-reader name independent of the painted label or placeholder.
            /// Required for meaningful icon-only/custom hit targets. Does not alter layout.
            pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
                self.$($field)*.accessible_label = Some(label.into()); self
            }
            /// What a screen reader calls it: a container that acts as a
            /// button says Button, so it's announced and activated as one.
            pub fn accessible_role(mut self, role: crate::declarative::AccessRole) -> Self {
                self.$($field)*.access_role = Some(role); self
            }
            pub fn width(mut self, value: f32) -> Self { self.$($field)*.width = Some(value); self }
            /// Logical size limits; they apply to fixed, flexible and natural sizes.
            pub fn min_width(mut self, value: f32) -> Self { self.$($field)*.ext.min[0] = Some(value); self }
            pub fn max_width(mut self, value: f32) -> Self { self.$($field)*.ext.max[0] = Some(value); self }
            pub fn min_height(mut self, value: f32) -> Self { self.$($field)*.ext.min[1] = Some(value); self }
            pub fn max_height(mut self, value: f32) -> Self { self.$($field)*.ext.max[1] = Some(value); self }
            /// A share (0..=1) of the parent's available width, like `w-1/2`.
            pub fn width_fraction(mut self, value: f32) -> Self { self.$($field)*.ext.fraction[0] = Some(value); self }
            pub fn height_fraction(mut self, value: f32) -> Self { self.$($field)*.ext.fraction[1] = Some(value); self }
            /// Width over height; the unset axis follows the other.
            pub fn aspect_ratio(mut self, value: f32) -> Self { self.$($field)*.ext.aspect = Some(value); self }
            /// A width that changes at breakpoints.
            pub fn responsive_width(mut self, value: impl Into<Responsive<f32>>) -> Self { self.$($field)*.ext.responsive_width = Some(value.into()); self }
            /// Show or hide at breakpoints; hidden content takes no space.
            pub fn visible(mut self, value: impl Into<Responsive<bool>>) -> Self { self.$($field)*.ext.visible = Some(value.into()); self }
            /// Columns this item spans inside a `grid`.
            pub fn column_span(mut self, value: u16) -> Self { self.$($field)*.ext.span = value; self }
            /// The mouse cursor while the pointer is over this element.
            pub fn cursor(mut self, value: Cursor) -> Self { self.$($field)*.ext.cursor = Some(value); self }
            /// Paint-time translation in logical pixels; layout and hit targets stay put.
            /// Isolate this subtree and blend its colours with content below it.
            /// Keep child blending within this isolated group.
            pub fn isolate(mut self, enabled: bool) -> Self { self.$($field)*.effects.isolate = enabled; self }
            /// One entry reveal per key/revision when the laid-out box first enters view.
            /// Never changes scrolling, hit geometry or accessibility semantics.
            pub fn reveal_on_scroll(mut self, effect: Transition) -> Self { self.$($field)*.effects.scroll_reveal = Some(effect); self }
            pub fn blend_mode(mut self, mode: BlendMode) -> Self { self.$($field)*.effects.blend = mode; self }
            pub fn offset(mut self, x: f32, y: f32) -> Self { self.$($field)*.ext.offset = [x, y]; self }
            /// Draw the border only on these edges (straight edges; corners stay square).
            pub fn border_sides(mut self, sides: Sides) -> Self { self.$($field)*.ext.border_sides = Some(sides); self }
            pub fn border_style(mut self, style: BorderStyle) -> Self { self.$($field)*.ext.border_style = style; self }


            /// Interpolate keyed position/size changes. Nested layout motion
            /// composes with its parent's transform; use stable keys.
            pub fn layout_animation(mut self, animation: Animation) -> Self {
                self.$($field)*.effects.layout_animation = Some(animation);
                self
            }
            /// Match geometry across differently keyed instances/parents.
            pub fn shared_element(mut self, key: impl Into<String>) -> Self {
                self.$($field)*.effects.shared = Some(key.into());
                self
            }
            /// Pointer-captured direct manipulation with bounded optional momentum.
            pub fn drag_motion(mut self, policy: crate::motion::DragMotion) -> Self {
                self.$($field)*.effects.drag_motion = Some(policy);
                self
            }
            /// A finite, seekable clock-driven sequence. The same revision
            /// preserves playback across ordinary recomposition.
            pub fn timeline(mut self, sequence: crate::motion::Timeline) -> Self {
                self.$($field)*.effects.timeline = Some(sequence);
                self
            }
            /// Apply a logical 2D transform to this subtree, including input.
            pub fn transform(mut self, value: crate::motion::Transform2D) -> Self {
                self.$($field)*.effects.base.transform = Some(value);
                self
            }
            pub fn scale(mut self, x: f32, y: f32) -> Self {
                let t = self.$($field)*.effects.base.transform.unwrap_or_default();
                self.$($field)*.effects.base.transform = Some(t.scale(x, y));
                self
            }
            pub fn rotate(mut self, degrees: f32) -> Self {
                let t = self.$($field)*.effects.base.transform.unwrap_or_default();
                self.$($field)*.effects.base.transform = Some(t.rotate(degrees));
                self
            }
            /// A linear or radial gradient fill, resolved from theme tokens.
            pub fn background_gradient(mut self, gradient: Gradient) -> Self { self.$($field)*.ext.gradient = Some(gradient); self }
            /// Remove a component's fixed-width default; use the parent's cross-axis allocation.
            /// In a vertical stack this fills the available width. Horizontal stacks still use flex.
            pub fn fill_width(mut self) -> Self { self.$($field)*.width = None; self }
            /// Drop an explicit height so the parent decides (stretch or flex).
            pub fn fill_height(mut self) -> Self { self.$($field)*.height = None; self }
            pub fn height(mut self, value: f32) -> Self { self.$($field)*.height = Some(value); self }
            pub fn flex(mut self, value: f32) -> Self { self.$($field)*.flex = value; self }
            pub fn color(mut self, value: impl Into<String>) -> Self { self.$($field)*.style.color = Some(value.into()); self }
            pub fn background(mut self, value: impl Into<String>) -> Self { self.$($field)*.style.background = Some(value.into()); self }
            pub fn border_color(mut self, value: impl Into<String>) -> Self { self.$($field)*.style.border_color = Some(value.into()); self }
            pub fn accent_color(mut self, value: impl Into<String>) -> Self { self.$($field)*.style.accent_color = Some(value.into()); self }
            pub fn border_width(mut self, value: f32) -> Self { self.$($field)*.style.border_width = Some(value); self }
            /// Numeric radius compatibility alias; prefer rounded(number/preset).
            pub fn radius(self, value: f32) -> Self { self.rounded(value) }
            /// Numeric logical radius or Rounding::Full (resolved after layout).
            pub fn rounded(mut self, value: impl Into<Rounding>) -> Self {
                self.$($field)*.style.radius = Some(value.into()); self.$($field)*.style.corners = None; self
            }
            /// Set selected corner radii. First call makes unselected corners square;
            /// later calls update selected corners only. rounded resets all corners.
            pub fn rounded_on(mut self, value: impl Into<Rounding>, corners: impl Into<CornerSet>) -> Self {
                let mask = corners.into().0;
                if mask == 0 { return self; }
                let radii = self.$($field)*.style.corners.get_or_insert([Rounding::Radius(0.);4]);
                let value = value.into();
                for (i,radius) in radii.iter_mut().enumerate() { if mask & (1 << i) != 0 { *radius = value; } }
                self
            }
            /// Background color/image opacity, without fading children.
            pub fn background_opacity(mut self, value:f32)->Self { self.$($field)*.style.background_opacity=Some(value);self }
            pub fn background_image(mut self, image:impl Into<BackgroundImage>)->Self { self.$($field)*.surface.image=Some(image.into());self }
            /// Explicit clipping of children; own outer effects remain visible.
            pub fn clip_contents(mut self, value:bool)->Self { self.$($field)*.surface.clip=value.then_some(Clip::Rounded);self }
            pub fn clip(mut self, clip:Clip)->Self { self.$($field)*.surface.clip=Some(clip);self }
            /// Skip this box as a wheel-scroll starting target. Children remain
            /// eligible; painting and button/keyboard interaction are unchanged.
            /// Useful for empty decorative layers above another scroll view.
            /// Hover/drag surfaces can let wheel events scroll their ancestors.
            /// Default false preserves custom canvas wheel handling.
            pub fn wheel_passthrough(mut self, value: bool) -> Self { self.$($field)*.effects.wheel_passthrough = value; self }
            pub fn scroll_passthrough(mut self, value: bool) -> Self { self.$($field)*.effects.scroll_passthrough = value; self }
            /// Subtree group opacity. Does not disable pointer/keyboard interaction.
            pub fn opacity(mut self, value:f32) -> Self { self.$($field)*.effects.base.opacity=Some(value); self }
            pub fn shadow(mut self, value:Shadow) -> Self { self.$($field)*.effects.base.shadow=Some(value); self }
            /// Several drop and inner (`Shadow::inset`) shadows, drawn in
            /// order after any `.shadow`; at most 8. These are not animated.
            pub fn shadows(mut self, values: impl IntoIterator<Item = Shadow>) -> Self { self.$($field)*.effects.shadows = values.into_iter().collect(); self }
            pub fn glow(mut self, value:Glow) -> Self { self.$($field)*.effects.base.glow=Some(value); self }
            /// Share paint-only hover with enabled, mounted peers having this key.
            /// Does not dispatch callbacks, select, focus, scroll or open tooltips
            /// on peers. Use stable 1..128-byte keys; nearest nested link wins.
            pub fn hover_link(mut self, key: impl Into<String>) -> Self { self.$($field)*.hover_link=Some(key.into());self }
            pub fn hover_style(mut self, patch:impl FnOnce(VisualStyle)->VisualStyle) -> Self { self.$($field)*.effects.states[0]=patch(VisualStyle::default()); self }
            /// Appearance while disabled (`disabled:` variant).
            pub fn disabled_style(mut self, patch:impl FnOnce(VisualStyle)->VisualStyle) -> Self { self.$($field)*.effects.disabled=patch(VisualStyle::default()); self }
            pub fn pressed_style(mut self, patch:impl FnOnce(VisualStyle)->VisualStyle) -> Self { self.$($field)*.effects.states[1]=patch(VisualStyle::default()); self }
            pub fn focus_style(mut self, patch:impl FnOnce(VisualStyle)->VisualStyle) -> Self { self.$($field)*.effects.states[2]=patch(VisualStyle::default()); self }
            pub fn animate_on(mut self, interaction:Interaction, animation:Animation) -> Self { self.$($field)*.effects.animations[interaction.index()]=Some(animation); self }
            /// Animate explicit appearance changes for the same key after recomposition.
            pub fn animation(mut self, animation:Animation) -> Self { self.$($field)*.effects.animation=Some(animation); self }
            pub fn transition(mut self, transition:Transition) -> Self { self.$($field)*.effects.transition=Some(transition); self }
            /// Replay an enter transition without changing keys or page/input state.
            /// The same revision is stable across ordinary recompositions.
            pub fn transition_revision(mut self, revision: u64) -> Self { self.$($field)*.effects.transition_revision=revision; self }
            /// Continuous decorative motion; see [`Ambient`].
            pub fn ambient(mut self, ambient:Ambient) -> Self { self.$($field)*.effects.ambient=Some(ambient); self }
            pub fn font_family(mut self, value: impl Into<String>) -> Self { self.$($field)*.style.font_family = Some(value.into()); self }
            pub fn font_size(mut self, value: f32) -> Self { self.$($field)*.style.font_size = Some(value); self }
            /// Multiplies every font size beneath, explicit ones included (code views keep their own size). Nested scales multiply; clamped to 0.5..=2.
            pub fn text_scale(mut self, value: f32) -> Self { self.$($field)*.style.text_scale = Some(if value.is_finite() { value.clamp(0.5, 2.) } else { 1. }); self }
            pub fn font_weight(mut self, value: u16) -> Self { self.$($field)*.style.font_weight = Some(value); self }
            /// Horizontal alignment of text lines within the element (inherited).
            pub fn text_align(mut self, value: TextAlign) -> Self { self.$($field)*.style.text_align = Some(value); self }
            /// Line height as a multiple of the font size, e.g. `1.5` (inherited).
            pub fn line_height(mut self, value: f32) -> Self { self.$($field)*.style.line_height = Some(value); self }
            /// Cut text to this many lines, ending with an ellipsis (`line-clamp`).
            pub fn max_lines(mut self, value: u16) -> Self { self.$($field)*.style.max_lines = Some(value); self }
            /// One line with an ellipsis when it does not fit (`truncate`).
            pub fn truncate(mut self) -> Self { self.$($field)*.style.max_lines = Some(1); self }
            /// Keep text on one line; overflow is clipped (`whitespace-nowrap`).
            pub fn no_wrap(mut self, value: bool) -> Self { self.$($field)*.style.no_wrap = Some(value); self }
            /// Text inside can be selected with the pointer and copied
            /// (inherited); `false` opts a subtree out, e.g. list markers.
            pub fn selectable(mut self, value: bool) -> Self { self.$($field)*.ext.selectable = Some(value); self }
            pub fn underline(mut self, value: bool) -> Self { self.$($field)*.style.underline = Some(value); self }
            pub fn strikethrough(mut self, value: bool) -> Self { self.$($field)*.style.strikethrough = Some(value); self }
            /// Upper-case the text and label (`uppercase`).
            pub fn uppercase(mut self) -> Self {
                if let Some(t) = self.$($field)*.text.as_mut() { *t = t.to_uppercase(); }
                if let Some(l) = self.$($field)*.label.as_mut() { *l = l.to_uppercase(); }
                self
            }
            /// A font size that changes at breakpoints.
            pub fn responsive_font_size(mut self, value: impl Into<Responsive<f32>>) -> Self { self.$($field)*.ext.responsive_font_size = Some(value.into()); self }
            /// Tracking in em: `0.12` adds 12% of the font size after each character.
            pub fn letter_spacing(mut self, em: f32) -> Self { self.$($field)*.style.letter_spacing = Some(em); self }
            /// Equal-width digits (OpenType `tnum`) for figures that sit in
            /// columns or update in place. Inherited by text beneath.
            pub fn tabular_figures(mut self, value: bool) -> Self { self.$($field)*.style.tabular_figures = Some(value); self }
            pub fn font_style(mut self, value: FontStyle) -> Self {
                self.$($field)*.style.font_style = Some(match value { FontStyle::Normal => FontSlant::Normal, FontStyle::Italic => FontSlant::Italic }); self
            }
            pub fn italic(self, value: bool) -> Self { self.font_style(if value { FontStyle::Italic } else { FontStyle::Normal }) }
        }
    };
}
modifiers!(Element, [node], [auto_id]);
modifiers!(Text, [0.node], [0.auto_id]);
modifiers!(Badge, [0.node], [0.auto_id]);
modifiers!(Separator, [0.node], [0.auto_id]);
modifiers!(Spacer, [0.node], [0.auto_id]);
modifiers!(Button, [0.node], [0.auto_id]);
modifiers!(Checkable, [0.node], [0.auto_id]);
modifiers!(Container, [0.node], [0.auto_id]);
modifiers!(Stack, [0.node], [0.auto_id]);
// After `modifiers!`, which it uses.
mod media;

/// Retained vector commands; the closure executes during composition, not per frame.
pub fn canvas<C>(draw: impl FnOnce(&mut Canvas)) -> Element<C> {
    let mut element = Element::new(Kind::Canvas);
    draw(&mut element.node.surface.canvas);
    element
}
/// A canvas that plays `frames` once, `frame_ms` apart, at paint time (a
/// tween precomputed while composing), then keeps the last frame. It
/// restarts only when `revision` changes for this element's key, so
/// unrelated recompositions don't replay it. Reduced motion shows the last
/// frame at once. Give it a stable `.key(...)`.
pub fn canvas_frames<C>(frames: Vec<Canvas>, frame_ms: u32, revision: u64) -> Element<C> {
    frames_element(frames, frame_ms, revision, false)
}
/// Like [`canvas_frames`], but each revision plays once per key: a canvas
/// that comes back (you navigate away and return) with a revision it has
/// already played shows its last frame at once. For draw-ins that should
/// greet new data, not every visit.
pub fn canvas_frames_once<C>(frames: Vec<Canvas>, frame_ms: u32, revision: u64) -> Element<C> {
    frames_element(frames, frame_ms, revision, true)
}
/// A canvas drawn afresh every frame while it is on screen: `draw` gets the
/// canvas, its size in logical points and a clock in seconds. For living
/// things (Volt's Core, a voice level) that a precomputed sequence can't
/// hold. Keep `draw` cheap: it runs at the display's refresh rate.
///
/// Like [`Ambient`] motion, it stops asking for frames offscreen, in a
/// hidden, covered or unfocused window and under reduced motion, and is not
/// drawn while offscreen. While motion is reduced `draw` gets `t = 0.0`, so
/// make that moment the resting pose. The clock is shared and never
/// rewinds, so reduce it before narrowing it to `f32`:
///
/// ```
/// use volt_ui_kit::ui::prelude::*;
/// let pulse: Element<()> = canvas_live(|c, [w, h], t| {
///     let breath = (t % 4.0 / 4.0 * std::f64::consts::TAU).sin() as f32;
///     let r = w.min(h) * (0.3 + 0.05 * breath);
///     c.fill(VectorPath::circle(w / 2., h / 2., r), "#7DE3F4");
/// })
/// .key("core")
/// .width(120.)
/// .height(120.);
/// ```
pub fn canvas_live<C>(
    draw: impl Fn(&mut Canvas, [f32; 2], f64) + Send + Sync + 'static,
) -> Element<C> {
    let mut element = Element::new(Kind::Canvas);
    element.node.surface.live = Some(crate::graphics::CanvasLive(std::sync::Arc::new(draw)));
    element
}
fn frames_element<C>(frames: Vec<Canvas>, frame_ms: u32, revision: u64, once: bool) -> Element<C> {
    let mut element = Element::new(Kind::Canvas);
    element.node.surface.canvas = frames.last().cloned().unwrap_or_default();
    if frames.len() > 1 {
        element.node.surface.frames = Some(CanvasFrames {
            frames: frames.into(),
            frame_ms: frame_ms.clamp(8, 1000),
            revision,
            once,
        });
    }
    element
}
pub fn text<C>(value: impl Into<String>) -> Text<C> {
    let mut element = Element::new(Kind::Text);
    element.node.text = Some(value.into());
    Text(element)
}
pub fn badge<C>(value: impl Into<String>) -> Badge<C> {
    let mut element = Element::new(Kind::Badge);
    element.node.text = Some(value.into());
    Badge(element)
}
pub fn separator<C>() -> Separator<C> {
    Separator(Element::new(Kind::Separator))
}
/// Horizontal divider; separator() remains an equivalent compatibility name.
pub fn divider<C>() -> Separator<C> {
    separator()
}
/// A noninteractive flexible space along its parent's main layout axis.
/// For fixed space use `.flex(0.).width(...)` / `.height(...)`.
pub fn spacer<C>() -> Spacer<C> {
    let mut element = Element::new(Kind::Spacer);
    element.node.flex = 1.;
    Spacer(element)
}
pub fn button<C>(label: impl Into<String>) -> Button<C> {
    let mut element = Element::new(Kind::Button);
    element.node.label = Some(label.into());
    Button(element)
}
fn checkable<C>(kind: Kind, label: impl Into<String>, checked: bool) -> Checkable<C> {
    let mut element = Element::new(kind);
    element.node.label = Some(label.into());
    element.node.checked = checked;
    Checkable(element)
}
pub fn checkbox<C>(label: impl Into<String>, checked: bool) -> Checkable<C> {
    checkable(Kind::Checkbox, label, checked)
}
pub fn toggle<C>(label: impl Into<String>, checked: bool) -> Checkable<C> {
    checkable(Kind::Toggle, label, checked)
}
impl<C> Text<C> {
    pub fn tone(mut self, value: Tone) -> Self {
        self.0.node.tone = value;
        self
    }
}
impl<C> Badge<C> {
    pub fn tone(mut self, value: Tone) -> Self {
        self.0.node.tone = value;
        self
    }
}
/// Visual emphasis for a button. Every variant resolves through theme tokens,
/// so it follows light/dark mode and accent changes. Later style modifiers
/// (`.background`, `.hover_style`, ...) still override the variant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The theme's standard control surface.
    #[default]
    Neutral,
    /// Filled with the primary colour; the label picks a contrasting colour.
    Primary,
    /// A light primary tint with primary-coloured text: secondary emphasis.
    Soft,
    /// Transparent with a border.
    Outline,
    /// Transparent until hovered: toolbars and inline actions.
    Ghost,
    /// Destructive actions.
    Danger,
}
/// Standard control heights and label sizes, shared by buttons and bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSize {
    /// 28px tall, 12px labels.
    Small,
    /// 36px tall, 14px labels.
    #[default]
    Medium,
    /// 44px tall, 16px labels.
    Large,
}
impl ControlSize {
    pub fn height(self) -> f32 {
        match self {
            Self::Small => 28.,
            Self::Medium => 36.,
            Self::Large => 44.,
        }
    }
    pub fn font_size(self) -> f32 {
        match self {
            Self::Small => 12.,
            Self::Medium => 14.,
            Self::Large => 16.,
        }
    }
}
impl<C> Button<C> {
    pub fn enabled(mut self, value: bool) -> Self {
        self.0.node.enabled = value;
        self
    }
    /// While work it started runs: a spinner in place of the label, the
    /// button's size unchanged, and no second press. Call it last.
    pub fn busy(mut self, busy: bool) -> Container<C> {
        let key = self.0.node.id.clone();
        let (width, height) = (self.0.node.width, self.0.node.height);
        let flex = self.0.node.flex;
        let ink: ColorToken = if self.0.node.primary {
            ColorToken::PrimaryContent
        } else {
            ColorToken::Primary
        };
        if busy {
            // The label keeps its room but isn't drawn.
            self.0.node.style.color = Some("#00000000".into());
            self.0.node.enabled = false;
        }
        let mut layers: Vec<Element<C>> = vec![self.0];
        if busy {
            layers.push(spinner().accent_color(ink).into());
        }
        let mut c = zstack(layers).flow(Flow::Center).align(Align::Stretch);
        if !key.is_empty() {
            c = c.key(format!("{key}-busy"));
        }
        if let Some(w) = width {
            c = c.width(w);
        }
        if let Some(h) = height {
            c = c.height(h);
        }
        c.0.node.flex = flex;
        c
    }
    /// Apply a themed emphasis preset (see [`ButtonVariant`]).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        let style = &mut self.0.node.style;
        style.background = None;
        style.color = None;
        style.border_color = None;
        style.border_width = None;
        self.0.node.primary = variant == ButtonVariant::Primary;
        self.0.node.effects.states = Default::default();
        let tint = |token: ColorToken, percent: u8| token.alpha(percent);
        match variant {
            ButtonVariant::Neutral => self,
            ButtonVariant::Primary => self.primary(true),
            ButtonVariant::Soft => self
                .background(tint(ColorToken::Primary, 16))
                .color(ColorToken::Primary)
                .border_width(0.)
                .hover_style(|s| s.background(tint(ColorToken::Primary, 26)))
                .pressed_style(|s| s.background(tint(ColorToken::Primary, 36))),
            ButtonVariant::Outline => self
                .background(tint(ColorToken::BaseContent, 0))
                .color(ColorToken::BaseContent)
                .border_color(ColorToken::Border)
                .border_width(1.)
                .hover_style(|s| s.background(tint(ColorToken::BaseContent, 6)))
                .pressed_style(|s| s.background(tint(ColorToken::BaseContent, 12))),
            ButtonVariant::Ghost => self
                .background(tint(ColorToken::BaseContent, 0))
                .color(ColorToken::BaseContent)
                .border_width(0.)
                .hover_style(|s| s.background(tint(ColorToken::BaseContent, 8)))
                .pressed_style(|s| s.background(tint(ColorToken::BaseContent, 14))),
            ButtonVariant::Danger => self
                .background(ColorToken::Error)
                .color(ColorToken::ErrorContent)
                .border_width(0.)
                .hover_style(|s| s.opacity(0.9))
                .pressed_style(|s| s.opacity(0.78)),
        }
    }
    /// Standard height and label size (see [`ControlSize`]).
    pub fn size(self, size: ControlSize) -> Self {
        self.height(size.height()).font_size(size.font_size())
    }
    /// Mark a button that opens a menu, popup or section: a chevron is drawn
    /// at the trailing edge (pointing up while `open`) and the label starts
    /// at the leading edge.
    pub fn disclosure(mut self, open: bool) -> Self {
        self.0.node.disclosure = Some(open);
        self
    }
    /// Space before the label at the leading edge (default 10), e.g. to make
    /// room for an icon layered over the button.
    pub fn label_inset(mut self, value: f32) -> Self {
        self.0.node.ext.label_inset = Some(value);
        self
    }
    /// Place the label at the start, centre (default) or end of the button.
    pub fn label_align(mut self, align: Align) -> Self {
        self.0.node.flow = Some(match align {
            Align::Start => Flow::Left,
            Align::End => Flow::Right,
            Align::Center | Align::Stretch => Flow::Center,
        });
        self
    }
    /// Fill with the primary colour. The label uses the paired
    /// `PrimaryContent` colour so an inherited text colour (set on a parent)
    /// cannot make it unreadable; a later `.color(...)` still wins.
    pub fn primary(mut self, value: bool) -> Self {
        const LABEL: &str = "@primary-content";
        self.0.node.primary = value;
        let color = &mut self.0.node.style.color;
        if value && color.is_none() {
            *color = Some(LABEL.into());
        } else if !value && color.as_deref() == Some(LABEL) {
            *color = None;
        }
        self
    }
    pub fn on_click(mut self, callback: impl FnMut(&mut C) + 'static) -> Self {
        self.0.input_activation = None;
        self.0.callback = Some(Callback::Click(Box::new(callback)));
        self
    }
}
impl<C> Button<C> {
    /// Opt-in activation with press-time modifiers and an honest input source.
    /// Replaces `.on_click`; calling `.on_click` later replaces this handler.
    pub fn on_click_with(mut self, mut f: impl FnMut(&mut C, PointerActivation) + 'static) -> Self {
        self.0.callback = None;
        self.0.input_activation = Some(Box::new(move |c, event, _| f(c, event)));
        self
    }
    /// Pointer activation with the host's click count: one, two, or three.
    /// Other activation sources report zero. Replaces on_click/on_click_with.
    pub fn on_click_counted(
        mut self,
        f: impl FnMut(&mut C, PointerActivation, u8) + 'static,
    ) -> Self {
        self.0.callback = None;
        self.0.input_activation = Some(Box::new(f));
        self
    }
    /// Include this control in ordinary Tab traversal (default true). Pointer
    /// and accessibility activation stay available when false. Roving composites
    /// may choose one current member rather than each member's individual value.
    pub fn tab_stop(mut self, value: bool) -> Self {
        self.0.node.tab_stop = value;
        self
    }
    /// Focus this control when true first appears or changes from false to
    /// true for its stable key. Unchanged true never steals focus back from Tab.
    pub fn focus_when(mut self, value: bool) -> Self {
        self.0.node.input_focus = value;
        self
    }
    /// Only exact focused-control navigation/action keys reach this callback.
    /// Return false without mutation to retain the host's normal handling.
    pub fn on_input_key(mut self, f: impl FnMut(&mut C, InputKeyEvent) -> bool + 'static) -> Self {
        self.0.input_key = Some(Box::new(f));
        self
    }
}
impl<C> Checkable<C> {
    pub fn enabled(mut self, value: bool) -> Self {
        self.0.node.enabled = value;
        self
    }
    pub fn on_change(mut self, callback: impl FnMut(&mut C, bool) + 'static) -> Self {
        self.0.callback = Some(Callback::Change(Box::new(callback)));
        self
    }
}
fn container<C>(kind: Kind, children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    let mut element = Element::new(kind);
    element.children = children.into_iter().collect();
    Container(element)
}
pub fn column<C>(children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    container(Kind::Column, children)
}
pub fn row<C>(children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    container(Kind::Row, children)
}
/// A padded surface (12px on every edge unless `.padding(...)` overrides it).
pub fn panel<C>(children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    let mut panel = container(Kind::Panel, children);
    panel.0.node.padding = 12.;
    panel
}
/// Alias for [`column()`]: a vertically arranged stack of children.
pub fn vstack<C>(children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    column(children)
}
/// Alias for [`row()`]: a horizontally arranged stack of children.
pub fn hstack<C>(children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    row(children)
}
/// An adaptive stack; defaults to vertical. Fixed stacks do not expose direction.
/// Equal-width columns (two by default); see `columns` and `min_column_width`.
/// Items fill rows left to right, span with `column_span` and share row heights.
pub fn grid<C>(children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    let mut container = column(children);
    container.0.node.ext.grid = Some(GridColumns::Count(2));
    container
}
pub fn stack<C>(children: impl IntoIterator<Item = Element<C>>) -> Stack<C> {
    Stack(container(Kind::Stack, children).0)
}
/// Overlapping layers, centered by default; later children paint/hit in front.
pub fn zstack<C>(children: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    container(Kind::ZStack, children)
}
impl<C> Stack<C> {
    pub fn direction(mut self, value: impl Into<Responsive<Direction>>) -> Self {
        self.0.node.responsive.direction = Some(value.into());
        self
    }
}
macro_rules! container_modifiers {
    ($target:ident) => {
        container_modifiers!($target, []);
    };
    ($target:ident, [$($generic:ident),*]) => {
        impl<C $(, $generic)*> $target<C $(, $generic)*> {
            /// The page's title in its `navigation_stack` bar.
            pub fn navigation_title(mut self, title: impl Into<String>) -> Self {
                self.0 = self.0.navigation_title(title);
                self
            }
            /// Show the page's title large above it, as iOS top-level pages do.
            pub fn large_title(mut self, large: bool) -> Self {
                self.0 = self.0.large_title(large);
                self
            }
            /// A trailing button in the page's navigation bar.
            pub fn bar_button(mut self, label: impl Into<String>, on_click: impl FnMut(&mut C) + 'static) -> Self {
                self.0 = self.0.bar_button(label, on_click);
                self
            }
            /// Receive native file drops without changing the container layout.
            /// Drops over descendants route to this nearest registered ancestor.
            pub fn on_files_dropped(mut self, f: impl FnMut(&mut C, Vec<std::path::PathBuf>) + 'static) -> Self {
                self.0.callback = Some(Callback::Files(Box::new(f)));
                self
            }
            /// Make a rich container an activation target; descendants that are
            /// independently interactive take precedence. Supply an accessible label.
            pub fn on_click_with(mut self, mut f: impl FnMut(&mut C, PointerActivation) + 'static) -> Self {
                self.0.input_activation = Some(Box::new(move |c, event, _| f(c, event)));
                self
            }
            /// Rising-edge focus request for a stable keyed interactive row.
            /// Unchanged true never steals focus back after normal Tab traversal.
            pub fn focus_when(mut self, value: bool) -> Self {
                self.0.node.input_focus = value;
                self
            }
            /// Opt-in focused-control key handling, separate from editor keys.
            /// Return false without mutation to retain legacy/default behavior.
            pub fn on_input_key(mut self, f: impl FnMut(&mut C, InputKeyEvent) -> bool + 'static) -> Self {
                self.0.input_key = Some(Box::new(f));
                self
            }
            /// Selectable containers: called with the selected text when the
            /// selection changes (empty when it is cleared).
            pub fn on_select_text(mut self, f: impl FnMut(&mut C, String) + 'static) -> Self {
                self.0.select_text = Some(Box::new(f));
                self
            }
            /// Called with the container's laid-out width in logical points
            /// (whole points) after layout, whenever it changes: for content
            /// that adapts to the room it gets, such as a drawing scaled to
            /// fit. The host recomposes once after such a report.
            pub fn on_width(mut self, f: impl FnMut(&mut C, f32) + 'static) -> Self {
                self.0.width = Some(Box::new(f));
                self
            }
            /// Like [`on_width`](Self::on_width), for the laid-out height: for
            /// content sized to the room a flexible parent gives it.
            pub fn on_height(mut self, f: impl FnMut(&mut C, f32) + 'static) -> Self {
                self.0.height = Some(Box::new(f));
                self
            }
            /// Called with true when the pointer enters the container's bounds
            /// and false when it leaves them (or the window). Descendants
            /// count as inside, so a panel and its controls form one region:
            /// for surfaces that stay open while the pointer is over them.
            /// Reports follow pointer motion; a region that appears under a
            /// still pointer reports on the next move.
            pub fn on_hover(mut self, f: impl FnMut(&mut C, bool) + 'static) -> Self {
                self.0.hover = Some(Box::new(f));
                self
            }
            /// Called once on a grip press, before its first `on_drag` offset.
            /// Use this to record resize anchors; a later zero offset means
            /// the pointer returned to the origin, not that a new drag began.
            pub fn on_drag_start(mut self, f: impl FnMut(&mut C) + 'static) -> Self {
                self.0.drag_start = Some(Box::new(f)); self
            }
            /// Called once on a grip press with where it landed inside this
            /// container, in logical points, before the first `on_drag`: for
            /// drawing and placing things where the pointer went down.
            pub fn on_drag_from(mut self, f: impl FnMut(&mut C, [f32; 2]) + 'static) -> Self {
                self.0.drag_from = Some(Box::new(f)); self
            }
            /// Called once when the drag that began on this container ends.
            pub fn on_drag_end(mut self, f: impl FnMut(&mut C) + 'static) -> Self {
                self.0.drag_end = Some(Box::new(f)); self
            }
            /// A drag grip: called with `[0, 0]` when the pointer is pressed on
            /// this container (not on a control inside it), then with its offset
            /// from the press, in logical points, as it moves. Use
            /// `on_drag_start` to record a resize anchor once: returning to
            /// `[0, 0]` during movement is not a new press. Ends on release.
            pub fn on_drag(mut self, f: impl FnMut(&mut C, [f32; 2]) + 'static) -> Self {
                self.0.drag = Some(Box::new(f));
                self
            }
            /// Called with true when keyboard focus moves onto the container
            /// or one of its descendants, and false when it moves elsewhere:
            /// for a surface that stays open while it is being used from the
            /// keyboard.
            pub fn on_focus_within(mut self, f: impl FnMut(&mut C, bool) + 'static) -> Self {
                self.0.focus_within = Some(Box::new(f));
                self
            }
            /// Called for an Escape that no editor, menu or dialog used, while
            /// the container is shown. The last such container in the
            /// document (the topmost) gets it: for dismissing a non-modal
            /// floating surface.
            /// Application keys: called with a key press nothing else used
            /// while the container is shown — no text editor has focus, no
            /// menu or dialog is open, and no application command or focused
            /// control took it. The nearest such container around the
            /// focused control hears it first, else the last one in the
            /// document (the topmost). Return true when you used the key;
            /// false leaves it to the window (arrow scrolling, Enter on a
            /// focused button). For canvases and editors: Delete, arrow
            /// nudges, single-letter tools and Cmd/Ctrl+Z, C, V or X when no
            /// text field is being edited. Tab and Escape never arrive (see
            /// `on_escape`); Cmd/Ctrl+C with text selected and Cmd/Ctrl+A
            /// over selectable text still copy and select that text.
            pub fn on_key_press(mut self, f: impl FnMut(&mut C, KeyPress) -> bool + 'static) -> Self {
                self.0.key_press = Some(Box::new(f));
                self
            }
            /// Make the container a pointer surface that does its own hit
            /// testing, like a drawing canvas. A press on it (not on a
            /// control inside) arrives with its modifiers and click count;
            /// the pointer is then captured, so drags arrive with the offset
            /// and the modifiers held now, and the release arrives wherever
            /// it happens. With no button held, moves over the surface
            /// arrive as `Hover` (then `Leave`), and a scroll wheel,
            /// two-finger scroll or trackpad pinch over it arrives as
            /// `Wheel` or `Pinch` instead of scrolling what is under it.
            /// Positions are logical points inside the surface. Works with
            /// `on_drag` on the same container, which still gets its calls.
            pub fn on_pointer(mut self, f: impl FnMut(&mut C, Pointer) + 'static) -> Self {
                self.0.pointer = Some(Box::new(f));
                self
            }
            /// Pull to refresh, on a scroll container: pulling the content down
            /// past its top and letting go runs `f` once. On iOS this is the
            /// system's pull-to-refresh control on the platform scroll view;
            /// other hosts don't offer the gesture yet, so keep another way to
            /// refresh there (a button or a key). Pair it with `refreshing`.
            pub fn on_refresh(mut self, f: impl FnMut(&mut C) + 'static) -> Self {
                self.0.refresh = Some(Box::new(f));
                self
            }
            /// While `true`, the host keeps its refresh spinner showing (the work
            /// a pull started is under way); `false` ends it. If `on_refresh`
            /// finishes at once, leave this `false` and the spinner closes.
            pub fn refreshing(mut self, value: bool) -> Self {
                self.0.node.ext.refreshing = value;
                self
            }
            pub fn on_escape(mut self, f: impl FnMut(&mut C) + 'static) -> Self {
                self.0.escape = Some(Box::new(f));
                self
            }
            /// Logical inner spacing. The last setter affecting an edge wins,
            /// replacing that edge's entire responsive rule set, not merging it.
            pub fn padding(
                mut self,
                value: impl Into<Responsive<f32>>,
                edge: impl Into<Edges>,
            ) -> Self {
                let value = value.into();
                let mask = edge.into().0;
                for edge in (0..4).filter(|i| mask & (1 << i) != 0) {
                    self.0.node.responsive.padding[edge] = Some(value.clone());
                }
                self
            }
            /// Inter-child spacing on the resolved main axis. ZStack ignores gaps.
            pub fn gap(mut self, value: impl Into<Responsive<f32>>, axis: impl Into<Axes>) -> Self {
                let value = value.into();
                let mask = axis.into().0;
                for axis in (0..2).filter(|i| mask & (1 << i) != 0) {
                    self.0.node.responsive.gap[axis] = Some(value.clone());
                }
                self
            }
            /// Opt-in overflow scrolling. Auto enables each axis only if needed.
            pub fn scroll(mut self, mode: Scroll) -> Self {
                self.0.node.surface.scroll = Some(mode);
                self
            }
            /// Keep a vertical scroll view at its end while the reader is there,
            /// as chat transcripts and logs do. Scrolling up releases it;
            /// returning to the end re-engages it. New views start at the end.
            pub fn anchor_end(mut self, value: bool) -> Self {
                self.0.node.surface.anchor_end = value;
                self
            }
            /// With `anchor_end`: called with true when the reader scrolls up
            /// away from the end, and false when they're back at it. Show a
            /// "Jump to latest" button while it's true.
            pub fn on_away_from_end(mut self, f: impl FnMut(&mut C, bool) + 'static) -> Self {
                self.0.end_away = Some(Box::new(f));
                self
            }
            /// With `anchor_end`: go back to the end, and follow it again,
            /// whenever `request` changes (an initial 0 does nothing).
            pub fn scroll_to_end(mut self, request: u32) -> Self {
                self.0.node.ext.scroll_end_request = request;
                self
            }
            /// Hide/show position indicators without changing overflow or input.
            pub fn scrollbars(mut self, policy: Scrollbars) -> Self {
                self.0.node.surface.scrollbars = policy;
                self
            }
            /// A draggable window region; interactive controls, including disabled controls, take precedence.
            pub fn drag_region(mut self, value: bool) -> Self {
                self.0.node.effects.drag_region = value;
                self
            }
            /// Place content in both axes; for ZStack, place each layer independently.
            pub fn flow(mut self, value: Flow) -> Self {
                self.0.node.flow = Some(value);
                self
            }
            pub fn align(mut self, value: Align) -> Self {
                self.0.node.align = value;
                self
            }
            /// Distribute free main-axis space (`justify-content`).
            pub fn justify(mut self, value: Justify) -> Self {
                self.0.node.ext.justify = Some(value);
                self
            }
            /// Rows only: break onto new lines instead of shrinking children.
            /// The cross-axis gap separates lines.
            pub fn wrap(mut self, value: bool) -> Self {
                self.0.node.ext.wrap = value;
                self
            }
            /// Scroll views: bring the element with `key` to the top whenever
            /// `request` changes (bump it from a callback to scroll again; an
            /// initial 0 does nothing). The reader can scroll freely afterwards.
            pub fn scroll_to(mut self, key: impl Into<String>, request: u32) -> Self {
                self.0.node.ext.scroll_to = Some((key.into(), request));
                self
            }
            /// Grid containers: a fixed number of equal columns.
            pub fn columns(mut self, count: u16) -> Self {
                self.0.node.ext.grid = Some(GridColumns::Count(count));
                self
            }
            /// Grid containers: as many equal columns as fit at this width.
            pub fn min_column_width(mut self, width: f32) -> Self {
                self.0.node.ext.grid = Some(GridColumns::MinWidth(width));
                self
            }
        }
    };
}
container_modifiers!(Container);
container_modifiers!(Stack);
/// Compose heterogeneous Rust builders into a vertical layout.
#[macro_export]
macro_rules! column { ($($child:expr),* $(,)?) => { $crate::ui::column(vec![$($crate::ui::Element::from($child)),*]) }; }
/// Compose heterogeneous Rust builders into a horizontal layout.
#[macro_export]
macro_rules! row { ($($child:expr),* $(,)?) => { $crate::ui::row(vec![$($crate::ui::Element::from($child)),*]) }; }
/// Compose heterogeneous Rust builders into a padded surface/vertical layout.
#[macro_export]
macro_rules! panel { ($($child:expr),* $(,)?) => { $crate::ui::panel(vec![$($crate::ui::Element::from($child)),*]) }; }
pub use crate::{column, panel, row};
/// SwiftUI-familiar alias for [`column!`].
#[macro_export]
macro_rules! vstack { ($($child:expr),* $(,)?) => { $crate::column![$($child),*] }; }
/// SwiftUI-familiar alias for [`row!`].
#[macro_export]
macro_rules! hstack { ($($child:expr),* $(,)?) => { $crate::row![$($child),*] }; }
/// Compose heterogeneous children into an adaptive horizontal/vertical stack.
#[macro_export]
macro_rules! stack { ($($child:expr),* $(,)?) => { $crate::ui::stack(vec![$($crate::ui::Element::from($child)),*]) }; }
/// Compose overlapping layers; declaration order is back to front.
#[macro_export]
macro_rules! zstack { ($($child:expr),* $(,)?) => { $crate::ui::zstack(vec![$($crate::ui::Element::from($child)),*]) }; }
/// Compose heterogeneous children into a grid.
#[macro_export]
macro_rules! grid { ($($child:expr),* $(,)?) => { $crate::ui::grid(vec![$($crate::ui::Element::from($child)),*]) }; }
pub use crate::{grid, hstack, stack, vstack, zstack};
modifiers!(SelectableList, [T], [0.node], [0.auto_id]);
container_modifiers!(SelectableList, [T]);
modifiers!(ButtonBar, [0.node], [0.auto_id]);
modifiers!(Toolbar, [0.node], [0.auto_id]);
modifiers!(SelectionControl, [T], [0.node], [0.auto_id]);
modifiers!(Tabs, [T], [0.node], [0.auto_id]);
modifiers!(TextInput, [0.node], [0.auto_id]);
modifiers!(Slider, [0.node], [0.auto_id]);
modifiers!(Select, [T], [0.node], [0.auto_id]);
modifiers!(Dialog, [0.node], [0.auto_id]);
modifiers!(Menu, [T], [0.node], [0.auto_id]);
modifiers!(ContextMenu, [T], [0.node], [0.auto_id]);
modifiers!(Popover, [0.node], [0.auto_id]);
modifiers!(Tooltip, [0.node], [0.auto_id]);
modifiers!(VirtualList, [T, F], [0.node], [0.auto_id]);
modifiers!(LazyList, [F], [0.node], [0.auto_id]);
modifiers!(Table, [T, K], [0.node], [0.auto_id]);
modifiers!(TreeView, [T], [0.node], [0.auto_id]);
modifiers!(CodeView, [0.node], [0.auto_id]);
modifiers!(Progress, [0.node], [0.auto_id]);
modifiers!(SplitPane, [0.node], [0.auto_id]);
wrapper_spacing_methods!(Dialog);
wrapper_spacing_methods!(Popover);
wrapper_spacing_methods!(Tooltip);
container_modifiers!(ButtonBar);
container_modifiers!(Toolbar);
modifiers!(Navigation, [T], [0.node], [0.auto_id]);
modifiers!(Link, [0.node], [0.auto_id]);
modifiers!(NavigationLink, [T], [0.node], [0.auto_id]);
modifiers!(NavigationSplitView, [0.node], [0.auto_id]);
container_modifiers!(Navigation, [T]);

container_modifiers!(SelectionControl, [T]);
container_modifiers!(Tabs, [T]);
#[macro_export]
macro_rules! button_bar { ($($child:expr),* $(,)?) => { $crate::ui::button_bar(vec![$($crate::ui::Element::from($child)),*]) }; }
#[macro_export]
macro_rules! toolbar { ($($child:expr),* $(,)?) => { $crate::ui::toolbar(vec![$($crate::ui::Element::from($child)),*]) }; }
#[macro_export]
macro_rules! tab_bar { ($($item:expr),* $(,)?) => { $crate::ui::tab_bar(vec![$($item),*]) }; }
#[macro_export]
macro_rules! tabs { ($($item:expr),* $(,)?) => { $crate::ui::tabs(vec![$($item),*]) }; }
pub use crate::{button_bar, tab_bar, tabs, toolbar};
/// Import component functions, types and layout macros together.
mod text_motion;
pub use text_motion::{live_text, morphing_text, rolling_number, shimmer_text, typing_text};
pub mod prelude {
    pub use super::jump_to_latest;
    pub use super::{
        accordion, alert, avatar, avatar_group, bar_chart, bottom_sheet, breadcrumb, carousel,
        collapsible, command, command_palette, drawer, empty_state, fab, gauge, hover_card,
        image_view, kbd, knob, line_chart, pagination, skeleton, skeleton_text, sparkline, stat,
        steps, timeline, toaster, video_player, CommandPaletteState, DrawerSide, Presence,
        Severity, TimelineItem, Toast, ToastPosition,
    };
    pub use super::{action_dock, dock_action, dock_search, ActionDock, DockAction, DockSearch};
    pub use super::{action_sheet, alert_dialog, prompt_action, Prompt, PromptAction};
    pub use super::{activity_pill, work_card, ActivityPill, WorkCard, WorkState};
    pub use super::{
        allocation_bar, flow_edge, flow_graph, flow_node, key_values, share, status_dot,
        AllocationBar, EdgeState, FlowEdge, FlowGraph, FlowNode, NodeState, Share,
    };
    pub use super::{
        area_chart, candlestick_chart, donut_chart, line_plot, range_chart, stacked_bar_chart,
        timeline_chart, Candle, ValueRange,
    };
    pub use super::{
        badge, button, button_bar, canvas, canvas_frames, canvas_frames_once, canvas_live,
        checkbox, column, context_menu, data_item, dialog, divider, grid, hstack, lazy_list,
        loading, mask_difference, mask_exclude, mask_intersection, mask_union, menu, menu_item,
        menu_separator, menu_submenu, navigation, navigation_item, panel, popover, progress,
        progress_indeterminate, range_slider, responsive, row, segmented_control, select,
        select_item, separator, slider, spacer, speed_dial, spinner, split, stack, tab, tab_bar,
        tab_item, table, table_column, table_row, tabs, text, text_area, text_field, toggle,
        toolbar, tooltip, tree_node, tree_view, virtual_list, vstack, window_controls,
        window_controls_with_style, window_header, zstack, Align, Ambient, Animation, Axes, Axis,
        BackgroundImage, BlendMode, BorderStyle, Breakpoint, ButtonBar, ButtonVariant, Canvas,
        Clip, ColorToken, ContextMenu, ControlSize, Corner, CornerSet, Corners, Cursor, DataItem,
        DialStyle, Dialog, Direction, Easing, Edge, Edges, Element, Flow, FontStyle, Glow,
        Gradient, GridColumns, Image, ImageFit, ImagePosition, Interaction, Justify, LazyList,
        LineCap, LineJoin, MaskMode, Menu, MenuItem, Motion, Navigation, NavigationItem,
        NavigationPlacement, Palette, Popover, Progress, Responsive, Rounding, Scroll, Scrollbars,
        Select, SelectItem, SelectionControl, Shadow, Sides, Slider, SortDirection, SpeedDial,
        SplitHandle, SplitPane, Spring, StrokeStyle, Tab, TabItem, TabPlacement, TabVariant, Table,
        TableColumn, TableRow, Tabs, TextAlign, TextInput, ThemeMode, Tone, Toolbar, Tooltip,
        Transition, TreeNode, TreeView, UiTheme, VectorPath, VirtualList, VisualStyle,
        WindowAction, WindowControlStyle, WindowControlsState,
    };
    pub use super::{
        calendar, date_picker, date_range_picker, time_picker, CalendarDate, DatePickerState,
        DateRange, TimeOfDay,
    };
    pub use super::{code_view, CodeView};
    pub use super::{
        color_picker, combobox, drop_zone, form_field, number_input, otp_input, radio_group,
        rating, tag_input, ComboboxState, Hsl, Hsva, TagInputState,
    };
    pub use super::{composer, Composer};
    pub use super::{
        flow_step, freshness_line, quick_picks, sheet_flow, FlowStep, FreshnessLine, QuickPicks,
        SheetFlow,
    };
    pub use super::{icicle_chart, treemap_chart, HierarchyChart, HierarchyNode};
    pub use super::{icon, svg_icon, Icon, IconElement, IconSet, SvgIcon};
    pub use super::{
        link, navigation_link, navigation_stack, ExternalUrl, Link, NavigationError,
        NavigationHistory, NavigationLink, NavigationSnapshot, NavigationStack, UrlError,
    };
    pub use super::{
        list_row, list_section, swipe_action, ListRow, SwipeAction, SwipeSide, SwipeTone,
    };
    pub use super::{live_text, morphing_text, rolling_number, shimmer_text, typing_text};
    pub use super::{navigation_split_view, NavigationSplitView, SidebarPlace};
    pub use super::{rich_text, span, Span};
    pub use super::{search_field, SearchField};
    pub use super::{
        selectable_list, selectable_row, SelectableList, SelectableRow, SelectionAction,
        SelectionError, SelectionModel, SelectionModifiers, SelectionMove,
    };
    pub use super::{snackbar, Snackbar};
    pub use super::{sunburst_chart, SunburstChart};
    pub use super::{tab_destination, tab_view, TabDestination, TabView};
    pub use super::{BottomSheet, SheetDetent};
    pub use super::{
        InputKey, InputKeyEvent, InputModifiers, InputSource, KeyPress, Pointer, PointerActivation,
        PointerPhase, PressedKey,
    };
    pub use crate::declarative::InputKind;
    pub use crate::motion::{
        Affine2D, DragGesture, DragMotion, Inertia, InertiaPlayer, MotionPose, TextEffect,
        Timeline, TimelinePlayback, TimelinePlayer, Transform2D,
    };
}

/// A touch-sized circular action button; provide a meaningful accessible label.
pub fn fab<C>(symbol: impl Into<String>) -> Button<C> {
    button(symbol)
        .width(56.)
        .height(56.)
        .rounded(Rounding::Full)
        .font_size(24.)
        .variant(ButtonVariant::Primary)
}

/// Alpha union: paint mask coverage together in an isolated group.
/// These compose coverage, not editable boolean vector paths.
pub fn mask_union<C>(masks: impl IntoIterator<Item = Element<C>>) -> Container<C> {
    zstack(masks).isolate(true)
}
pub fn mask_intersection<C>(a: impl Into<Element<C>>, b: impl Into<Element<C>>) -> Container<C> {
    zstack![a.into()].mask(b, MaskMode::Alpha).isolate(true)
}
pub fn mask_difference<C>(a: impl Into<Element<C>>, b: impl Into<Element<C>>) -> Container<C> {
    let b: Element<C> = b.into();
    zstack![a.into(), b.blend_mode(BlendMode::DestinationOut)].isolate(true)
}
pub fn mask_exclude<C>(a: impl Into<Element<C>>, b: impl Into<Element<C>>) -> Container<C> {
    let b: Element<C> = b.into();
    zstack![a.into(), b.blend_mode(BlendMode::Xor)].isolate(true)
}
