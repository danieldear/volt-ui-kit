# Components

Every component is a Rust builder that returns an element. Components are
**controlled**: they show values from your state and report changes through
typed callbacks, so the state stays in one place. Each one has a live page in
the Catalog (`--page <name>`), with its source and API table.

Common rules:

- Interactive components need a `.key(..)` when they appear in dynamic content,
  and every interactive callback must be connected or `build()` fails.
- Selections take typed values (`Clone + PartialEq`): enums, integers or your
  own types, never label strings.
- Choosing the already-selected option does nothing and does not recompose.
- Popups, menus and dialogs are drawn inside the window and keep focus and
  input inside their scope while open.

## Runnable recipes

The Button, Select and Table Catalog Code panels show complete native programs,
not fragments with missing callbacks. They use the same builders as their live
previews. Eight variants are available through the repository's `samples` runner:

```sh
cargo run --locked --features native --example samples -- --list
cargo run --locked --features native --example samples -- button-states
cargo run --locked --features native --example samples -- table-square
cargo run --locked --features native --example samples -- --source select
```

Copy a complete program into `src/main.rs` with a `volt-ui-kit` dependency and
its `native` feature enabled. Use a path dependency for unpublished toolkit
changes. Select accepts `--compare`; Table accepts `--square`. Other Catalog
panels are still excerpts; their callbacks and helpers live in the Catalog.
See [runnable recipes](../examples/README.md#runnable-component-recipes) for all
names and dependency setup. Rounded and square Tables share state in the native
Catalog; each embedded browser preview has independent state.

## Buttons and actions

```rust
use volt_ui_kit::ui::prelude::*;
let actions: Element<()> = hstack![
    button("Save").key("save").variant(ButtonVariant::Primary).on_click(|_: &mut ()| {}),
    button("Preview").key("preview").variant(ButtonVariant::Soft).on_click(|_: &mut ()| {}),
    button("Cancel").key("cancel").variant(ButtonVariant::Ghost).on_click(|_: &mut ()| {}),
    button("Delete").key("delete").variant(ButtonVariant::Danger).size(ControlSize::Small)
        .on_click(|_: &mut ()| {}),
    button("Sort by").key("sort").disclosure(false).label_align(Align::Start)
        .width(140.).on_click(|_: &mut ()| {}),
]
.gap(8., Axis::Horizontal)
.into();
actions.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

- Variants: `Neutral`, `Primary`, `Soft`, `Outline`, `Ghost`, `Danger`.
  Sizes: `Small` (28 px), `Medium` (36 px), `Large` (44 px). Both are theme
  presets; later `.background(..)`, `.color(..)` or `.hover_style(..)` calls win.
- `.disclosure(open)` adds a trailing chevron, as used by select and menu triggers.
- `button_bar![..]` groups actions; `.joined(true)` makes a segmented strip.
  `toolbar![..]` lays out a horizontal application toolbar.

### Floating actions and bottom sheets

`fab(symbol)` is a 56-logical-pixel primary button. Give symbols a readable
`.accessible_label(..)` and a typed `.on_click(..)` callback. `speed_dial`
composes a FAB and up to twelve 44-pixel action buttons. It is controlled and
non-modal: opening it does not trap focus, Escape closes it, and selecting an
action calls `on_open_change(false)` before `on_action`. Its default gap is
8 logical pixels; `.gap(..)` changes it. Supply a nonempty key, label and both
callbacks. Action labels should describe what the application will actually do.

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Default)]
struct App { quick_open: bool, last_action: u8 }
let actions: Element<App> = speed_dial("quick actions", [(0u8, "New note"), (1, "Add pin")])
    .key("quick").open(false).gap(10.)
    .on_open_change(|app: &mut App, open| app.quick_open = open)
    .on_action(|app: &mut App, action| app.last_action = action)
    .into();
actions.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

`bottom_sheet(body)` is a dedicated detented sheet: medium height by default,
28-point top corners, a 640-point maximum width and modal focus containment.
Supply `.open(state)`, `.key(..)` and `.on_dismiss(..)`. Choose heights with
`.detents([SheetDetent::Medium, SheetDetent::Large])`; `.size(points)` is a
single fixed-height detent. `.corner_radius(points)` customizes the drawn
sheet's top corners. Platform-owned sheets may retain system styling.
Use `.on_dismiss_attempt(..)` when closing needs confirmation; Cancel still
calls its own action. The toolkit-drawn sheet is inside the app window.

**Pre-1.0 migration:** the former `Drawer` return type is no longer the sheet
builder. Drawer-specific `.side(..)`, root spacing and
`.header_leading_inset(..)` calls are not preserved on `BottomSheet`. Put
content padding/gaps on the supplied body; use `.title(..)`, `.cancel(..)` and
`.done(..)` for the sheet header, or keep `drawer(body)` when arbitrary side
placement and Drawer styling are required. The old 320-point / 20-point
defaults do not describe the current sheet. These are source-level API
changes, not a promise of unchanged pre-1.0 builder compatibility.

See the live **Motion studio** Catalog page (`--page motion-studio`) for these
actions, card expand/collapse, retained carousel slides and pointer reactions.

### Radial instruments

`gauge(fraction)` is determinate progress (0..=1), not an interactive slider.
`knob(value)` is a rotary slider with the existing `.range(..)`, `.step(..)`,
`.on_change(..)`, disabled state, keyboard and assistive adjustment contracts.
Pointer positions use an angle around the control center; dragging is captured.
The center dead zone leaves the value unchanged. Arrow keys provide precision
without requiring a circular pointer gesture.

```rust
use volt_ui_kit::ui::prelude::*;
let controls: Element<f32> = hstack![
    gauge(0.72).accessible_label("Battery charge")
        .dial_style(DialStyle::new().ticks(13).stroke_width(7.)),
    knob(21.5).key("temperature").range(16.0..=30.0).step(0.5)
        .accessible_label("Temperature, degrees Celsius")
        .on_change(|value: &mut f32, next| *value = next),
].gap(24., Axis::Horizontal).wrap(true).into();
controls.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

`DialStyle` defaults to a 135-degree start, 270-degree clockwise sweep, 5-pixel
stroke and 11 ticks. Configure `.start_angle(..)`, `.sweep(..)`, `.ticks(..)` or
`.stroke_width(..)`. Invalid/nonfinite values fail at build; ticks are bounded
to 64. Styles on indeterminate progress are rejected. Dimensions and strokes
are logical units and use the normal software/GPU antialiasing path.

The **Instruments** page (`--page instruments`) uses simulated values. These
portable controls do not imply an embedded OS port, hard-real-time scheduling,
hardware access or certified CarPlay/automotive integration.

## Rich text

`rich_text` lays out one paragraph made of differently styled runs. It wraps,
aligns and truncates as a single text and takes every text modifier:

```rust
use volt_ui_kit::ui::prelude::*;
let note: Element<()> = rich_text([
    span("Run "),
    span("cargo test").code(),
    span(" before you "),
    span("push").bold(),
    span(", or CI will fail.").color(ColorToken::Error),
])
.font_size(15.)
.line_height(1.6)
.max_lines(3)
.into();
note.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

- A span can set `.bold()` or `.weight(w)`, `.italic()`, `.family(name)`,
  `.size(scale)`, `.color(c)`, `.background(c)` (a rounded chip),
  `.underline()` and `.strikethrough()`. `.code()` is monospace at 0.88× on a
  subtle background. Unset properties inherit the text's style.
- `.link(target)` makes a run a link: primary colour, pointer cursor and an
  underline on hover. `.on_link(|app, target| ..)` on the text receives the
  target of the link that was clicked. Keyboard focus for links is not
  available yet.
- Colours apply when drawing, so a colour change never reshapes the text.
- Runs keep their styles where lines break; `max_lines` ends with an ellipsis.
- Up to 1,024 spans per text, within the usual 8 KiB of text.

## Navigation and tabs

```rust
use volt_ui_kit::ui::prelude::*;

#[derive(Clone, Copy, Default, PartialEq)]
enum Page { #[default] Overview, Activity }
#[derive(Default)]
struct App { page: Page, count: usize }

fn view(app: &App) -> Element<App> {
    vstack![
        toolbar![
            text("My workspace").font_weight(600),
            spacer(),
            button_bar![
                button("Add").key("add").on_click(|app: &mut App| app.count += 1),
                button("Clear").key("clear").enabled(app.count > 0)
                    .on_click(|app: &mut App| app.count = 0),
            ].joined(true),
        ],
        segmented_control([(Page::Overview, "Overview"), (Page::Activity, "Activity")])
            .key("page-picker")
            .selected(app.page)
            .on_select(|app: &mut App, page| app.page = page),
        tabs![
            tab(Page::Overview, "Overview", text(format!("Count: {}", app.count)))
                .key("overview-tab"),
            tab(Page::Activity, "Activity", text("Only the selected page is mounted"))
                .key("activity-tab"),
        ]
        .key("pages")
        .selected(app.page)
        .placement(TabPlacement::Top)
        .on_select(|app: &mut App, page| app.page = page),
    ]
    .gap(16., Axis::Vertical)
    .into()
}
view(&App::default()).build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

- `segmented_control`, `tab_bar![tab_item(..), ..]` and `tabs![tab(..), ..]`
  select typed values. `tabs` mounts only the selected page; keep page data in
  your state. Item `.enabled(false)` disables one option.
- Tabs draw as text over a hairline, with the selected tab underlined in the
  primary colour. `.variant(TabVariant::Contained)` draws a raised chip in a
  quiet track instead. Segmented controls keep their joined look.
- `navigation([navigation_item(value, "Label"), ..])` is an app-level
  destination list with `NavigationPlacement::Sidebar`, `Rail` or `Bottom`,
  drawn like the Catalog's sidebar. Item `.section("Title")` groups
  consecutive items under a sidebar heading; `.badge("New")` adds a trailing
  badge. `.selected(None)` highlights nothing.
- `navigation_split_view(|place| sidebar, detail)` is the Catalog's app shell,
  like SwiftUI's `NavigationSplitView`: the sidebar beside a detail column with
  a draggable `.toolbar(..)`, room for the macOS window controls, and an
  optional resizable divider (`.on_sidebar_resize`). The sidebar closure runs
  once for its column and once for the drawer that replaces it below `Lg`;
  build its keys with `place.key("nav")` so the two stay distinct. Wire
  `.drawer_open(..)` and `.on_drawer_change(..)` to app state for the menu
  button and drawer; `.material(true)` floats the detail over a translucent
  window. It is optional: compose your own shell from stacks when you need to.
- With an option focused, arrow keys and Home/End move the selection.

## Typed navigation and web links

`navigation` still controls destination selection; routing is optional. For
Back/Forward navigation, keep `NavigationHistory<Route>` in your app state.
`navigation_link` passes a typed destination to your callback, and
`navigation_stack` composes only the current route.

```rust
use volt_ui_kit::ui::prelude::*;

#[derive(Clone, PartialEq)]
enum Route { Home, Activity }
struct App { history: NavigationHistory<Route> }

fn view(app: &App) -> Element<App> {
    vstack![
        navigation_link("Activity", Route::Activity).key("activity")
            .on_navigate(|app: &mut App, route| { app.history.push(route); }),
        button("Back").key("back").enabled(app.history.can_go_back())
            .on_click(|app: &mut App| { app.history.back(); }),
        navigation_stack(&app.history, |route| match route {
            Route::Home => text("Home").key("home-page").into(),
            Route::Activity => text("Activity").key("activity-page").into(),
        }).key("current-page"),
    ].into()
}
let mut history = NavigationHistory::new(Route::Home);
history.push(Route::Activity);
let checkpoint = history.snapshot();
assert!(history.back());
history.restore(checkpoint).unwrap();
assert!(matches!(history.current(), Route::Activity));
```

History defaults to 128 entries; `with_capacity(root, 1..=1024)` customizes the
bound. Pushing the current route does nothing, including preserving Forward.
Pushing after Back discards the forward branch; overflow removes the oldest
entry. `replace(route)` changes only the current entry; `reset(root)` clears
history. `NavigationSnapshot` supports Serde; `restore` validates its length and
index before changing anything. Bound serialized input before deserializing.
Keyed scroll views keep their position when their page is left and get it
back when the page returns (up to 64 pages). Persistent page models, focus
restoration, route decoding and OS deep-link registration are **application
responsibilities**, not automatic behavior. Use route-specific keys for
independent page controls.

### Navigation bars

A page describes its own bar; the stack draws it above the page, or on iOS
hands it to UIKit's navigation bar with its back button and swipe.

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Clone, Copy, PartialEq)]
enum Route { Home, Detail }
struct App { history: NavigationHistory<Route>, editing: bool }
fn view(app: &App) -> Element<App> {
    navigation_stack(&app.history, |route| match route {
        Route::Home => vstack![navigation_link("Open", Route::Detail).key("open")
                .on_navigate(|app: &mut App, r| { app.history.push(r); })]
            .navigation_title("Inbox")
            .large_title(true)
            .into(),
        Route::Detail => vstack![text("Details")]
            .navigation_title("Message")
            .bar_button(if app.editing { "Done" } else { "Edit" },
                |app: &mut App| app.editing = !app.editing)
            .into(),
    })
    .key("mail")
    .on_back(|app: &mut App| { app.history.back(); })
    .into()
}
let app = App { history: NavigationHistory::new(Route::Home), editing: false };
view(&app).build().unwrap();
```

- `navigation_title`, `large_title` and `bar_button` work on any container or
  element a route returns. Bar controls are keyed `{stack}-back` and
  `{stack}-bar-{n}`.
- The Back control appears while the history can go back and `on_back` is
  set. Without a title or buttons, the stack draws no bar.

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Default)]
struct App { destination: Option<ExternalUrl> }
let ui: Element<App> = link("Read the guide ↗", "https://example.com/guide")
    .key("guide")
    .on_open(|app: &mut App, url| app.destination = Some(url))
    .into();
ui.build().unwrap(); // Does not open a browser or perform I/O.
```

Standalone links require a nonempty label, stable key and callback. They support
shared style modifiers, theme colors, hover/press/focus feedback, Tab/Shift-Tab
and Enter activation, plus `.enabled(false)`. Native AccessKit exposes a Link
role and the external URL. Custom hosts can read `Runtime::accessibility_links()`
alongside `accessibility_nodes()`; the legacy `AccessNode`/`AccessRole` shapes are
unchanged. A `None` URL denotes an internal navigation link. Removed, disabled
or out-of-modal-scope links cannot activate through the runtime.

`ExternalUrl::parse` accepts absolute ASCII HTTP(S) URLs up to 4096 bytes. It
rejects credentials, malformed ports/escapes, whitespace/control characters and
executable/local-file/custom schemes. Encode Unicode domains/paths first.
Validation does not imply that a website is trustworthy. Inline `span(..).link(..)`
remains a separate rich-text callback API; standalone-link keyboard behavior does
not make individual inline spans focusable. See [browser dispatch](app-services.md#opening-web-links)
for explicit native opening. Try both workflows on the Catalog's Navigation page.

## Motion and effects

See [animation and transitions](styling-and-themes.md#animation-and-transitions)
for finite springs, staggered entrances, replay revisions, interaction feedback
and reduced-motion behavior. Interactive 2D transforms, keyed/shared geometry,
bounded drag momentum, timeline playback and animated text are covered there too. Try the Catalog’s **Effects & motion** page.

## Customizing component spacing

Constructor sizes are defaults, not fixed design requirements. Keep the defaults
for a consistent starting point, or override the part you actually need. Values
are logical pixels; explicit `0.` works, edge/axis arrays are supported, and the
last setter affecting an edge or axis wins. Padding is **inside** a component;
gap separates its immediate children, not every nested label or icon.

| Component | API / target | Unchanged default |
|---|---|---|
| Button bars, toolbars, navigation | `.gap(value, Axis::Horizontal)` / `.padding(value, edges)` | Existing constructor spacing |
| `tab_bar` | `.gap(value, Axis::Horizontal)` between options | 2; joined controls use a 1px seam unless overridden |
| `tabs` | `.tab_gap(value)` / `.tab_padding(value, edges)` inside the strip; `.gap(value, axis)` between strip and page | Line/contained strip gap 2; contained padding 3; strip-to-page 12 |
| Menus / context menus | `.popup_padding(..)`, `.item_gap(..)`, `.item_height(..)`, `.popup_max_height(..)` | 6 / 2 / 34 / 480 |
| Dialog, popover, tooltip | `.padding(value, edges)` / `.gap(value, axes)` on content card, never backdrop | Existing card defaults |
| Radio group, number input, tags, color picker, rating, form field, drop zone | `.padding(value, edges)` / `.gap(value, axes)` on composite content | Existing constructor defaults |
| Collapsible, accordion, drawer, command palette | `.padding(value, edges)` / `.gap(value, axes)` on section/card | Existing constructor defaults |
| Toaster | `.gap(value, Axis::Vertical)` between toast cards; `.padding(value, edges)` for window inset | 8 between cards / 16 window inset |
| OTP | `.digit_gap(value)` between code boxes (also resizes backing input) | 8 |
| Combobox | `.option_gap(value)` between popup results | 2 |
| Table | `.row_height(..)`, `.header_height(..)`, `.cell_padding(..)` (horizontal); fixed `.padding(..)` / `.gap(..)` on panel | 44 / 40 / 12; existing panel spacing |
| Tree | `.row_height(..)`, `.indent_width(..)`; fixed `.padding(..)` / `.gap(..)` on panel | 36 / 18; existing panel spacing |

```rust
use volt_ui_kit::ui::prelude::*;
let picker: Element<()> = tab_bar![tab_item(0, "Space"), tab_item(1, "Duplicates")]
    .key("picker").selected(0).on_select(|_: &mut (), _| {})
    .gap(responsive(2.).at(Breakpoint::Md, 8.), Axis::Horizontal)
    .padding(4., [Edge::Top, Edge::Bottom])
    .into();
picker.build()?;
let pages: Element<()> = tabs![
    tab(0, "Overview", text("Overview")),
    tab(1, "Details", text("Details")),
].key("pages").selected(0).on_select(|_: &mut (), _| {})
 .tab_gap(6.).tab_padding(4., Edge::Horizontal)
 .gap(16., Axis::Vertical).into();
pages.build()?;
let actions: Element<()> = menu("Actions", [menu_item(0, "Open"), menu_item(1, "Copy path")])
    .key("actions").open(false)
    .on_open_change(|_: &mut (), _| {}).on_action(|_: &mut (), _| {})
    .popup_padding(8.).item_gap(4.).item_height(38.)
    .popup_max_height(320.).popup_background(ColorToken::Base100).into();
actions.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

Stack-style spacing and tab strip overrides accept responsive values. Table/tree
panel spacing and density, popup geometry, OTP and combobox result gaps are fixed
logical values: use a responsive containing stack for their outer placement.
Table `.gap(..)` also separates its divider children; use `.row_height(..)` for
ordinary table density. A drawer/command-palette override targets the card, not
its modal backdrop. Intrinsic glyph dimensions and hit-target geometry are not
silently changed by a content gap.

Non-finite, negative and out-of-range values fail `build()`. Popup item height
must be 24–512, popup maximum height 24–8192, table/header height 24–512, tree row
height 28–512; the viewport can shrink a popup further, with overflow scrolling.
Zero spacing does not change callbacks, selection, keyboard behavior or defaults
of controls which do not opt in.

## Fields, value controls and dialogs

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Clone, Copy, Default, PartialEq)]
enum Order { #[default] Recent, Name }
#[derive(Default)]
struct App { draft: String, notes: String, level: f32, order: Order, picker: bool, review: bool }
fn view(app: &App) -> Element<App> {
    zstack![
        vstack![
            text_field(&app.draft).key("draft").placeholder("Draft title")
                .on_change(|app: &mut App, text| app.draft = text)
                .on_submit(|app: &mut App| app.review = true),
            text_area(&app.notes).key("notes").height(120.).soft_wrap(true)
                .on_change(|app: &mut App, text| app.notes = text),
            slider(app.level).key("level").range(0.0..=100.0).step(5.)
                .on_change(|app: &mut App, value| app.level = value),
            select([
                select_item(Order::Recent, "Recent").key("recent"),
                select_item(Order::Name, "Name").key("name"),
            ]).key("sort").selected(app.order).open(app.picker)
                .on_open_change(|app: &mut App, open| app.picker = open)
                .on_select(|app: &mut App, value| app.order = value),
            button("Review").key("review").on_click(|app: &mut App| app.review = true),
        ].gap(12., Axis::Vertical).padding(20., Edge::All),
        dialog(vstack![
            text(format!("Review: {}", app.draft)),
            button("Done").key("done").on_click(|app: &mut App| app.review = false),
        ].gap(12., Axis::Vertical))
            .key("review-dialog").title("Review draft").open(app.review)
            .on_dismiss(|app: &mut App| app.review = false),
    ].into()
}
view(&App::default()).build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

**Text fields and areas** support selection, clipboard, undo/redo (64 steps),
IME composition and `.password(true)` masking. Enter calls `on_submit` in a
single-line field; Cmd/Ctrl+Enter submits a text area. `.soft_wrap(true)` wraps
long lines without changing the stored text. `.read_only(true)` allows a field
without `on_change`. `.leading_icon(Icon::Search)` and `.trailing_action(..)`
add adornments. Each editor holds up to 8 KiB of plain text: it is not a rich
text or code editor.

**Sliders** take a finite range and step and respond to dragging and the arrow,
Page and Home/End keys. `range_slider(lo, hi)` has two thumbs that cannot cross.

**Select** shows 1–128 typed options in a popup that flips above its trigger
near the window edge and scrolls long lists. `combobox` adds type-to-filter;
with `.max_results(n)` it lists up to 128 matches (scrolling past nine), so it
can stand in for a select you type into. It takes `.surface(..)`,
`.height(..)` and `.font_size(..)` like a select.

**Dialogs** are modal inside the window: they trap Tab, restore focus on close,
and dismiss with Escape or a backdrop click unless you disable either. Place the
dialog after the content it covers in a root `zstack!`.

## Forms

| Builder | Notes |
| --- | --- |
| `radio_group([(value, "Label")])` | `.selected(..)`, `.on_select(..)`, descriptions, horizontal layout |
| `number_input(v)` | `.range(0., 10.)`, `.step(1.)`, `.decimals(1)`, `.suffix(" kg")` |
| `combobox(items, &state)` | Type to filter, Enter picks the best match; `.max_results(n)`, `.surface(..)`, `.height(..)`, `.font_size(..)` |
| `tag_input(&tags, &state)` | Enter adds a tag, × removes one |
| `color_picker("#3B82F6")` | Swatches, hue/saturation/lightness sliders and a hex field |
| `otp_input(code, 6)` | One-time codes; `.on_complete(..)` |
| `rating(n)` | `.max(5)`; read-only without `on_change` |
| `form_field("Email", control)` | Label, `.description(..)`, `.error(..)`, `.required(true)` |
| `drop_zone()` | Native file drag and drop; `.accept(["png"])`, `.on_drop(..)` |

Dates use `CalendarDate` (no date crate needed): `calendar`, `date_picker`,
`date_range_picker` and `time_picker`.

## Menus and overlays

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Default)]
struct App { menu_open: bool, inspector_open: bool, last_action: u8 }
fn view(app: &App) -> Element<App> {
    vstack![
        menu("Actions", [menu_item(1u8, "Save"), menu_separator(),
             menu_item(2, "Delete").danger(true), menu_item(3, "Later").enabled(false)])
            .key("actions").open(app.menu_open)
            .on_open_change(|app: &mut App, open| app.menu_open = open)
            .on_action(|app: &mut App, action| app.last_action = action),
        tooltip("Inspect this workspace",
            button("Inspector").key("inspect")
                .on_click(|app: &mut App| app.inspector_open = true))
            .key("inspect-help"),
        popover(text("A controlled, anchored card"))
            .key("inspector").anchor("inspect").open(app.inspector_open)
            .on_dismiss(|app: &mut App| app.inspector_open = false),
    ].gap(12., Axis::Vertical).into()
}
view(&App::default()).build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

- **Menus** support separators, disabled and danger items, check and radio
  items, shortcut hints and `menu_submenu` (which opens in place with a back row).
  Arrow keys skip disabled items; Enter commits; Escape or an outside click closes.
- **Context menus**: `context_menu(target, items)` opens on right-click at the
  pointer. Store the point from `.on_context_open(|app, point| ..)`.
- **Tooltips** appear immediately on hover or keyboard focus, need no state and
  never block input.
- **Popovers** and `hover_card` anchor to another element by key.
- `drawer`, `accordion`, `collapsible`, `toaster` and `command_palette`
  complete the set. Toasts are dismissed by your state; there is no timer.

These are drawn by the kit inside the window, not OS menus. For the macOS menu
bar, see [Application services](app-services.md#menus-and-tray).

## Large lists

```rust
use volt_ui_kit::ui::prelude::*;
struct App { window: std::ops::Range<usize>, selected: Option<usize> }
fn view(app: &App) -> Element<App> {
    virtual_list(10_000, 32., |index|
        data_item(index, format!("Record {index:05}")).key(format!("record-{index}")))
        .key("records").height(300.).window(app.window.clone()).overscan(2)
        .selected(app.selected)
        .on_window_change(|app: &mut App, window| app.window = window)
        .on_select(|app: &mut App, id| app.selected = Some(id))
        .into()
}
view(&App { window: 0..12, selected: None }).build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

Only the rows in the current window (at most 96) are built, so a model of any
size stays within the element budget. Rows have a fixed height of 8–512 px.
Scrolling reports a new window through `on_window_change`; store it and the
next `view` builds those rows.

## Tables, trees and split panes

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Default)]
struct App { selected: Option<usize>, expanded: Vec<usize>, ratio: f32 }
let table = table([table_column(0usize, "Name"), table_column(1, "Status")], [
    table_row(1usize, ["Beta", "Ready"]).key("beta"),
    table_row(2, ["Alpha", "Review"]).key("alpha"),
]).key("projects").sort(0, SortDirection::Ascending).selected(None)
    .on_sort(|_: &mut App, _column, _direction| {})
    .on_select(|app: &mut App, id| app.selected = Some(id));
let tree = tree_view([
    tree_node(1usize, "Workspace").key("workspace").children([
        tree_node(2, "main.rs").key("source-main")]),
]).key("sources").expanded([1]).selected(None)
    .on_select(|app: &mut App, id| app.selected = Some(id))
    .on_expand(|app: &mut App, id, open| {
        app.expanded.retain(|value| *value != id);
        if open { app.expanded.push(id); }
    });
let ui: Element<App> = split(table, tree).key("workspace-split")
    .ratio(0.55).min_first(160.).min_second(120.)
    .on_resize(|app: &mut App, ratio| app.ratio = ratio).into();
ui.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

- **Tables** sort rows by the displayed text, or by `.sort_by(..)` for numbers
  and your own orderings. Columns can `.align(Align::End)` for amounts. A table
  with a fixed size scrolls in both directions. Tables are not virtualized.
- **Trees** mount only expanded branches; selection and expansion are separate.
- **Split panes** have a draggable divider (arrow keys work too). Use `.ratio`
  or pixel sizing, minimum sizes for each side, and `.handle_style(..)` for a
  divider that appears only on hover.

## Progress and loading

```rust
use volt_ui_kit::ui::prelude::*;
let ui: Element<String> = vstack![
    progress(0.42).width(280.).accent_color(ColorToken::Success),
    progress_indeterminate().width(280.).period_ms(1200),
    loading("Loading records"),
].gap(16., Axis::Vertical).into();
ui.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

Indeterminate bars and spinners animate only while visible and stop under
reduced motion. Remove them when the work is done.

## Display

`avatar`, `avatar_group`, `alert`, `skeleton`, `kbd`, `breadcrumb`,
`pagination`, `steps`, `timeline`, `empty_state`, `stat`, `carousel` and
`image_view` (an image with a fallback).

## Video

`video_player` is an experimental video-only embed: YouTube's official embedded player for
YouTube links (its terms require that player), or a direct MP4, WebM or HLS
URL. Volt draws the slot, its poster and an "Open video" link. A host with a
web-view backend covers the slot with a platform web view.

```rust
use volt_ui_kit::declarative::embed::VideoSource;
use volt_ui_kit::ui::prelude::*;
struct App { opened: Option<String> }
let source = VideoSource::parse("https://www.youtube.com/watch?v=aqz-KE-bpKQ").unwrap();
let story: Element<App> = vstack![
    text("Markets close higher").font_size(20.),
    video_player(source)
        .key("story-video")
        .title("Market wrap")
        .on_open(|app: &mut App, url| app.opened = Some(url.to_string()))
        .width(480.),
].gap(12., Axis::Vertical).into();
story.build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

Playback in the window is opt-in. Enable the `native-webview` feature to get
WKWebView on macOS and WebView2 on Windows (through wry). The experimental
iOS host uses WKWebView. Without the feature, and on Linux, Android and the
browser host, the slot shows its poster and "Open video", and `on_open`
decides what happens. Opening a browser is up to the application.

The platform view sits above Volt's drawing, not inside it, so:

- it unmounts while a Volt menu, tooltip, dialog or other overlay is open
  (the fallback shows instead); returning can restart playback;
- direct media is clipped to the visible part of a rectangular scroll view;
  scrolling out of view unmounts it;
- YouTube requires the whole slot to fit and at least 200 × 200 logical
  points; 480 × 270 is a useful starting size. Only one visible YouTube
  player may request autoplay at a time. Playback remains subject to the
  platform's autoplay rules;
- opacity, masks, rotation, nonuniform scale and rounded clipping ancestors
  use the drawn fallback instead of incorrectly compositing an opaque rectangle;
- pointer and touch input over it goes to the player, so scrolling a page by
  dragging on the video does not scroll the page;
- native hosts use ephemeral sessions, at most eight simultaneous player
  views, and refuse new windows, downloads and camera/microphone permissions.
  Direct media cannot navigate away; YouTube navigation is restricted to
  HTTPS provider domains. No Rust IPC bridge is exposed.

This is not an arbitrary WebView API or a complete media SDK: there are no
ready/error/ended events, seek/pause bindings, DRM, authenticated request
headers or local-file playback. Codec/HLS support depends on the installed
platform WebView (Windows also requires the WebView2 runtime). Automated
geometry, source validation, DOM and host-compilation checks are not proof
of real playback, VoiceOver/Narrator acceptance or physical-device support.

Try the native Catalog (network access occurs when the player becomes visible):

```sh
cargo run --release --locked --features native-gpu,native-desktop,native-webview --example catalog -- --page image
```

Custom hosts read the slots with `Runtime::embeds()`: each `EmbedFrame` has
the slot's bounds and visible part in logical points, whether to show it, and
content whose `web_load(app_id)` says what a web view should load. The host
must honor visibility and replace the listed `fallback_ids` in its semantic
container only after successfully mounting a native player. The iOS host
inserts WKWebView into its explicit accessibility order.

## Charts

`sparkline`, `bar_chart` and `line_chart` draw small static charts. The larger
charts (`area_chart`, `candlestick_chart`, `donut_chart` and
`stacked_bar_chart`) become interactive when you give them a key:

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Default)]
struct App { quarter: Option<usize> }
fn revenue(app: &App) -> Element<App> {
    stacked_bar_chart(
        ["Q1", "Q2", "Q3", "Q4"],
        [("Product", vec![120., 160., 190., 240.]), ("Services", vec![80., 90., 120., 130.])],
    )
    .key("revenue")
    .size(480., 240.)
    .selected(app.quarter)
    .on_select(|app: &mut App, i| {
        app.quarter = if app.quarter == Some(i) { None } else { Some(i) };
    })
    .into()
}
revenue(&App::default()).build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

- With `.key(..)`, every data point gets a value tooltip on hover or keyboard
  focus, and a spoken label for screen readers.
- `.selected(..)` draws the highlight (a candle band and close line, an area
  rule with dots, a popped-out donut slice, an emphasised column);
  `.on_select(..)` reports clicks and Enter.
- Donut clicks count only inside the ring; legend rows select slices.
- `Candle::new(open, high, low, close).volume(v)` builds candlestick data;
  `.value_format(f)` formats tooltip and axis values.

### Workflow and compact readouts

See **Catalog → Charts → Workflow and compact readouts** for an interactive build pipeline.

- `flow_graph(nodes, edges)` takes `flow_node(id, label).column(n)` and
  `flow_edge(from_id, to_id)`. Supply a unique `.key()`, a fixed `.size(w, h)`,
  and `.selected(id)` / `.on_select(...)` for inspection by stable string ID.
  Set `NodeState` and `EdgeState` separately. Scroll horizontally when space is limited.
- `allocation_bar([share(label, weight, color).value(formatted)])` normalizes
  positive weights. Labels for missing or zero segments stay in the legend.
- `status_dot(word, color, hollow)` pairs the marker with a word.
  `key_values([(label, formatted)])` shows compact inspector rows.
  `text(value).tabular_figures(true)` requests equal-width digits from the font.
  Applications supply the semantics, units, formatted values and missing-data policy.

### Readings, ranges and timelines

`line_plot`, `range_chart` and `timeline_chart` take the same `.key`,
`.selected` and `.on_select`, and add what measured data needs:

```rust
use volt_ui_kit::ui::prelude::*;
#[derive(Default)]
struct App { day: Option<usize>, revision: u64 }
fn heart(app: &App) -> Element<App> {
    let resting = vec![58., 57., f32::NAN, 60., 59.]; // NaN: no reading that day
    vstack![
        line_plot([("Resting", resting)])
            .key("resting")
            .x_labels(["Mon", "Tue", "Wed", "Thu", "Fri"])
            .guide(55., "55 bpm")
            .area(true)
            .glow(true)
            .readout(true)
            .animate(app.revision)
            .selected(app.day)
            .on_select(|app: &mut App, i| app.day = Some(i)),
        range_chart([ValueRange::new(112., 128.).mid(121.), ValueRange::new(110., 131.)])
            .x_labels(["Mon", "Tue"]),
        timeline_chart(
            [("Awake", "#F59E0B"), ("Asleep", "#6366F1")],
            [(0, 0., 20.), (1, 20., 400.)],
        ),
    ]
    .into()
}
heart(&App::default()).build()?;
# Ok::<(), volt_ui_kit::declarative::DocumentError>(())
```

- For independent activities use `.connectors(false)`. Equal start and end
  values draw a selectable diamond; `.reference(38.)` draws a line at 38
  in the same domain units. The caller supplies its clock, labels and zoom.
  Selection uses original input indices. See **Catalog → Charts → Independent lanes and events**.
- The chart does not interpret dates, synthesize events, or decide what
  runs. Wrap it in a horizontal scroll container for wider domains.
- A missing value (`f32::NAN`) leaves a gap instead of a line to zero; a lone
  value between gaps shows as a dot.
- `.readout(true)` writes the selected point above the plot, for touch screens
  where tooltips don't show.
- `.animate(revision)` draws the chart in once per revision and key: coming
  back to a page doesn't replay it, and reduced motion shows it finished.
- The canvas underneath is yours too: `VectorPath::arc`, `::sector`,
  `::rounded_rectangle` and `::trimmed`; `StrokeStyle` caps, joins and dashes;
  `Canvas::fill_gradient`, `::stroke_gradient` and `::glow_stroke`;
  `canvas_frames_once` for draw-ins; and `canvas_live` for drawing that
  keeps moving while it's on screen, such as a level meter.

## Icons

```rust
use volt_ui_kit::ui::prelude::*;
let logo = SvgIcon::parse(
    r##"<svg viewBox="0 0 24 24"><path d="M4 12h16M12 4v16" stroke="#000" stroke-width="2"/></svg>"##,
)?;
let row: Element<()> = hstack![
    icon(Icon::Search).size(16.),
    svg_icon(&logo).size(20.),
    svg_icon(&logo).size(20.).keep_colors(true),
]
.gap(8., Axis::Horizontal)
.into();
row.build()?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

- 65 built-in vector icons on a 24-unit grid (`icon(Icon::..)`), tinted by the
  surrounding text colour.
- Any SVG icon set works: `SvgIcon::parse(markup)` or `SvgIcon::load(path)`,
  then `svg_icon(&icon)`. SVG icons take the text colour unless
  `.keep_colors(true)` keeps their own colours.
- `IconSet::from_dir(path)` loads a folder of `.svg` files by file name and
  reports the ones it could not read; `set.icon("name")` returns an element.
- The SVG reader handles paths and basic shapes, transforms, fills and strokes.
  It never runs scripts or loads external resources.

## Hierarchy charts

Icicle bands show parent/child depth; squarified treemaps show the root's direct
children as proportional rectangles. Both use native Volt controls, not a webview.

```rust
use volt_ui_kit::ui::prelude::*;
let nodes = vec![
    HierarchyNode::new("root", "Projects", 100, None),
    HierarchyNode::new("rust", "Rust", 60, Some(0)),
    HierarchyNode::new("build", "Build output", 40, Some(1)),
    HierarchyNode::new("source", "Source", 20, Some(1)),
    HierarchyNode::new("web", "Web", 40, Some(0)),
];
let explorer: Element<String> = icicle_chart(nodes.clone())
    .key("folders").size(640., 240.).levels(4)
    .on_select(|selected: &mut String, key| *selected = key)
    .into();
explorer.build()?;
let alternate: Element<String> = treemap_chart(nodes)
    .key("space").size(640., 240.)
    .on_select(|selected: &mut String, key| *selected = key)
    .into();
alternate.build()?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

- Values are **inclusive subtree totals**; never add a parent total to its
  descendants. Direct children's sum must not exceed their parent's value.
- One root first, parents before children, unique keys, at most 16,384 nodes
  and depth 64. Zero values do not create tiles. Invalid data rejects the tree.
- `.value_format(..)` formats exact tooltip/accessibility values. Tab/Enter
  and pointer activation return the original node key. App-owned drilldown
  replaces the data with the selected subtree; keep a companion table.
- `.size(w, h)` uses logical pixels. Use a containing stack's `.on_width(..)`
  callback for responsive sizes; layouts are not computed every animation frame.
- Tiny tiles are not inflated into misleading sizes. Unrepresented child bytes
  leave blank area; provide an explicit Other node when grouping small items.
- Strata-style interaction is **opt-in**: `.selected_keys(..)` supports multiple
  selections; `.reviewed_keys(..)` adds passive review diamonds, never checkboxes;
  `.context_target(key)` shows the menu target with a dashed outline. The legacy
  `.selected(key)` still replaces the selection with one key.
- `.node_colors(..)` accepts bounded `(key, color)` overrides; unspecified nodes
  keep the original palette. Literal custom fills choose a contrasting black or
  white foreground. `.hide_root(true)` omits the icicle root band and makes
  `.levels(n)` count visible child bands; treemap geometry is unchanged.
- `.hover_linked(true)` links tile hover to components with
  `.hover_link(node_key)` (for example, a file-list row). Links are paint-only:
  no callbacks, recomposition, selection, focus, scrolling or peer tooltips.
  Matching enabled, mounted peers use their own `.hover_style(..)`; the nearest
  nested link wins. Keys are stable, nonempty strings up to 128 bytes. Hidden or
  unmounted counterparts do not scroll into view. Disable chart links and omit
  row links while an application-owned menu is open if its target should dominate.
- `.on_context_open(|app, key, point| ..)` reports an action target **without
  selecting it**. `point` is window-logical pixels, not chart-local coordinates.
  Applications own the context menu, permissions, review and filesystem actions.
- `.keyboard_navigation(true)` opts into roving focus: one Tab entry/exit, sibling
  Left/Right, parent Up, first visible child Down, sibling Home/End, Enter to
  activate. Native Shift-F10 / Context Menu opens the focused tile's actions.
  Disabled/removed targets and modal scopes retain their usual guards. Stable
  application node keys preserve focus identity when data reorders.
- `ui::icicle_layout` / `ui::treemap_layout` expose pure geometry for testing or
  alternate native presentations. Treemap is one level per drilldown, not a
  claim to display every file at once.

## Known limits

- Range sliders expose one accessibility value; arrow keys move the last thumb
  you dragged.
- Comboboxes and command palettes pick the best match on Enter; there is no
  Up/Down navigation through results yet.
- Submenus open in place rather than cascading.
- `.offset(..)` and slide/ambient motion move pixels only; layout and hit
  targets stay where they were. Use `.transform(..)`, `.layout_animation(..)` or
  `.drag_motion(..)` when input must follow the animated content. Text morphing
  is a shaped-label crossfade, not arbitrary font-outline deformation.
