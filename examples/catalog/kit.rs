//! Catalog pages for the Tailwind/shadcn parity components: icons, dates,
//! form inputs, disclosure, data display, charts and layout utilities.
use super::{
    pages::{Doc, Section},
    App,
};
use std::path::PathBuf;
use volt_ui_kit::{
    contrast_ratio, hex, parse_hex,
    ui::{prelude::*, short_number, Element as El, Palette, ALL_ICONS},
};

/// Demo state for these pages, kept apart from the older catalog fields.
pub struct State {
    pub date: Option<CalendarDate>,
    pub month: (i32, u8),
    pub picker: DatePickerState,
    pub range: DateRange,
    pub range_picker: DatePickerState,
    pub time: TimeOfDay,
    pub plan: u8,
    pub seats: f64,
    pub weight: f64,
    pub framework: Option<u8>,
    pub combo: ComboboxState,
    pub tags: Vec<String>,
    pub tag_draft: TagInputState,
    pub price: (f32, f32),
    pub colour: String,
    pub code: String,
    pub verified: bool,
    pub stars: u8,
    pub search: String,
    pub email: String,
    pub files: Vec<PathBuf>,
    pub details: bool,
    pub faq: Vec<usize>,
    pub drawer: bool,
    pub drawer_side: DrawerSide,
    pub toasts: Vec<Toast>,
    pub next_toast: u64,
    pub palette: CommandPaletteState,
    pub ran: String,
    pub view_menu: bool,
    pub submenu: Option<String>,
    pub wrap: bool,
    pub minimap: bool,
    pub page: usize,
    pub crumb: String,
    pub slide: usize,
    pub alert: bool,
    pub step: usize,
    /// Theme editor: the role being edited, the import box and its result.
    pub theme_role: ColorToken,
    pub theme_import: String,
    pub theme_message: Option<(bool, String)>,
    /// Icons page: SVG icons added by drop or paste.
    pub custom_icons: Vec<(String, SvgIcon)>,
    pub svg_paste: String,
    pub svg_message: Option<(bool, String)>,
    /// Dashboard: price range (0 = 1M, 1 = 3M, 2 = 6M) and selected order.
    pub dash_range: u8,
    pub dash_order: Option<u32>,
    /// Chart selections (click again to clear).
    pub dash_candle: Option<usize>,
    pub dash_slice: Option<usize>,
    pub dash_month: Option<usize>,
    pub dash_quarter: Option<usize>,
    /// Charts page: the selected column in the interactive demo.
    pub chart_pick: Option<usize>,
    /// Charts page: selections in the line plot, range chart and timeline,
    /// and the draw-in revision ("Draw in again" bumps it).
    pub plot_pick: Option<usize>,
    pub range_pick: Option<usize>,
    pub span_pick: Option<usize>,
    pub event_pick: Option<usize>,
    pub stage_pick: Option<String>,
    pub draw_in: u64,
    /// Rich text page: the last link target clicked.
    pub last_link: Option<String>,
}
impl Default for State {
    fn default() -> Self {
        let today = CalendarDate::today_utc();
        Self {
            date: Some(today),
            month: (today.year(), today.month()),
            picker: DatePickerState::default(),
            range: DateRange {
                start: Some(today),
                end: today.add_days(4),
            },
            range_picker: DatePickerState::default(),
            time: TimeOfDay::new(9, 30).unwrap(),
            plan: 1,
            seats: 3.,
            weight: 2.5,
            framework: Some(0),
            combo: ComboboxState::default(),
            tags: vec!["rust".into(), "desktop".into()],
            tag_draft: TagInputState::default(),
            price: (20., 80.),
            colour: "#6366F1".into(),
            code: String::new(),
            verified: false,
            stars: 4,
            search: String::new(),
            email: "ada@".into(),
            files: Vec::new(),
            details: false,
            faq: vec![0],
            drawer: false,
            drawer_side: DrawerSide::Right,
            toasts: Vec::new(),
            next_toast: 1,
            palette: CommandPaletteState::default(),
            ran: "Nothing yet".into(),
            view_menu: false,
            submenu: None,
            wrap: true,
            minimap: false,
            page: 3,
            crumb: "Installation".into(),
            slide: 0,
            alert: true,
            step: 1,
            theme_role: ColorToken::Primary,
            theme_import: String::new(),
            theme_message: None,
            custom_icons: Vec::new(),
            svg_paste: String::new(),
            svg_message: None,
            dash_range: 0,
            dash_order: Some(2),
            dash_candle: None,
            dash_slice: None,
            dash_month: None,
            dash_quarter: None,
            chart_pick: None,
            plot_pick: None,
            range_pick: None,
            span_pick: None,
            event_pick: None,
            stage_pick: None,
            draw_in: 1,
            last_link: None,
        }
    }
}
impl State {
    /// Close this page group's overlays when navigating away.
    pub fn close_overlays(&mut self) {
        self.picker.open = false;
        self.range_picker.open = false;
        self.combo.open = false;
        self.drawer = false;
        self.palette.open = false;
        self.view_menu = false;
        self.submenu = None;
    }
}

fn section(
    id: &'static str,
    title: &'static str,
    note: &'static str,
    demo: impl Into<El<App>>,
    code: &'static str,
) -> Section {
    Section {
        id,
        title,
        note,
        demo: demo.into(),
        code,
    }
}
fn muted(value: impl Into<String>) -> volt_ui_kit::ui::Text<App> {
    text(value).font_size(13.).color(ColorToken::Muted)
}
fn caption(value: impl Into<String>) -> volt_ui_kit::ui::Text<App> {
    text(value)
        .font_size(12.)
        .font_weight(500)
        .color(ColorToken::Muted)
}

// ------------------------------------------------------------------ Icons

pub fn icons_doc(app: &App) -> Doc {
    let tiles: Vec<El<App>> = ALL_ICONS
        .iter()
        .map(|glyph| {
            vstack![
                icon(*glyph).size(22.),
                text(format!("{glyph:?}"))
                    .font_size(11.)
                    .color(ColorToken::Muted)
                    .max_lines(1),
            ]
            .align(Align::Center)
            .gap(8., Axis::Vertical)
            .padding(12., Edge::Vertical)
            .rounded(8.)
            .hover_style(|s| s.background(ColorToken::BaseContent.alpha(5)))
            .into()
        })
        .collect();
    let gallery = grid(tiles)
        .key("icon-gallery")
        .min_column_width(96.)
        .gap(6., Axis::Both)
        .width(640.);
    let sizes = hstack![
        icon(Icon::Bolt).size(16.),
        icon(Icon::Bolt).size(24.),
        icon(Icon::Bolt).size(32.).color(ColorToken::Primary),
        icon(Icon::Heart).size(32.).color(ColorToken::Error),
        icon(Icon::Settings).size(32.).stroke(1.),
        icon(Icon::Settings).size(32.).stroke(2.25),
    ]
    .gap(20., Axis::Horizontal)
    .align(Align::Center);
    Doc {
        sections: vec![
            section(
                "icons-gallery",
                "Gallery",
                "Original drawings on a 24-unit grid. They follow the theme's text colour.",
                gallery,
                r#"icon(Icon::Search)"#,
            ),
            custom_icons_section(app),
            section(
                "icons-style",
                "Size, colour and stroke",
                "Icons scale crisply and take any colour token or hex value.",
                sizes,
                r#"icon(Icon::Bolt).size(32.).color(ColorToken::Primary)
icon(Icon::Settings).size(32.).stroke(1.)"#,
            ),
        ],
        api: vec![
            ("icon(Icon::…)", "A vector glyph element (default 20 px)."),
            (
                ".size(px) / .color(c) / .stroke(w)",
                "Scale, colour and line weight.",
            ),
            (".accessible_label(text)", "Announce a meaningful icon."),
            ("ALL_ICONS", "Every glyph, for galleries and pickers."),
            (
                "SvgIcon::parse(markup) / ::load(path)",
                "Any SVG icon or drawing.",
            ),
            (
                "svg_icon(&svg)",
                ".size / .color / .stroke / .keep_colors(true)",
            ),
            (
                "IconSet::from_dir(path)",
                "A folder of .svg files, by name: set.icon(\"arrow-left\").",
            ),
        ],
    }
}

// ------------------------------------------------------------ Date & time

pub fn dates_doc(app: &App) -> Doc {
    let s = &app.kit;
    let today = CalendarDate::today_utc();
    let cal = calendar(s.month.0, s.month.1)
        .key("kit-cal")
        .selected(s.date)
        .today(today)
        .on_select(|app: &mut App, d| app.kit.date = Some(d))
        .on_month_change(|app: &mut App, y, m| app.kit.month = (y, m));
    let picker = vstack![
        date_picker(s.date, &s.picker)
            .key("kit-due")
            .today(today)
            .state(|app: &mut App| &mut app.kit.picker)
            .on_change(|app: &mut App, d| app.kit.date = Some(d)),
        muted(
            s.date
                .map_or("No date".into(), |d| format!("Due {}", d.long()))
        ),
    ]
    .gap(8., Axis::Vertical);
    let range = vstack![
        date_range_picker(s.range, &s.range_picker)
            .key("kit-trip")
            .today(today)
            .state(|app: &mut App| &mut app.kit.range_picker)
            .on_change(|app: &mut App, r| app.kit.range = r),
        muted(match s.range.days() {
            Some(n) => format!("{n} days"),
            None => "Pick a start and an end".into(),
        }),
    ]
    .gap(8., Axis::Vertical);
    let time = hstack![
        time_picker(s.time)
            .key("kit-alarm")
            .twelve_hour(true)
            .minute_step(5)
            .on_change(|app: &mut App, t| app.kit.time = t),
        muted(format!("Alarm at {}", s.time.format(false))),
    ]
    .gap(16., Axis::Horizontal)
    .align(Align::Center);
    Doc {
        sections: vec![
            section(
                "date-calendar",
                "Calendar",
                "A month grid with keyboard-reachable days, today marker and paging.",
                cal,
                r#"calendar(year, month)
    .key("cal")
    .selected(app.date)
    .on_select(|app: &mut App, d| app.date = Some(d))
    .on_month_change(|app: &mut App, y, m| app.month = (y, m))"#,
            ),
            section(
                "date-picker",
                "Date picker",
                "A field that opens a calendar popover.",
                picker,
                r#"date_picker(app.date, &app.picker)
    .key("due")
    .state(|app: &mut App| &mut app.picker)
    .on_change(|app: &mut App, d| app.date = Some(d))"#,
            ),
            section(
                "date-range",
                "Date range",
                "Two months side by side; the first click sets the start.",
                range,
                r#"date_range_picker(app.range, &app.range_picker)
    .key("trip")
    .state(|app: &mut App| &mut app.range_picker)
    .on_change(|app: &mut App, r| app.range = r)"#,
            ),
            section(
                "time-picker",
                "Time picker",
                "Hour and minute steppers with an optional AM/PM switch.",
                time,
                r#"time_picker(app.time).key("alarm").twelve_hour(true).minute_step(5)"#,
            ),
        ],
        api: vec![
            (
                "CalendarDate::new(y, m, d)",
                "A validated civil date; add_days, add_months, weekday.",
            ),
            (
                "calendar(y, m)",
                ".selected / .range / .bounds / .monday_first",
            ),
            (
                "date_picker(value, &state)",
                "Popover calendar; state keeps open/month.",
            ),
            (
                "date_range_picker(range, &state)",
                "DateRange { start, end } with days().",
            ),
            (
                "time_picker(TimeOfDay)",
                ".twelve_hour(bool) / .minute_step(n)",
            ),
        ],
    }
}

// ------------------------------------------------------------ Form inputs

pub fn forms_doc(app: &App) -> Doc {
    let s = &app.kit;
    let radios = radio_group([(0u8, "Hobby"), (1, "Pro"), (2, "Team")])
        .key("kit-plan")
        .selected(s.plan)
        .descriptions([
            "For side projects. Free forever.",
            "Unlimited projects and priority builds.",
            "Shared workspaces and roles.",
        ])
        .on_select(|app: &mut App, p| app.kit.plan = p);
    let numbers = hstack![
        vstack![
            caption("Seats"),
            number_input(s.seats)
                .key("kit-seats")
                .range(1., 50.)
                .on_change(|app: &mut App, v| app.kit.seats = v),
        ]
        .gap(6., Axis::Vertical),
        vstack![
            caption("Weight"),
            number_input(s.weight)
                .key("kit-weight")
                .range(0., 20.)
                .step(0.5)
                .decimals(1)
                .suffix(" kg")
                .width(160.)
                .on_change(|app: &mut App, v| app.kit.weight = v),
        ]
        .gap(6., Axis::Vertical),
    ]
    .gap(24., Axis::Horizontal);
    let frameworks = [
        (0u8, "Volt UI Kit"),
        (1, "Iced"),
        (2, "egui"),
        (3, "Slint"),
        (4, "Dioxus"),
        (5, "Tauri"),
        (6, "GPUI"),
    ];
    let combo = combobox(frameworks, &s.combo)
        .key("kit-framework")
        .selected(s.framework)
        .placeholder("Search frameworks…")
        .state(|app: &mut App| &mut app.kit.combo)
        .on_select(|app: &mut App, v| app.kit.framework = Some(v));
    let tags = tag_input(&s.tags, &s.tag_draft)
        .key("kit-tags")
        .state(|app: &mut App| &mut app.kit.tag_draft)
        .on_change(|app: &mut App, t| app.kit.tags = t);
    let range = vstack![
        hstack![
            caption("Price"),
            spacer(),
            muted(format!("${:.0} – ${:.0}", s.price.0, s.price.1)),
        ],
        range_slider(s.price.0, s.price.1)
            .key("kit-price")
            .range(0. ..=200.)
            .step(5.)
            .width(320.)
            .on_change(|app: &mut App, lo, hi| app.kit.price = (lo, hi)),
    ]
    .gap(8., Axis::Vertical)
    .width(320.);
    let colour = color_picker(s.colour.clone())
        .key("kit-colour")
        .on_change(|app: &mut App, c| app.kit.colour = c);
    let otp = vstack![
        otp_input(s.code.clone(), 6)
            .key("kit-otp")
            .on_change(|app: &mut App, c| {
                app.kit.code = c;
                app.kit.verified = false;
            })
            .on_complete(|app: &mut App, _| app.kit.verified = true),
        muted(if s.verified {
            "Verified ✓"
        } else {
            "Enter the 6-digit code"
        }),
    ]
    .gap(10., Axis::Vertical)
    .align(Align::Center);
    let stars = hstack![
        rating(s.stars)
            .key("kit-stars")
            .on_change(|app: &mut App, n| app.kit.stars = n),
        muted(format!("{} of 5", s.stars)),
        rating(3).key("kit-stars-read").size(18.),
    ]
    .gap(16., Axis::Horizontal)
    .align(Align::Center);
    let email_error = (!s.email.is_empty() && !s.email.contains('.'))
        .then(|| "Enter a full address, like ada@example.com".to_owned());
    let fields = vstack![
        form_field(
            "Search",
            text_field(s.search.clone())
                .key("kit-search")
                .placeholder("Search components")
                .leading_icon(Icon::Search)
                .trailing_action("kit-search-clear", Icon::Close, "Clear", |app: &mut App| {
                    app.kit.search.clear()
                })
                .width(320.)
                .on_change(|app: &mut App, v| app.kit.search = v),
        )
        .key("kit-search-field")
        .description("Leading icon and a trailing clear button."),
        form_field(
            "Email",
            text_field(s.email.clone())
                .key("kit-email")
                .leading_icon(Icon::Mail)
                .width(320.)
                .on_change(|app: &mut App, v| app.kit.email = v),
        )
        .key("kit-email-field")
        .required(true)
        .error(email_error),
    ]
    .gap(16., Axis::Vertical);
    let drop = vstack![
        drop_zone()
            .key("kit-drop")
            .title("Drop images here")
            .accept(["png", "jpg", "jpeg", "gif", "webp"])
            .height(150.)
            .on_drop(|app: &mut App, paths| app.kit.files = paths),
        muted(if s.files.is_empty() {
            "Drag files from Finder onto the zone.".to_owned()
        } else {
            s.files
                .iter()
                .filter_map(|p| p.file_name()?.to_str().map(str::to_owned))
                .collect::<Vec<_>>()
                .join(", ")
        }),
    ]
    .gap(10., Axis::Vertical)
    .width(420.);
    Doc {
        sections: vec![
            section(
                "form-radio",
                "Radio group",
                "Mutually exclusive options with optional descriptions.",
                radios,
                r#"radio_group([(0, "Hobby"), (1, "Pro"), (2, "Team")])
    .key("plan")
    .selected(app.plan)
    .on_select(|app: &mut App, p| app.plan = p)"#,
            ),
            section(
                "form-number",
                "Number input",
                "Steppers clamp to the range; typed values are parsed and rounded.",
                numbers,
                r#"number_input(app.weight).range(0., 20.).step(0.5).decimals(1).suffix(" kg")"#,
            ),
            section(
                "form-combobox",
                "Combobox",
                "Type to filter, click or press Enter to choose.",
                combo,
                r#"combobox(items, &app.combo)
    .key("framework")
    .selected(app.framework)
    .state(|app: &mut App| &mut app.combo)
    .on_select(|app: &mut App, v| app.framework = Some(v))"#,
            ),
            section(
                "form-tags",
                "Tag input",
                "Enter adds the draft; × removes a tag; duplicates are ignored.",
                tags,
                r#"tag_input(&app.tags, &app.draft)
    .key("tags")
    .state(|app: &mut App| &mut app.draft)
    .on_change(|app: &mut App, tags| app.tags = tags)"#,
            ),
            section(
                "form-range",
                "Range slider",
                "Two thumbs; a press grabs the nearer one and they never cross.",
                range,
                r#"range_slider(lo, hi).range(0. ..=200.).step(5.)
    .on_change(|app: &mut App, lo, hi| app.price = (lo, hi))"#,
            ),
            section(
                "form-colour",
                "Colour picker",
                "Swatches, hue/saturation/lightness sliders and a hex field.",
                colour,
                r##"color_picker(app.colour.clone()).key("colour").on_change(|app: &mut App, hex| app.colour = hex)"##,
            ),
            section(
                "form-otp",
                "One-time code",
                "One field behind six boxes, so paste and backspace just work.",
                otp,
                r#"otp_input(app.code.clone(), 6).key("otp")
    .on_change(|app: &mut App, c| app.code = c)
    .on_complete(|app: &mut App, _| app.verified = true)"#,
            ),
            section(
                "form-rating",
                "Rating",
                "Click a star; click the current rating again to clear. Read-only without a handler.",
                stars,
                r#"rating(app.stars).key("stars").on_change(|app: &mut App, n| app.stars = n)"#,
            ),
            section(
                "form-field",
                "Form fields and adornments",
                "Labels, descriptions, required marks and errors around any control.",
                fields,
                r#"form_field("Email", text_field(&app.email).leading_icon(Icon::Mail))
    .key("email")
    .required(true)
    .error(validate(&app.email))"#,
            ),
            section(
                "form-drop",
                "Drop zone",
                "Native drag and drop. Extensions filter what is accepted.",
                drop,
                r#"drop_zone().key("drop").accept(["png", "jpg"])
    .on_drop(|app: &mut App, paths| app.files = paths)"#,
            ),
        ],
        api: vec![
            ("radio_group(items)", ".selected / .descriptions / .horizontal / .on_select"),
            ("number_input(v)", ".range / .step / .decimals / .suffix / .on_change"),
            ("combobox(items, &state)", ".state(accessor) / .selected / .on_select"),
            ("tag_input(&tags, &state)", ".max_tags / .placeholder / .on_change"),
            ("range_slider(lo, hi)", ".range / .step / .on_change(lo, hi)"),
            ("color_picker(hex)", ".swatches / .on_change(#RRGGBB); Hsl helpers"),
            ("otp_input(code, len)", ".on_change / .on_complete"),
            ("rating(n)", ".max / .size / .on_change"),
            ("form_field(label, control)", ".description / .error / .required"),
            ("text_field(..).leading_icon / .trailing_action", "Adornments inside the field."),
            ("drop_zone()", ".accept / .multiple / .on_browse / .on_drop"),
        ],
    }
}

// ----------------------------------------------------- Disclosure & overlays

pub fn disclosure_doc(app: &App) -> Doc {
    let s = &app.kit;
    let collapse = collapsible(
        "What is Volt UI Kit?",
        muted("A Rust toolkit for native desktop interfaces, declared as functions of your state.")
            .max_width(420.),
    )
    .key("kit-details")
    .open(s.details)
    .on_toggle(|app: &mut App, open| app.kit.details = open);
    let collapse = vstack![collapse].width(460.);
    let faq = vstack![accordion([
        (
            "Is it accessible?",
            El::from(muted("Yes: roles, labels and keyboard focus are built in.")),
        ),
        (
            "Does it use the GPU?",
            muted("Vello on Metal, with a CPU fallback.").into()
        ),
        (
            "Can I theme it?",
            muted("Every colour is a semantic token.").into()
        ),
    ])
    .key("kit-faq")
    .expanded(s.faq.clone())
    .on_change(|app: &mut App, open| app.kit.faq = open)]
    .width(460.);
    let sides = [
        (DrawerSide::Left, "Left"),
        (DrawerSide::Right, "Right"),
        (DrawerSide::Bottom, "Bottom"),
    ];
    let drawer_demo = vstack![
        hstack(
            sides
                .into_iter()
                .map(|(side, name)| {
                    El::from(
                        button(format!("Open {}", name.to_lowercase()))
                            .key(format!("kit-drawer-{name}"))
                            .variant(ButtonVariant::Outline)
                            .on_click(move |app: &mut App| {
                                app.kit.drawer_side = side;
                                app.kit.drawer = true;
                            }),
                    )
                })
                .collect::<Vec<_>>()
        )
        .gap(8., Axis::Horizontal),
        drawer(
            vstack![
                muted("Drawers slide in from an edge and keep focus until dismissed."),
                toggle("Word wrap", app.kit.wrap)
                    .key("kit-drawer-wrap")
                    .on_change(|app: &mut App, v| app.kit.wrap = v),
                button("Done")
                    .key("kit-drawer-done")
                    .variant(ButtonVariant::Primary)
                    .on_click(|app: &mut App| app.kit.drawer = false),
            ]
            .gap(14., Axis::Vertical)
        )
        .key("kit-drawer")
        .title("Preferences")
        .side(s.drawer_side)
        .size(if s.drawer_side == DrawerSide::Bottom {
            260.
        } else {
            340.
        })
        .open(s.drawer)
        .on_dismiss(|app: &mut App| app.kit.drawer = false),
    ];
    let toasts = zstack![
        vstack![hstack![
            button("Success toast")
                .key("kit-toast-ok")
                .variant(ButtonVariant::Outline)
                .on_click(|app: &mut App| {
                    let id = app.kit.next_toast;
                    app.kit.next_toast += 1;
                    app.kit.toasts.push(
                        Toast::new(id, "Changes saved")
                            .description("Your profile is up to date.")
                            .tone(Severity::Success),
                    );
                }),
            button("With action")
                .key("kit-toast-undo")
                .variant(ButtonVariant::Outline)
                .on_click(|app: &mut App| {
                    let id = app.kit.next_toast;
                    app.kit.next_toast += 1;
                    app.kit
                        .toasts
                        .push(Toast::new(id, "Message archived").action("Undo"));
                }),
        ]
        .gap(8., Axis::Horizontal)],
        toaster(&s.toasts)
            .key("kit-toasts")
            .on_dismiss(|app: &mut App, id| app.kit.toasts.retain(|t| t.id != id))
            .on_action(|app: &mut App, id| {
                app.kit.toasts.retain(|t| t.id != id);
                app.kit.ran = "Undone".into();
            }),
    ]
    .key("kit-toast-stage")
    .flow(Flow::TopLeft)
    .width(640.)
    .height(280.);
    let commands = [
        command("new", "New file")
            .group("File")
            .icon(Icon::File)
            .shortcut("⌘N"),
        command("open", "Open folder…")
            .group("File")
            .icon(Icon::Folder)
            .shortcut("⌘O"),
        command("theme", "Toggle dark mode")
            .group("View")
            .icon(Icon::Moon)
            .keywords(["light", "appearance"]),
        command("settings", "Settings")
            .group("View")
            .icon(Icon::Settings)
            .shortcut("⌘,"),
        command("docs", "Open documentation")
            .group("Help")
            .icon(Icon::ExternalLink),
    ];
    let palette = vstack![
        hstack![
            button("Open command palette")
                .key("kit-palette-open")
                .on_click(|app: &mut App| app.kit.palette.open = true),
            kbd("⌘K"),
        ]
        .gap(10., Axis::Horizontal)
        .align(Align::Center),
        muted(format!("Last command: {}", s.ran)),
        command_palette(commands, &s.palette)
            .key("kit-palette")
            .state(|app: &mut App| &mut app.kit.palette)
            .on_run(|app: &mut App, c| app.kit.ran = c.into()),
    ]
    .gap(10., Axis::Vertical)
    .align(Align::Center);
    let menus = menu(
        "View",
        [
            menu_item("wrap", "Word wrap")
                .checked(s.wrap)
                .shortcut("⌥Z"),
            menu_item("minimap", "Minimap").checked(s.minimap),
            menu_separator(),
            menu_item("zoom-in", "Zoom in")
                .icon(Icon::Plus)
                .shortcut("⌘+"),
            menu_item("zoom-out", "Zoom out")
                .icon(Icon::Minus)
                .shortcut("⌘−"),
            menu_separator(),
            menu_submenu(
                "panels",
                "Panels",
                [
                    menu_item("explorer", "Explorer").shortcut("⇧⌘E"),
                    menu_item("search", "Search").shortcut("⇧⌘F"),
                    menu_item("terminal", "Terminal").shortcut("⌃`"),
                ],
            ),
        ],
    )
    .key("kit-view-menu")
    .width(240.)
    .open(s.view_menu)
    .submenu(s.submenu.clone())
    .on_submenu(|app: &mut App, k| app.kit.submenu = k)
    .on_open_change(|app: &mut App, o| app.kit.view_menu = o)
    .on_action(|app: &mut App, v| {
        match v {
            "wrap" => app.kit.wrap = !app.kit.wrap,
            "minimap" => app.kit.minimap = !app.kit.minimap,
            _ => {}
        }
        app.kit.ran = v.into();
    });
    let hover = hover_card(
        hstack![
            avatar("Ada Lovelace").size(44.),
            vstack![
                text("Ada Lovelace").font_weight(600),
                muted("Wrote the first published algorithm for a machine."),
                hstack![
                    icon(Icon::Calendar).size(13.).color(ColorToken::Muted),
                    muted("Joined 1843")
                ]
                .gap(6., Axis::Horizontal)
                .align(Align::Center),
            ]
            .gap(4., Axis::Vertical)
            .flex(1.),
        ]
        .gap(12., Axis::Horizontal),
        text("@ada")
            .color(ColorToken::Primary)
            .font_weight(500)
            .underline(true),
    )
    .key("kit-hover");
    Doc {
        sections: vec![
            section(
                "disc-collapsible",
                "Collapsible",
                "One section that shows or hides its content.",
                collapse,
                r#"collapsible("What is Volt UI Kit?", body).key("about").open(app.open)
    .on_toggle(|app: &mut App, open| app.open = open)"#,
            ),
            section(
                "disc-accordion",
                "Accordion",
                "Stacked sections; one open at a time unless .multiple(true).",
                faq,
                r#"accordion([("Is it accessible?", answer), ...])
    .key("faq")
    .expanded(app.faq.clone())
    .on_change(|app: &mut App, open| app.faq = open)"#,
            ),
            section(
                "disc-drawer",
                "Drawer",
                "A modal panel attached to a window edge.",
                drawer_demo,
                r#"drawer(body).key("prefs").title("Preferences").side(DrawerSide::Right)
    .open(app.drawer)
    .on_dismiss(|app: &mut App| app.drawer = false)"#,
            ),
            section(
                "disc-toaster",
                "Toaster",
                "Non-modal notifications stacked in a corner; the page stays usable.",
                toasts,
                r#"zstack![page, toaster(&app.toasts)
    .on_dismiss(|app: &mut App, id| app.toasts.retain(|t| t.id != id))]"#,
            ),
            section(
                "disc-palette",
                "Command palette",
                "Type to search; prefix, substring, keyword and fuzzy matches. Enter runs.",
                palette,
                r#"command_palette([command("new", "New file").group("File").shortcut("⌘N")], &app.palette)
    .state(|app: &mut App| &mut app.palette)
    .on_run(|app: &mut App, c| run(app, c))"#,
            ),
            section(
                "disc-menu",
                "Menu items",
                "Check items, icons, shortcut hints and drill-down submenus.",
                menus,
                r#"menu_item("wrap", "Word wrap").checked(app.wrap).shortcut("⌥Z")
menu_submenu("panels", "Panels", [menu_item("explorer", "Explorer")])"#,
            ),
            section(
                "disc-hover",
                "Hover card",
                "A rich preview shown while the target is hovered or focused.",
                hover,
                r#"hover_card(profile_preview, text("@ada")).key("ada")"#,
            ),
        ],
        api: vec![
            ("collapsible(title, content)", ".open / .on_toggle"),
            ("accordion(sections)", ".expanded / .multiple / .on_change"),
            (
                "drawer(content)",
                ".side / .size / .title / .open / .on_dismiss",
            ),
            (
                "toaster(&toasts)",
                ".position / .on_dismiss / .on_action; Toast::new(id, title)",
            ),
            (
                "command_palette(commands, &state)",
                ".state / .on_run; command(v, label)",
            ),
            (
                "menu_item(..).checked / .shortcut / .icon",
                "Rich menu rows.",
            ),
            (
                "menu_submenu(key, label, items)",
                "With menu .submenu(..) / .on_submenu(..).",
            ),
            (
                "hover_card(content, target)",
                "A noninteractive rich preview.",
            ),
        ],
    }
}

// ----------------------------------------------------------- Data display

pub fn display_doc(app: &App) -> Doc {
    let s = &app.kit;
    let people = [
        "Ada Lovelace",
        "Grace Hopper",
        "Alan Turing",
        "Katherine Johnson",
        "Linus T",
        "Margaret Hamilton",
    ];
    let avatars = vstack![
        hstack![
            avatar("Ada Lovelace").size(48.).presence(Presence::Online),
            avatar("Grace Hopper").size(40.).presence(Presence::Away),
            avatar("Alan Turing").size(32.),
            avatar("Volt").size(40.).square(true),
            avatar("Studio").size(40.).image(Some(app.image.clone())),
        ]
        .gap(14., Axis::Horizontal)
        .align(Align::Center),
        avatar_group(people.iter().map(|n| avatar(*n).size(34.)), 4),
    ]
    .gap(18., Axis::Vertical)
    .align(Align::Center);
    let alerts = vstack![
        alert("A new version is available")
            .severity(Severity::Info)
            .description("Restart to finish updating; your work is saved."),
        alert("Payment received").severity(Severity::Success),
        alert("Your trial ends in 3 days")
            .severity(Severity::Warning)
            .description("Add a payment method to keep your projects.")
            .action(
                button("Upgrade")
                    .key("kit-upgrade")
                    .size(ControlSize::Small)
                    .variant(ButtonVariant::Primary)
                    .on_click(|_: &mut App| {})
            ),
        if s.alert {
            El::from(
                alert("Build failed")
                    .key("kit-alert")
                    .severity(Severity::Error)
                    .description("error[E0308]: mismatched types in src/main.rs:12")
                    .on_close(|app: &mut App| app.kit.alert = false),
            )
        } else {
            button("Show the error again")
                .key("kit-alert-reset")
                .variant(ButtonVariant::Ghost)
                .on_click(|app: &mut App| app.kit.alert = true)
                .into()
        },
    ]
    .gap(10., Axis::Vertical)
    .width(520.);
    let skeletons = hstack![
        skeleton(56., 56.).rounded(Rounding::Full),
        vstack![skeleton(220., 14.), skeleton_text(3, 320.)].gap(12., Axis::Vertical),
    ]
    .gap(16., Axis::Horizontal);
    let keys = hstack![
        kbd("⌘"),
        kbd("⇧"),
        kbd("P"),
        muted("opens the palette ·"),
        kbd("Esc"),
        muted("closes it"),
    ]
    .gap(6., Axis::Horizontal)
    .align(Align::Center);
    let nav = vstack![
        breadcrumb([
            ("Home", "Home"),
            ("Docs", "Docs"),
            ("Components", "Components"),
            ("Installation", "Installation"),
        ])
        .key("kit-crumbs")
        .on_select(|app: &mut App, v: &str| app.kit.crumb = v.into()),
        muted(format!("Went to: {}", s.crumb)),
        pagination(s.page, 20)
            .key("kit-pages")
            .on_change(|app: &mut App, p| app.kit.page = p),
    ]
    .gap(14., Axis::Vertical)
    .align(Align::Center);
    let progress = vstack![
        steps(["Account", "Shipping", "Payment", "Review"], s.step),
        hstack![
            button("Back")
                .key("kit-step-back")
                .variant(ButtonVariant::Outline)
                .enabled(s.step > 0)
                .on_click(|app: &mut App| app.kit.step = app.kit.step.saturating_sub(1)),
            button("Continue")
                .key("kit-step-next")
                .variant(ButtonVariant::Primary)
                .enabled(s.step < 4)
                .on_click(|app: &mut App| app.kit.step = (app.kit.step + 1).min(4)),
        ]
        .gap(8., Axis::Horizontal),
    ]
    .gap(18., Axis::Vertical)
    .width(600.)
    .align(Align::Center);
    let events = vstack![timeline([
        TimelineItem::new("Order placed")
            .time("9:41")
            .description("We've received your order.")
            .icon(Icon::Check),
        TimelineItem::new("Packed").time("13:05").icon(Icon::Inbox),
        TimelineItem::new("Out for delivery")
            .time("Tomorrow")
            .description("Arrives between 10:00 and 12:00.")
            .icon(Icon::Send),
    ])]
    .width(420.);
    let empty = empty_state(
        Icon::Inbox,
        "No messages yet",
        "When someone writes to you, their messages will show up here.",
        [button("Compose")
            .key("kit-compose")
            .variant(ButtonVariant::Primary)
            .on_click(|_: &mut App| {})
            .into()],
    );
    let stats = grid([
        El::from(
            stat("Revenue", "$48,210")
                .delta("12.5%", true)
                .hint("vs last month"),
        ),
        stat("Subscribers", "2,318").delta("4.1%", true).into(),
        stat("Churn", "1.9%").delta("0.3%", false).into(),
    ])
    .columns(3)
    .gap(32., Axis::Both)
    .width(600.);
    let slides: Vec<El<App>> = [
        ("Design in Rust", "#6366F1", "#EC4899"),
        ("Ship native apps", "#0EA5E9", "#10B981"),
        ("Stay fast", "#F59E0B", "#EF4444"),
    ]
    .iter()
    .map(|(title, a, b)| {
        vstack![text(*title)
            .font_size(28.)
            .font_weight(700)
            .color("#FFFFFF")]
        .flow(Flow::Center)
        .background_gradient(Gradient::linear(135., [(0., *a), (1., *b)]))
        .into()
    })
    .collect();
    let slideshow = vstack![carousel(slides, s.slide)
        .key("kit-carousel")
        .height(220.)
        .on_change(|app: &mut App, i| app.kit.slide = i)]
    .width(520.);
    Doc {
        sections: vec![
            section(
                "show-avatar",
                "Avatar",
                "Pictures or initials on a colour derived from the name, with presence.",
                avatars,
                r#"avatar("Ada Lovelace").size(48.).presence(Presence::Online)
avatar_group(people.map(avatar), 4)"#,
            ),
            section(
                "show-alert",
                "Alert",
                "Inline callouts in four severities, with actions or a close button.",
                alerts,
                r#"alert("Build failed").severity(Severity::Error).description(..)
    .on_close(|app: &mut App| app.alert = false)"#,
            ),
            section(
                "show-skeleton",
                "Skeleton",
                "Pulsing placeholders while content loads.",
                skeletons,
                r#"skeleton(220., 14.)
skeleton_text(3, 320.)"#,
            ),
            section(
                "show-kbd",
                "Keyboard keys",
                "Key caps for shortcuts in text and menus.",
                keys,
                r#"kbd("⌘K")"#,
            ),
            section(
                "show-nav",
                "Breadcrumb and pagination",
                "Where you are, and how to move through pages.",
                nav,
                r#"breadcrumb([("home", "Home"), ("docs", "Docs")]).on_select(..)
pagination(app.page, 20).on_change(|app: &mut App, p| app.page = p)"#,
            ),
            section(
                "show-steps",
                "Steps",
                "Progress through a multi-step flow.",
                progress,
                r#"steps(["Account", "Shipping", "Payment", "Review"], app.step)"#,
            ),
            section(
                "show-timeline",
                "Timeline",
                "Events joined by a rail.",
                events,
                r#"timeline([TimelineItem::new("Order placed").time("9:41").icon(Icon::Check)])"#,
            ),
            section(
                "show-empty",
                "Empty state",
                "A friendly placeholder for views with nothing to show.",
                empty,
                r#"empty_state(Icon::Inbox, "No messages yet", "…", [compose_button])"#,
            ),
            section(
                "show-stat",
                "Stat",
                "Key metrics with change indicators.",
                stats,
                r#"stat("Revenue", "$48,210").delta("12.5%", true).hint("vs last month")"#,
            ),
            section(
                "show-carousel",
                "Carousel",
                "One slide at a time, with arrows and dots.",
                slideshow,
                r#"carousel(slides, app.slide).key("hero").on_change(|app: &mut App, i| app.slide = i)"#,
            ),
        ],
        api: vec![
            (
                "avatar(name)",
                ".image / .size / .presence / .square; avatar_group(list, max)",
            ),
            (
                "alert(title)",
                ".severity / .description / .action / .on_close",
            ),
            (
                "skeleton(w, h) / skeleton_text(lines, w)",
                "Pulsing placeholders.",
            ),
            ("kbd(keys)", "A key cap."),
            (
                "breadcrumb(items) / pagination(page, pages)",
                "Navigation aids.",
            ),
            (
                "steps(labels, current) / timeline(items)",
                "Progress and history.",
            ),
            (
                "empty_state(icon, title, text, actions)",
                "Nothing-here views.",
            ),
            ("stat(label, value)", ".delta(text, positive) / .hint"),
            (
                "carousel(slides, index)",
                ".height / .wrap_around / .on_change",
            ),
            (
                "image_view(Option<&Image>, w, h)",
                "An image or a placeholder.",
            ),
        ],
    }
}

// -------------------------------------------------------------- Rich text

pub fn rich_text_doc(app: &App) -> Doc {
    let runs = rich_text([
        span("Rich text mixes "),
        span("bold").bold(),
        span(", "),
        span("italic").italic(),
        span(", "),
        span("inline code").code(),
        span(", "),
        span("colour").color(ColorToken::Primary),
        span(", "),
        span("highlights").background(ColorToken::Warning.alpha(30)),
        span(", "),
        span("underline").underline(),
        span(" and "),
        span("strikethrough").strikethrough(),
        span(" in one paragraph."),
    ])
    .font_size(15.)
    .line_height(1.6)
    .width(560.);
    let paragraph = |align: TextAlign, lines: u16| {
        rich_text([
            span("Layout treats the whole paragraph as one text: "),
            span("runs wrap across lines").bold(),
            span(", keep their styles where they break, and "),
            span("max_lines").code(),
            span(" truncates with an ellipsis after the last run that fits. "),
            span("Alignment").italic(),
            span(" applies to every line."),
        ])
        .font_size(14.)
        .line_height(1.55)
        .text_align(align)
        .max_lines(lines)
        .width(260.)
    };
    let wrapping = hstack![
        paragraph(TextAlign::Start, 0),
        paragraph(TextAlign::Center, 0),
        paragraph(TextAlign::Start, 2),
    ]
    .gap(24., Axis::Horizontal)
    .wrap(true);
    let links = vstack![
        rich_text([
            span("Links are runs too: read the "),
            span("getting started guide").link("docs/getting-started.md"),
            span(", browse the "),
            span("components").link("docs/components.md"),
            span(" or open "),
            span("the repository").link("https://github.com/danieldear/volt-ui-kit"),
            span(". They underline on hover and report their target."),
        ])
        .key("rich-links-text")
        .font_size(15.)
        .line_height(1.6)
        .on_link(|app: &mut App, target| app.kit.last_link = Some(target)),
        muted(match &app.kit.last_link {
            Some(target) => format!("Clicked: {target}"),
            None => "Click a link.".into(),
        }),
    ]
    .gap(10., Axis::Vertical)
    .width(560.);
    let markdown = vstack![
        text("Install").font_size(20.).font_weight(700),
        rich_text([
            span("Add "),
            span("volt-ui-kit").code(),
            span(" with the "),
            span("native-gpu").code(),
            span(" feature, then call "),
            span("Application::new").code(),
            span(". The "),
            span("Getting started").bold(),
            span(" guide walks through a first window; "),
            span("nothing else is required").italic(),
            span("."),
        ])
        .font_size(15.)
        .line_height(1.6),
        rich_text([
            span("Note: ").bold().color(ColorToken::Info),
            span("the minimum Rust version is now "),
            span("1.89").bold(),
            span(" (it was "),
            span("1.87").strikethrough().color(ColorToken::Muted),
            span(")."),
        ])
        .font_size(14.),
    ]
    .gap(10., Axis::Vertical)
    .width(560.);
    Doc {
        sections: vec![
            section(
                "rich-runs",
                "Styled runs",
                "Each span can change weight, slant, font, colour, background or decoration. Unset properties inherit the text's style.",
                runs,
                r#"rich_text([
    span("Rich text mixes "),
    span("bold").bold(),
    span("inline code").code(),
    span("colour").color(ColorToken::Primary),
    span("highlights").background(ColorToken::Warning.alpha(30)),
    span("strikethrough").strikethrough(),
])
.font_size(15.)
.line_height(1.6)"#,
            ),
            section(
                "rich-wrapping",
                "Wrapping, alignment and truncation",
                "The paragraph wraps as one text: start-aligned, centred, and cut to two lines.",
                wrapping,
                r#"rich_text([span("Layout treats "), span("runs wrap").bold(), span("max_lines").code()])
    .text_align(TextAlign::Center)
    .max_lines(2)
    .width(260.)"#,
            ),
            section(
                "rich-links",
                "Links",
                "Give a run a target with .link(..) and handle clicks on the text with .on_link(..).",
                links,
                r#"rich_text([
    span("Read the "),
    span("guide").link("docs/getting-started.md"),
    span(" or "),
    span("the repository").link("https://github.com/danieldear/volt-ui-kit"),
])
.on_link(|app: &mut App, target| app.open(target))"#,
            ),
            section(
                "rich-markdown",
                "Inline Markdown",
                "The building block for rendering Markdown paragraphs: code spans, emphasis and notes.",
                markdown,
                r#"rich_text([
    span("Add "),
    span("volt-ui-kit").code(),
    span(", then call "),
    span("Application::new").code(),
    span("; "),
    span("nothing else is required").italic(),
])"#,
            ),
        ],
        api: vec![
            ("rich_text(spans)", "One wrapping paragraph from spans; takes every text modifier."),
            ("span(text)", "A run; plain strings convert too."),
            (".bold() / .weight(w)", "Weight 700, or 100–900 in steps of 100."),
            (".italic()", "Italic style."),
            (".code()", "Monospace on a subtle rounded background."),
            (".family(name)", "Any installed family, or monospace / serif / sans-serif."),
            (".color(c) / .background(c)", "Hex or theme tokens; backgrounds are rounded chips."),
            (".underline() / .strikethrough()", "Decorations in the run's colour."),
            (".link(target) + .on_link(f)", "Clickable runs: pointer cursor, hover underline, target reported to f."),
            (".size(scale)", "Font size relative to the text; .code() uses 0.88."),
        ],
    }
}

// ----------------------------------------------------------------- Charts

/// Minutes after 23:00 as a clock time, for the timeline demo.
fn clock(minutes: f32) -> String {
    let m = (23. * 60. + minutes) as u32 % (24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}
fn flip(current: Option<usize>, i: usize) -> Option<usize> {
    if current == Some(i) {
        None
    } else {
        Some(i)
    }
}
/// A gauge that sweeps in, a dashed ring, slices, a glowing stroke and a
/// gradient card: the canvas features the plots are built from.
fn canvas_demo(revision: u64) -> El<App> {
    let sweep = Gradient::linear(90., [(0., "#22D3EE"), (1., "#A78BFA")]);
    let gauge: Vec<Canvas> = (1..=28)
        .map(|i| {
            let t = 1. - (1. - i as f32 / 28.).powi(3);
            let mut c = Canvas::default();
            c.stroke_with(
                VectorPath::arc(70., 70., 52., -120., 240.),
                ColorToken::Border,
                StrokeStyle::new(12.).round(),
            );
            c.stroke_gradient(
                VectorPath::arc(70., 70., 52., -120., 240. * 0.72 * t),
                sweep.clone(),
                StrokeStyle::new(12.).round(),
            );
            c
        })
        .collect();
    let shapes = canvas(|c| {
        c.stroke_with(
            VectorPath::circle(60., 70., 46.),
            ColorToken::Muted,
            StrokeStyle::new(2.).round().dash([0., 7.]),
        );
        for (i, color) in ["#F59E0B", "#10B981", "#6366F1"].iter().enumerate() {
            c.fill(
                VectorPath::sector(60., 70., 36., 20., i as f32 * 120. + 4., 112.),
                *color,
            );
        }
        let wave = (0..=24).fold(VectorPath::new().move_to(130., 90.), |p, i| {
            let x = 130. + i as f32 * 5.;
            p.line_to(x, 70. + (i as f32 * 0.6).sin() * 22.)
        });
        c.glow_stroke(wave, "#4C9BFF", StrokeStyle::new(2.5).round(), 1.);
        c.fill_gradient(
            VectorPath::rounded_rectangle(270., 30., 90., 80., 16.),
            Gradient::linear(135., [(0., "#F472B6"), (1., "#6366F1")]),
        );
    });
    hstack![
        canvas_frames_once(gauge, 24, revision)
            .key("canvas-gauge")
            .width(140.)
            .height(140.),
        shapes.width(380.).height(140.),
    ]
    .gap(20., Axis::Horizontal)
    .into()
}
pub fn charts_doc(app: &App) -> Doc {
    let s = &app.kit;
    let quarters = ["Q1", "Q2", "Q3", "Q4"];
    let picked = s.chart_pick.filter(|i| *i < 4);
    let interactive = vstack![
        stacked_bar_chart(
            quarters,
            [
                ("Product", vec![120., 160., 190., 240.]),
                ("Services", vec![80., 90., 120., 130.]),
            ],
        )
        .key("chart-demo")
        .size(560., 240.)
        .selected(picked)
        .on_select(|app: &mut App, i| {
            app.kit.chart_pick = if app.kit.chart_pick == Some(i) {
                None
            } else {
                Some(i)
            };
        }),
        muted(match picked {
            Some(i) => format!("Selected {} · click it again to clear", quarters[i]),
            None =>
                "Hover a column for its values; click to select it. Tab and Enter work too.".into(),
        }),
    ]
    .gap(10., Axis::Vertical);
    let visits = [12., 18., 14., 22., 30., 26., 34., 41., 38., 47., 52., 49.];
    let sparks = hstack![
        vstack![
            stat("Visitors", "4,870").delta("8%", true),
            sparkline(&visits, 180., 44.),
        ]
        .gap(8., Axis::Vertical),
        vstack![
            stat("Errors", "23").delta("31%", false),
            sparkline(&[9., 7., 8., 5., 6., 4., 5., 3., 2., 3.], 180., 44.),
        ]
        .gap(8., Axis::Vertical),
    ]
    .gap(48., Axis::Horizontal);
    let bars = bar_chart(
        [
            ("Mon", 32.),
            ("Tue", 45.),
            ("Wed", 28.),
            ("Thu", 61.),
            ("Fri", 54.),
            ("Sat", 18.),
            ("Sun", 12.),
        ],
        560.,
        220.,
    );
    let lines = line_chart(
        [
            ("Desktop", vec![30., 42., 38., 55., 61., 58., 72., 80.]),
            ("Mobile", vec![12., 18., 26., 24., 35., 47., 52., 64.]),
        ],
        560.,
        220.,
    );
    let hierarchy_nodes = vec![
        HierarchyNode::new("root", "Projects", 100, None),
        HierarchyNode::new("rust", "Rust", 60, Some(0)),
        HierarchyNode::new("build", "Build output", 40, Some(1)),
        HierarchyNode::new("source", "Source", 20, Some(1)),
        HierarchyNode::new("web", "Web", 40, Some(0)),
    ];
    let hierarchy = vstack![
        icicle_chart(hierarchy_nodes.clone())
            .key("catalog-icicle")
            .size(560., 180.)
            .on_select(|app: &mut App, key| app.kit.ran = format!("Hierarchy: {key}")),
        treemap_chart(hierarchy_nodes)
            .key("catalog-treemap")
            .size(560., 180.)
            .on_select(|app: &mut App, key| app.kit.ran = format!("Hierarchy: {key}")),
        muted(if app.kit.ran.starts_with("Hierarchy:") {
            app.kit.ran.clone()
        } else {
            "Click a tile or use Tab and Enter".into()
        }),
    ]
    .gap(16., Axis::Vertical);
    let weeks: Vec<String> = (1..=12).map(|w| format!("W{w}")).collect();
    let plot = vstack![
        line_plot([
            (
                "Resting",
                vec![
                    58.,
                    57.,
                    59.,
                    f32::NAN,
                    f32::NAN,
                    61.,
                    60.,
                    59.,
                    58.,
                    57.,
                    58.,
                    56.
                ]
            ),
            (
                "Asleep",
                vec![
                    52.,
                    51.,
                    53.,
                    52.,
                    f32::NAN,
                    54.,
                    53.,
                    52.,
                    51.,
                    50.,
                    51.,
                    50.
                ]
            ),
        ])
        .key("plot-demo")
        .size(560., 270.)
        .x_labels(weeks)
        .guide(55., "55 bpm")
        .area(true)
        .glow(true)
        .readout(true)
        .animate(s.draw_in)
        .value_format(|v| format!("{v:.0} bpm"))
        .selected(s.plot_pick)
        .on_select(|app: &mut App, i| app.kit.plot_pick = flip(app.kit.plot_pick, i)),
        hstack![button("Draw in again")
            .key("plot-replay")
            .variant(ButtonVariant::Outline)
            .on_click(|app: &mut App| app.kit.draw_in += 1)],
    ]
    .gap(10., Axis::Vertical);
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let ranges = range_chart([
        ValueRange::new(112., 128.).mid(121.),
        ValueRange::new(110., 131.).mid(119.),
        ValueRange::new(115., 126.).mid(120.),
        ValueRange::new(f32::NAN, f32::NAN),
        ValueRange::new(108., 124.).mid(117.),
        ValueRange::new(111., 133.).mid(123.),
        ValueRange::new(109., 127.).mid(118.),
    ])
    .key("range-demo")
    .size(560., 230.)
    .x_labels(days)
    .readout(true)
    .animate(s.draw_in)
    .selected(s.range_pick)
    .on_select(|app: &mut App, i| app.kit.range_pick = flip(app.kit.range_pick, i));
    let stages = timeline_chart(
        [
            ("Awake", "#F59E0B"),
            ("REM", "#A5B4FC"),
            ("Light", "#818CF8"),
            ("Deep", "#4F46E5"),
        ],
        [
            (0, 0., 14.),
            (2, 14., 40.),
            (3, 40., 95.),
            (2, 95., 120.),
            (1, 120., 142.),
            (2, 142., 170.),
            (3, 170., 215.),
            (2, 215., 250.),
            (0, 250., 256.),
            (2, 256., 290.),
            (1, 290., 325.),
            (2, 325., 370.),
            (3, 370., 395.),
            (2, 395., 430.),
            (1, 430., 470.),
            (0, 470., 480.),
        ],
    )
    .key("timeline-demo")
    .reference(245.)
    .size(560., 190.)
    .domain(0., 480.)
    .x_labels(["23:00", "01:00", "03:00", "05:00", "07:00"])
    .value_format(clock)
    .readout(true)
    .animate(s.draw_in)
    .selected(s.span_pick)
    .on_select(|app: &mut App, i| app.kit.span_pick = flip(app.kit.span_pick, i));
    Doc {
        sections: vec![
            section(
                "chart-plot",
                "Line plot",
                "Built for real readings: a missing value leaves a gap instead of dropping to zero, dashed guides mark reference values, and lines can glow over a soft area. It draws in once per data revision (not on every visit), and .readout(true) writes the tapped point above the plot, for touch screens where tooltips don't show.",
                plot,
                r#"line_plot([("Resting", resting), ("Asleep", asleep)])   // NaN = no reading
    .key("heart").x_labels(weeks)
    .guide(55., "55 bpm").area(true).glow(true)
    .animate(app.data_revision)       // draws in once per revision
    .readout(true)                    // tap to read, on touch screens too
    .selected(app.week)
    .on_select(|app: &mut App, i| app.week = Some(i))"#,
            ),
            section(
                "chart-range",
                "Range chart",
                "Lowest to highest per column, with a dot for the middle value: daily blood pressure, temperature or prices without open and close. Ranges grow from their middle as they draw in.",
                ranges,
                r#"range_chart(days.iter().map(|d| ValueRange::new(d.low, d.high).mid(d.median)))
    .key("pressure").x_labels(labels).readout(true).animate(app.revision)"#,
            ),
            section(
                "chart-timeline",
                "Timeline",
                "States over time, one lane each, joined where one follows another: sleep stages, a device's modes, a pipeline's steps. Times are in your own units; value_format says how they read.",
                stages,
                r##"timeline_chart(
    [("Awake", "#F59E0B"), ("REM", "#A5B4FC"), ("Light", "#818CF8"), ("Deep", "#4F46E5")],
    spans,                            // (lane, start, end)
)
.domain(0., 480.).x_labels(["23:00", "01:00", "03:00", "05:00", "07:00"])
.value_format(clock).readout(true).animate(app.revision)"##,
            ),
            section(
                "chart-events",
                "Independent lanes and events",
                "Intervals show duration. Equal endpoints make selectable point events. The reference line is supplied by the caller. Select a mark for its readout.",
                timeline_chart(
                    [("Queue", "#B88734"), ("Build", "#418E94"), ("Release", "#6579BE")],
                    [(0, 10., 10.), (1, 12., 48.), (2, 52., 52.)],
                )
                .key("pipeline-events").connectors(false)
                .domain(0., 60.).reference(38.).size(560., 176.)
                .x_labels(["0 min", "15 min", "30 min", "45 min", "60 min"])
                .readout(true).selected(s.event_pick)
                .on_select(|app: &mut App,i|app.kit.event_pick=flip(app.kit.event_pick,i)),
                r##"timeline_chart([("Queue", "#B88734"), ("Build", "#418E94"), ("Release", "#6579BE")],
    [(0, 10., 10.), (1, 12., 48.), (2, 52., 52.)])
    .key("pipeline-events").connectors(false).domain(0., 60.).reference(38.)
    .readout(true).selected(app.event_pick)
    .on_select(|app: &mut App, i| app.event_pick = Some(i))"##,
            ),
            section(
                "chart-flow",
                "Workflow and compact readouts",
                "Select a stage to inspect its identifier. State words and a labelled legend reinforce each colour. These examples describe a build queue.",
                vstack![
                    flow_graph(
                        [flow_node("queue", "Queue").detail("4 jobs"),
                         flow_node("build", "Build").column(1).state(NodeState::Active).detail("8 workers"),
                         flow_node("release", "Release").column(2).state(NodeState::Off)],
                        [flow_edge("queue","build").state(EdgeState::Active),
                         flow_edge("build","release").state(EdgeState::Off)],
                    ).key("build-flow").size(480., 88.)
                    .selected(s.stage_pick.clone())
                    .on_select(|app: &mut App, id| app.kit.stage_pick = Some(id)),
                    key_values([("Selected stage", s.stage_pick.as_deref().unwrap_or("None"))]),
                    hstack![
                        status_dot("Workers online", "#418E94", false),
                        text("08 / 12").tabular_figures(true)
                    ].gap(10., Axis::Horizontal),
                    allocation_bar([
                        share("Busy", 8., "#418E94").value("8"),
                        share("Free", 4., "#6579BE").value("4"),
                    ]).key("worker-capacity"),
                ].gap(10., Axis::Vertical),
                r##"flow_graph([flow_node("a", "Queue"), flow_node("b", "Build").column(1)],
    [flow_edge("a", "b").state(EdgeState::Active)])
    .key("job-flow").size(330., 88.).selected(app.stage.clone())
    .on_select(|app: &mut App, id| app.stage = Some(id));
key_values([("Selected", app.stage.as_deref().unwrap_or("None"))]);
status_dot("Workers online", "#418E94", false);
text("08 / 12").tabular_figures(true);
allocation_bar([share("Busy", 8., "#418E94").value("8"),
                share("Free", 4., "#6579BE").value("4")]);"##,
            ),
            section(
                "chart-canvas",
                "Drawing your own",
                "The canvas the plots are drawn on: arcs and ring slices (0° at 12 o'clock, clockwise), round caps and dashes, gradient fills and strokes, glows, and frames that play once per revision.",
                canvas_demo(s.draw_in),
                r##"c.stroke_with(VectorPath::arc(70., 70., 52., -120., 240.), ColorToken::Border,
    StrokeStyle::new(12.).round());
c.stroke_gradient(VectorPath::arc(70., 70., 52., -120., 240. * t),
    Gradient::linear(90., [(0., "#22D3EE"), (1., "#A78BFA")]), StrokeStyle::new(12.).round());
c.fill(VectorPath::sector(60., 70., 36., 20., 0., 112.), "#F59E0B");
c.stroke_with(VectorPath::circle(60., 70., 46.), ColorToken::Muted,
    StrokeStyle::new(2.).round().dash([0., 7.]));          // dots
c.glow_stroke(wave, "#4C9BFF", StrokeStyle::new(2.5).round(), 1.);
c.fill_gradient(VectorPath::rounded_rectangle(270., 30., 90., 80., 16.), gradient);
canvas_frames_once(frames, 24, app.revision)            // a draw-in per revision"##,
            ),
            section("chart-hierarchy", "Hierarchy explorer", "Icicle depth bands and squarified treemap tiles. Inclusive values, exact tooltips and native keyboard/click activation.", hierarchy,
                r#"icicle_chart(nodes.clone()).key("folders").size(560., 180.)
    .on_select(|app: &mut App, key| app.selected_folder = key);
treemap_chart(nodes).key("space").size(560., 180.);"#),

            section(
                "chart-interactive",
                "Interactive charts",
                "Give a chart a key for value tooltips on hover or focus; add selected/on_select for clicks. Area, candlestick, donut and stacked-bar charts all work this way.",
                interactive,
                r#"stacked_bar_chart(["Q1", "Q2", "Q3", "Q4"], series)
    .key("revenue")                 // tooltips + focusable points
    .selected(app.quarter)
    .on_select(|app: &mut App, i| app.quarter = Some(i))"#,
            ),
            section(
                "chart-spark",
                "Sparkline",
                "A compact trend beside a number.",
                sparks,
                r#"sparkline(&visits, 180., 44.)"#,
            ),
            section(
                "chart-bar",
                "Bar chart",
                "Labelled bars from zero with light gridlines.",
                bars,
                r#"bar_chart([("Mon", 32.), ("Tue", 45.), ...], 560., 220.)"#,
            ),
            section(
                "chart-line",
                "Line chart",
                "Several series on one scale, with a legend.",
                lines,
                r#"line_chart([("Desktop", desktop), ("Mobile", mobile)], 560., 220.)"#,
            ),
        ],
        api: vec![
            ("sparkline(values, w, h)", "Trend line with a soft fill."),
            (
                "bar_chart(bars, w, h)",
                "(label, value) pairs; negative values hang below zero.",
            ),
            (
                "line_chart(series, w, h)",
                "(name, values) series in theme colours.",
            ),
            (
                ".key(k) / .selected(i) / .on_select(f)",
                "Area, candlestick, donut, stacked bars, line plots, ranges and timelines: tooltips, keyboard and click selection.",
            ),
            (
                "line_plot(series)",
                "Gaps for NaN, .guide(v, label), .area, .glow, .points, .range, .colors, .readout, .animate(revision).",
            ),
            (
                "range_chart(columns)",
                "ValueRange::new(low, high).mid(m) per column; .color, .range, .readout, .animate.",
            ),
            (
                "flow_graph(nodes, edges)",
                "Stable stage IDs, .column(n), .state, .key, .size, .selected and .on_select.",
            ),
            (
                "allocation_bar / status_dot / key_values",
                "Weighted shares with labels, named state, formatted inspector rows. Use .tabular_figures(true) on numeric text.",
            ),
            (
                "timeline_chart(lanes, spans)",
                "(name, colour) lanes and (lane, start, end) spans; equal endpoints mark events; .domain, .reference, .connectors, .value_format, .readout, .animate.",
            ),
            (
                "VectorPath::arc / sector / rounded_rectangle / trimmed",
                "Clockwise arcs and ring slices, capsules, and partial paths for draw-ins.",
            ),
            (
                "Canvas::stroke_with / fill_gradient / stroke_gradient / glow_stroke",
                "StrokeStyle caps, joins and dashes; gradient paint over the path's bounds; soft halos.",
            ),
            (
                "canvas_frames_once(frames, ms, revision)",
                "A frame sequence that plays once per revision and key, not on every visit.",
            ),
        ],
    }
}

// --------------------------------------------------------------- Utilities

pub fn utilities_doc() -> Doc {
    let tile = |label: &str, colour: ColorToken| -> El<App> {
        vstack![text(label.to_owned()).font_size(13.).font_weight(600)]
            .flow(Flow::Center)
            .height(56.)
            .rounded(8.)
            .background(colour.alpha(16))
            .border_color(colour.alpha(40))
            .border_width(1.)
            .into()
    };
    let grid_demo = grid([
        tile("1", ColorToken::Primary),
        vstack![tile("span 2", ColorToken::Accent)]
            .column_span(2)
            .into(),
        tile("4", ColorToken::Primary),
        tile("5", ColorToken::Primary),
        tile("6", ColorToken::Primary),
    ])
    .columns(3)
    .gap(10., Axis::Both)
    .width(560.);
    let wrap_demo = hstack(
        [
            "Rust",
            "Desktop",
            "GPU",
            "Accessibility",
            "Vello",
            "Typography",
            "Animation",
            "Themes",
            "Native menus",
            "Drag and drop",
        ]
        .iter()
        .map(|t| El::from(badge(*t).rounded(Rounding::Full)))
        .collect::<Vec<_>>(),
    )
    .wrap(true)
    .gap(8., Axis::Both)
    .width(420.);
    let justify_demo = vstack(
        [
            (Justify::Start, "start"),
            (Justify::Center, "center"),
            (Justify::SpaceBetween, "between"),
            (Justify::SpaceEvenly, "evenly"),
        ]
        .into_iter()
        .map(|(j, name)| {
            hstack![
                caption(name).width(64.),
                hstack![
                    vstack![]
                        .width(36.)
                        .height(20.)
                        .rounded(4.)
                        .background(ColorToken::Primary),
                    vstack![]
                        .width(36.)
                        .height(20.)
                        .rounded(4.)
                        .background(ColorToken::Primary),
                    vstack![]
                        .width(36.)
                        .height(20.)
                        .rounded(4.)
                        .background(ColorToken::Primary),
                ]
                .justify(j)
                .flex(1.)
                .padding(6., Edge::All)
                .rounded(6.)
                .border_color(ColorToken::Border)
                .border_width(1.)
                .border_style(BorderStyle::Dashed),
            ]
            .gap(12., Axis::Horizontal)
            .align(Align::Center)
            .into()
        })
        .collect::<Vec<_>>(),
    )
    .gap(8., Axis::Vertical)
    .width(520.);
    let type_demo = vstack![
        text("UPPERCASE TRACKING")
            .uppercase()
            .letter_spacing(0.12)
            .font_size(12.)
            .font_weight(600),
        text("Centred, relaxed line height for a short paragraph of text that wraps.")
            .text_align(TextAlign::Center)
            .line_height(1.6)
            .max_width(360.),
        text("A very long single line that will be truncated with an ellipsis at the end")
            .truncate()
            .max_width(320.),
        hstack![
            text("Underline").underline(true),
            text("Strikethrough")
                .strikethrough(true)
                .color(ColorToken::Muted),
        ]
        .gap(16., Axis::Horizontal),
    ]
    .gap(12., Axis::Vertical)
    .align(Align::Center);
    let style_demo = hstack![
        vstack![]
            .width(120.)
            .height(80.)
            .rounded(12.)
            .background_gradient(Gradient::linear(135., [(0., "#6366F1"), (1., "#EC4899")])),
        vstack![]
            .width(120.)
            .height(80.)
            .rounded(12.)
            .background_gradient(Gradient::radial(
                [0.3, 0.3],
                [(0., "#FDE68A"), (1., "#F97316")]
            )),
        vstack![muted("dashed")]
            .flow(Flow::Center)
            .width(120.)
            .height(80.)
            .rounded(12.)
            .border_color(ColorToken::Border)
            .border_width(2.)
            .border_style(BorderStyle::Dashed),
        vstack![muted("bottom only")]
            .flow(Flow::Center)
            .width(120.)
            .height(80.)
            .border_sides(Sides::BOTTOM)
            .border_color(ColorToken::Primary)
            .border_width(3.),
    ]
    .gap(14., Axis::Horizontal);
    let motion_demo = hstack![
        vstack![icon(Icon::Bolt).size(26.).color(ColorToken::Primary)]
            .flow(Flow::Center)
            .width(72.)
            .height(72.)
            .rounded(16.)
            .background(ColorToken::Primary.alpha(10))
            .ambient(Ambient::float(0., -6.).period_ms(2400)),
        vstack![icon(Icon::Refresh).size(26.)]
            .flow(Flow::Center)
            .width(72.)
            .height(72.)
            .ambient(Ambient::spin().period_ms(2000)),
        button("Hover me")
            .key("kit-lift")
            .variant(ButtonVariant::Outline)
            .cursor(Cursor::Pointer)
            .on_click(|_: &mut App| {})
            .hover_style(|s| s
                .offset(0., -3.)
                .shadow(volt_ui_kit::ui::tokens::shadow::md())),
    ]
    .gap(24., Axis::Horizontal)
    .align(Align::Center);
    Doc {
        sections: vec![
            section(
                "util-grid",
                "Grid",
                "Fixed or auto-fit columns; children can span several.",
                grid_demo,
                r#"grid(tiles).columns(3).gap(10., Axis::Both)
vstack![wide].column_span(2)"#,
            ),
            section(
                "util-wrap",
                "Wrapping rows",
                "Items flow onto the next line when the row is full.",
                wrap_demo,
                r#"hstack(badges).wrap(true).gap(8., Axis::Both)"#,
            ),
            section(
                "util-justify",
                "Justify",
                "Distribute free space along the main axis.",
                justify_demo,
                r#"hstack(items).justify(Justify::SpaceBetween)"#,
            ),
            section(
                "util-type",
                "Typography",
                "Alignment, line height, truncation, case, tracking and decoration.",
                type_demo,
                r#"text(..).uppercase().letter_spacing(0.12)
text(..).text_align(TextAlign::Center).line_height(1.6)
text(..).truncate()"#,
            ),
            section(
                "util-style",
                "Gradients and borders",
                "Linear and radial gradients, dashed borders and single sides.",
                style_demo,
                r##"vstack![].background_gradient(Gradient::linear(135., [(0., "#6366F1"), (1., "#EC4899")]))
vstack![].border_style(BorderStyle::Dashed)
vstack![].border_sides(Sides::BOTTOM)"##,
            ),
            section(
                "util-motion",
                "Ambient motion and hover lift",
                "Float, spin and pulse loops; offsets animate on hover without moving hit targets.",
                motion_demo,
                r#"vstack![..].ambient(Ambient::float(0., -6.).period_ms(2400))
button(..).hover_style(|s| s.offset(0., -3.).shadow(volt_ui_kit::ui::tokens::shadow::md()))"#,
            ),
        ],
        api: vec![
            (
                "grid(children)",
                ".columns(n) / .min_column_width(px); child .column_span(n)",
            ),
            (
                ".wrap(true) / .justify(Justify::…)",
                "Row wrapping and distribution.",
            ),
            (
                ".min_width / .max_width / .width_fraction / .aspect_ratio",
                "Sizing constraints.",
            ),
            (
                ".text_align / .line_height / .max_lines / .truncate",
                "Text layout.",
            ),
            (
                ".uppercase / .letter_spacing / .underline / .strikethrough",
                "Text style.",
            ),
            (
                ".background_gradient(Gradient::linear | radial)",
                "Gradient fills.",
            ),
            (
                ".border_style / .border_sides",
                "Dashed, dotted and single-side borders.",
            ),
            (
                ".offset / .ambient / .cursor",
                "Motion and pointer affordances.",
            ),
            (
                "tokens::{space, radius, text_size, shadow, motion}",
                "Design scales.",
            ),
        ],
    }
}

// ------------------------------------------------------------ Theme editor

fn editing_dark(app: &App) -> bool {
    app.mode == ThemeMode::Dark
}
/// Change the palette being edited, starting a custom theme from the current
/// preset (both modes) the first time.
fn edit_palette(app: &mut App, f: impl FnOnce(&mut Palette)) {
    let dark = editing_dark(app);
    let mut custom = app.custom_palettes.clone().unwrap_or_else(|| {
        let mut light = super::preset_palette(app, false);
        let mut dark_p = super::preset_palette(app, true);
        light.name = "Custom".into();
        dark_p.name = "Custom".into();
        [light, dark_p]
    });
    f(&mut custom[usize::from(dark)]);
    app.custom_palettes = Some(custom);
}
fn grade(ratio: f32) -> (&'static str, Severity) {
    if ratio >= 7. {
        ("AAA", Severity::Success)
    } else if ratio >= 4.5 {
        ("AA", Severity::Success)
    } else if ratio >= 3. {
        ("AA large", Severity::Warning)
    } else {
        ("Fail", Severity::Error)
    }
}
fn grade_badge(ratio: f32) -> El<App> {
    let (label, severity) = grade(ratio);
    let tint = match severity {
        Severity::Success => ColorToken::Success,
        Severity::Warning => ColorToken::Warning,
        _ => ColorToken::Error,
    };
    hstack![text(format!("{ratio:.1}:1 · {label}"))
        .font_size(11.)
        .font_weight(600)
        .color(tint)]
    .padding(8., Edge::Horizontal)
    .height(22.)
    .align(Align::Center)
    .rounded(Rounding::Full)
    .background(tint.alpha(12))
    .into()
}

pub fn theme_editor_doc(app: &App) -> Doc {
    let dark = editing_dark(app);
    let palette = super::effective_palette(app, dark);
    let selected = app.kit.theme_role;
    let groups: [(&str, &[ColorToken]); 3] = [
        (
            "Surfaces & text",
            &[
                ColorToken::Base100,
                ColorToken::Base200,
                ColorToken::Base300,
                ColorToken::BaseContent,
                ColorToken::Muted,
                ColorToken::Border,
            ],
        ),
        (
            "Brand",
            &[
                ColorToken::Primary,
                ColorToken::PrimaryContent,
                ColorToken::Secondary,
                ColorToken::SecondaryContent,
                ColorToken::Accent,
                ColorToken::AccentContent,
                ColorToken::Neutral,
                ColorToken::NeutralContent,
            ],
        ),
        (
            "Status",
            &[
                ColorToken::Info,
                ColorToken::InfoContent,
                ColorToken::Success,
                ColorToken::SuccessContent,
                ColorToken::Warning,
                ColorToken::WarningContent,
                ColorToken::Error,
                ColorToken::ErrorContent,
            ],
        ),
    ];
    let mut roles: Vec<El<App>> = Vec::new();
    for (title, tokens) in groups {
        roles.push(caption(title.to_uppercase()).letter_spacing(0.06).into());
        for &token in tokens {
            let value = hex(palette.color(token));
            let active = token == selected;
            let row = zstack![
                button("")
                    .key(format!("role-{}", token.name()))
                    .accessible_label(format!("Edit {}", token.name()))
                    .variant(ButtonVariant::Ghost)
                    .height(34.)
                    .background(if active {
                        ColorToken::BaseContent.alpha(8)
                    } else {
                        String::from("#00000000")
                    })
                    .on_click(move |app: &mut App| app.kit.theme_role = token),
                hstack![
                    vstack![]
                        .width(18.)
                        .height(18.)
                        .rounded(5.)
                        .background(value.clone())
                        .border_color(ColorToken::BaseContent.alpha(15))
                        .border_width(1.),
                    text(token.name())
                        .font_size(13.)
                        .font_weight(if active { 600 } else { 400 })
                        .flex(1.),
                    text(value)
                        .font_size(12.)
                        .font_family("SF Mono")
                        .color(ColorToken::Muted),
                ]
                .key(format!("role-{}-label", token.name()))
                .gap(10., Axis::Horizontal)
                .align(Align::Center)
                .padding(10., Edge::Horizontal)
                .scroll_passthrough(true),
            ]
            .key(format!("role-{}-row", token.name()))
            .align(Align::Stretch)
            .height(34.);
            roles.push(row.into());
        }
    }
    let role_list = vstack(roles)
        .key("theme-roles")
        .gap(2., Axis::Vertical)
        .width(300.);
    let pair = selected.content_pair();
    let (bg, fg) = (palette.color(selected), palette.color(pair));
    let ratio = contrast_ratio(bg, fg);
    let editor = vstack![
        hstack![
            text(selected.name()).font_size(18.).font_weight(600),
            spacer(),
            grade_badge(ratio),
        ]
        .align(Align::Center),
        muted(format!("Contrast against {}", pair.name())),
        // A live sample of this role with its paired role on top.
        hstack![text("Aa  The quick brown fox")
            .font_size(15.)
            .font_weight(500)
            .color(hex(fg))]
        .key("role-sample")
        .height(52.)
        .padding(16., Edge::Horizontal)
        .align(Align::Center)
        .rounded(10.)
        .background(hex(bg))
        .border_color(ColorToken::Border)
        .border_width(1.),
        color_picker(hex(bg))
            .key("theme-picker")
            .on_change(move |app: &mut App, value| {
                if let Some(c) = parse_hex(&value) {
                    edit_palette(app, |p| p.set(selected, c));
                }
            }),
    ]
    .key("theme-editor-panel")
    .gap(12., Axis::Vertical)
    .width(320.);
    let controls = hstack![
        segmented_control([(false, "Light"), (true, "Dark")])
            .key("theme-mode")
            .selected(dark)
            .on_select(|app: &mut App, dark| {
                app.mode = if dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                }
            }),
        muted(if app.custom_palettes.is_some() {
            "Editing your custom theme (both modes are kept)"
        } else {
            "Editing starts a custom theme from the current preset"
        }),
        spacer(),
        button("Reset to preset")
            .key("theme-reset")
            .variant(ButtonVariant::Outline)
            .enabled(app.custom_palettes.is_some())
            .on_click(|app: &mut App| app.custom_palettes = None),
    ]
    .gap(12., Axis::Horizontal)
    .align(Align::Center)
    .width(640.);
    let workspace = vstack![
        controls,
        hstack![role_list, editor].gap(28., Axis::Horizontal),
    ]
    .gap(18., Axis::Vertical);
    // Every role in use: the whole Catalog is already re-themed live.
    let preview = vstack![
        hstack![
            button("Primary")
                .key("tp-primary")
                .variant(ButtonVariant::Primary)
                .on_click(|_: &mut App| {}),
            button("Neutral")
                .key("tp-neutral")
                .on_click(|_: &mut App| {}),
            button("Soft")
                .key("tp-soft")
                .variant(ButtonVariant::Soft)
                .on_click(|_: &mut App| {}),
            button("Outline")
                .key("tp-outline")
                .variant(ButtonVariant::Outline)
                .on_click(|_: &mut App| {}),
            button("Delete")
                .key("tp-danger")
                .variant(ButtonVariant::Danger)
                .on_click(|_: &mut App| {}),
        ]
        .gap(8., Axis::Horizontal),
        hstack![
            badge("Neutral"),
            badge("Primary")
                .background(ColorToken::Primary)
                .color(ColorToken::PrimaryContent),
            badge("Secondary")
                .background(ColorToken::Secondary)
                .color(ColorToken::SecondaryContent),
            badge("Accent")
                .background(ColorToken::Accent)
                .color(ColorToken::AccentContent),
            badge("Info")
                .background(ColorToken::Info)
                .color(ColorToken::InfoContent),
            badge("Success")
                .background(ColorToken::Success)
                .color(ColorToken::SuccessContent),
            badge("Warning")
                .background(ColorToken::Warning)
                .color(ColorToken::WarningContent),
            badge("Error")
                .background(ColorToken::Error)
                .color(ColorToken::ErrorContent),
        ]
        .gap(6., Axis::Horizontal)
        .wrap(true),
        alert("Heads up")
            .severity(Severity::Info)
            .description("Info, success, warning and error use their own roles."),
        hstack![
            text_field("Text field")
                .key("tp-field")
                .width(220.)
                .on_change(|_: &mut App, _| {}),
            toggle("Switch", true)
                .key("tp-toggle")
                .on_change(|_: &mut App, _| {}),
            progress(0.6).key("tp-progress").width(160.),
        ]
        .gap(16., Axis::Horizontal)
        .align(Align::Center),
    ]
    .gap(14., Axis::Vertical)
    .width(640.);
    let json = palette.to_json();
    let message: El<App> = match &app.kit.theme_message {
        Some((ok, text)) => text_with(
            text.clone(),
            if *ok {
                ColorToken::Success
            } else {
                ColorToken::Error
            },
        ),
        None => muted("Paste a theme file and apply it to the mode you are editing.").into(),
    };
    let export = vstack![
        hstack![
            vstack![
                caption(format!(
                    "{} theme JSON",
                    if dark { "DARK" } else { "LIGHT" }
                )),
                text_area(json)
                    .key("theme-json")
                    .read_only(true)
                    .on_change(|_: &mut App, _| {})
                    .width(310.)
                    .height(240.)
                    .font_family("SF Mono")
                    .font_size(11.),
            ]
            .gap(6., Axis::Vertical),
            vstack![
                caption("IMPORT"),
                text_area(app.kit.theme_import.clone())
                    .key("theme-import")
                    .placeholder("{ \"primary\": \"#7C3AED\", ... }")
                    .on_change(|app: &mut App, v| app.kit.theme_import = v)
                    .width(310.)
                    .height(200.)
                    .font_family("SF Mono")
                    .font_size(11.),
                button("Apply theme")
                    .key("theme-apply")
                    .variant(ButtonVariant::Primary)
                    .on_click(|app: &mut App| {
                        let dark = editing_dark(app);
                        let base = super::effective_palette(app, dark);
                        match Palette::from_json(&app.kit.theme_import, &base) {
                            Ok(p) => {
                                edit_palette(app, |slot| *slot = p);
                                app.kit.theme_message = Some((
                                    true,
                                    format!(
                                        "Applied to the {} theme.",
                                        if dark { "dark" } else { "light" }
                                    ),
                                ));
                            }
                            Err(e) => app.kit.theme_message = Some((false, e)),
                        }
                    }),
            ]
            .gap(6., Axis::Vertical),
        ]
        .gap(20., Axis::Horizontal),
        message,
    ]
    .gap(10., Axis::Vertical);
    Doc {
        sections: vec![
            section(
                "theme-roles",
                "Colour roles",
                "Pick a role, then a colour. The whole Catalog updates live; contrast is checked against the role drawn on top.",
                workspace,
                r##"let mut palette = Palette::light();
palette.set(ColorToken::Primary, parse_hex("#7C3AED").unwrap());
palette.set(ColorToken::PrimaryContent, parse_hex("#FFFFFF").unwrap());
let theme = UiTheme::from_palette(palette);"##,
            ),
            section(
                "theme-preview",
                "Preview",
                "Components drawn with every role.",
                preview,
                r#"button("Primary").variant(ButtonVariant::Primary)
badge("Success").background(ColorToken::Success).color(ColorToken::SuccessContent)"#,
            ),
            section(
                "theme-file",
                "Export & import",
                "Themes are plain JSON: every role as hex. Missing roles keep the base palette.",
                export,
                r#"let palette = Palette::from_json(include_str!("brand.json"), &Palette::light())?;
let json = palette.to_json(); // save or share"#,
            ),
        ],
        api: vec![
            ("Palette::light() / ::dark()", "Built-in starting points."),
            ("palette.set(ColorToken::…, rgba)", "Change one of the 22 roles."),
            ("Palette::to_json / from_json(text, &base)", "Theme files; partial files override only listed roles."),
            ("UiTheme::from_palette(palette)", "Use it for a window."),
            ("contrast_ratio(a, b)", "WCAG ratio; 4.5 for body text (AA), 3 for large."),
            ("ColorToken::ALL / .content_pair()", "Every role and the role drawn on it."),
        ],
    }
}
fn text_with(value: String, color: ColorToken) -> El<App> {
    text(value).font_size(13.).color(color).into()
}

// -------------------------------------------------------- Custom SVG icons

const SAMPLE_SVG: &str = r##"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z"/></svg>"##;
const SAMPLE_ART: &str = r##"<svg viewBox="0 0 48 48"><rect x="4" y="8" width="40" height="32" rx="6" fill="#6366F1"/><circle cx="16" cy="20" r="4" fill="#FDE68A"/><polygon points="8,36 20,24 28,32 34,26 40,36" fill="#A5B4FC"/></svg>"##;

pub fn custom_icons_section(app: &App) -> Section {
    let s = &app.kit;
    let builtin_samples = hstack![
        svg_icon(&SvgIcon::parse(SAMPLE_SVG).unwrap()).size(28.),
        svg_icon(&SvgIcon::parse(SAMPLE_SVG).unwrap())
            .size(28.)
            .color(ColorToken::Primary),
        svg_icon(&SvgIcon::parse(SAMPLE_SVG).unwrap())
            .size(28.)
            .stroke(1.),
        svg_icon(&SvgIcon::parse(SAMPLE_ART).unwrap())
            .size(40.)
            .keep_colors(true),
    ]
    .gap(20., Axis::Horizontal)
    .align(Align::Center);
    let mut tiles: Vec<El<App>> = s
        .custom_icons
        .iter()
        .enumerate()
        .map(|(i, (name, svg))| {
            vstack![
                svg_icon(svg).size(26.).key(format!("custom-icon-{i}")),
                text(name.clone())
                    .font_size(11.)
                    .color(ColorToken::Muted)
                    .max_lines(1),
            ]
            .align(Align::Center)
            .gap(8., Axis::Vertical)
            .padding(12., Edge::Vertical)
            .into()
        })
        .collect();
    let gallery: El<App> = if tiles.is_empty() {
        muted("Icons you add appear here.").into()
    } else {
        grid(std::mem::take(&mut tiles))
            .key("custom-icon-grid")
            .min_column_width(96.)
            .gap(6., Axis::Both)
            .width(640.)
            .into()
    };
    let message: El<App> = match &s.svg_message {
        Some((ok, m)) => text_with(
            m.clone(),
            if *ok {
                ColorToken::Success
            } else {
                ColorToken::Error
            },
        ),
        None => spacer().height(0.).flex(0.).into(),
    };
    let demo = vstack![
        builtin_samples,
        hstack![
            vstack![drop_zone()
                .key("svg-drop")
                .title("Drop .svg files")
                .description("Lucide, Heroicons, Tabler, Material Symbols, your own…")
                .accept(["svg"])
                .height(170.)
                .on_drop(|app: &mut App, paths| {
                    let mut added = 0;
                    let mut errors = vec![];
                    for path in paths {
                        let name = path
                            .file_stem()
                            .and_then(|n| n.to_str())
                            .unwrap_or("icon")
                            .to_owned();
                        match SvgIcon::load(&path) {
                            Ok(svg) => {
                                app.kit.custom_icons.push((name, svg));
                                added += 1;
                            }
                            Err(e) => errors.push(e),
                        }
                    }
                    app.kit.svg_message = Some(match errors.first() {
                        Some(e) => (false, e.clone()),
                        None => (true, format!("Added {added} icon(s).")),
                    });
                })]
            .flex(1.),
            vstack![
                text_area(s.svg_paste.clone())
                    .key("svg-paste")
                    .placeholder("…or paste <svg> markup")
                    .on_change(|app: &mut App, v| app.kit.svg_paste = v)
                    .height(126.)
                    .font_family("SF Mono")
                    .font_size(11.),
                button("Add pasted icon")
                    .key("svg-add")
                    .variant(ButtonVariant::Outline)
                    .on_click(|app: &mut App| match SvgIcon::parse(&app.kit.svg_paste) {
                        Ok(svg) => {
                            let n = app.kit.custom_icons.len() + 1;
                            app.kit.custom_icons.push((format!("pasted-{n}"), svg));
                            app.kit.svg_paste.clear();
                            app.kit.svg_message = Some((true, "Added 1 icon.".into()));
                        }
                        Err(e) => app.kit.svg_message = Some((false, e)),
                    }),
            ]
            .gap(8., Axis::Vertical)
            .flex(1.),
        ]
        .gap(16., Axis::Horizontal)
        .width(640.),
        message,
        gallery,
    ]
    .gap(16., Axis::Vertical)
    .align(Align::Center);
    section(
        "icons-custom",
        "Your own SVG icons",
        "Load any icon set or drawing. Icons follow the theme colour; multi-colour art can keep its colours.",
        demo,
        r#"let star = SvgIcon::parse(include_str!("star.svg"))?;
svg_icon(&star).size(24.).color(ColorToken::Primary)

// A whole icon-set folder, by file name:
let (lucide, _skipped) = IconSet::from_dir("assets/lucide")?;
lucide.icon("arrow-left").unwrap().size(16.)"#,
    )
}

// --------------------------------------------------------------- Dashboard

/// Deterministic pseudo-random walk, so the dashboard looks the same every run.
fn walk(seed: u32, n: usize, start: f32, step: f32) -> Vec<f32> {
    let mut state = seed;
    let mut v = start;
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = (state >> 8) as f32 / (1u32 << 24) as f32 - 0.47;
            v = (v + r * step).max(start * 0.4);
            v
        })
        .collect()
}
fn card<C: 'static>(title: &str, extra: Option<El<C>>, body: El<C>) -> El<C> {
    let mut head: Vec<El<C>> = vec![text(title.to_owned())
        .font_size(13.)
        .font_weight(600)
        .flex(1.)
        .into()];
    if let Some(e) = extra {
        head.push(e);
    }
    vstack![hstack(head).align(Align::Center).height(28.), body]
        .gap(10., Axis::Vertical)
        .padding(16., Edge::All)
        // Cards in a row share its height.
        .flex(1.)
        .rounded(12.)
        .background(ColorToken::Base100)
        .border_color(ColorToken::Border)
        .border_width(1.)
        .into()
}
const ORDERS: [(&str, &str, &str, &str, &str); 10] = [
    ("#4821", "Ada Lovelace", "Pro · annual", "Paid", "$1,188.00"),
    (
        "#4820",
        "Grace Hopper",
        "Team · 12 seats",
        "Paid",
        "$2,868.00",
    ),
    (
        "#4819",
        "Alan Turing",
        "Pro · monthly",
        "Refunded",
        "$99.00",
    ),
    (
        "#4818",
        "Katherine Johnson",
        "Enterprise",
        "Pending",
        "$14,400.00",
    ),
    ("#4817", "Linus Torvalds", "Pro · monthly", "Paid", "$99.00"),
    (
        "#4816",
        "Margaret Hamilton",
        "Team · 5 seats",
        "Paid",
        "$1,195.00",
    ),
    (
        "#4815",
        "Dennis Ritchie",
        "Pro · annual",
        "Failed",
        "$1,188.00",
    ),
    (
        "#4814",
        "Barbara Liskov",
        "Team · 8 seats",
        "Paid",
        "$1,912.00",
    ),
    ("#4813", "Ken Thompson", "Pro · monthly", "Paid", "$99.00"),
    (
        "#4812",
        "Frances Allen",
        "Enterprise",
        "Pending",
        "$9,600.00",
    ),
];

/// Select an index, or clear it when it is already selected.
fn toggle_pick(slot: &mut Option<usize>, i: usize) {
    *slot = if *slot == Some(i) { None } else { Some(i) };
}

pub fn dashboard_doc(app: &App) -> Doc {
    let s = &app.kit;
    let kpis = [
        ("Revenue", "$48,210", "12.5%", true, walk(3, 24, 30., 6.)),
        ("Active users", "12,840", "4.1%", true, walk(7, 24, 50., 5.)),
        ("Conversion", "3.42%", "0.4%", false, walk(11, 24, 40., 4.)),
        ("Avg. order", "$86.20", "2.3%", true, walk(19, 24, 35., 3.)),
    ];
    let kpi_cards: Vec<El<App>> = kpis
        .into_iter()
        .map(|(label, value, delta, up, trend)| {
            vstack![
                stat(label, value).delta(delta, up).hint("vs last month"),
                sparkline(&trend, 196., 36.),
            ]
            .gap(10., Axis::Vertical)
            .padding(16., Edge::All)
            .rounded(12.)
            .background(ColorToken::Base100)
            .border_color(ColorToken::Border)
            .border_width(1.)
            .into()
        })
        .collect();
    let days = [21usize, 63, 126][usize::from(s.dash_range.min(2))];
    let closes = walk(42, days + 1, 120., 6.);
    let candles: Vec<Candle> = (0..days)
        .map(|i| {
            let (open, close) = (closes[i], closes[i + 1]);
            let spread = (open - close).abs() * 0.6 + 1.2 + (i % 5) as f32 * 0.3;
            Candle::new(
                open,
                open.max(close) + spread * 0.7,
                open.min(close) - spread * 0.6,
                close,
            )
            .volume(40. + ((i * 37) % 60) as f32)
        })
        .collect();
    let labels: Vec<String> = (0..days)
        .map(|i| format!("{}/{}", 1 + i / 21, 1 + i % 21))
        .collect();
    // The header follows the selected candle, else the latest close.
    let (headline, change, caption) = match s.dash_candle.filter(|i| *i < days) {
        Some(i) => (
            closes[i + 1],
            (closes[i + 1] - closes[i]) / closes[i] * 100.,
            format!("close on {} · click again to clear", labels[i]),
        ),
        None => (
            closes[days],
            (closes[days] - closes[0]) / closes[0] * 100.,
            "latest close · click a candle for that day".to_owned(),
        ),
    };
    let price = card(
        "VOLT · Volt Labs",
        Some(
            segmented_control([(0u8, "1M"), (1, "3M"), (2, "6M")])
                .key("dash-range")
                .selected(s.dash_range)
                .on_select(|app: &mut App, v| {
                    app.kit.dash_range = v;
                    app.kit.dash_candle = None;
                })
                .into(),
        ),
        vstack![
            hstack![
                text(format!("${headline:.2}"))
                    .font_size(26.)
                    .font_weight(700)
                    .letter_spacing(-0.02),
                text(format!(
                    "{}{change:.2}%",
                    if change >= 0. { "+" } else { "" }
                ))
                .font_size(13.)
                .font_weight(600)
                .color(if change >= 0. {
                    ColorToken::Success
                } else {
                    ColorToken::Error
                }),
                text(caption).font_size(12.).color(ColorToken::Muted),
            ]
            .gap(10., Axis::Horizontal)
            .align(Align::End),
            El::from(
                candlestick_chart(candles)
                    .key("dash-candles")
                    .size(568., 250.)
                    .x_labels(labels)
                    .volume(true)
                    .selected(s.dash_candle)
                    .on_select(|app: &mut App, i| toggle_pick(&mut app.kit.dash_candle, i))
            ),
        ]
        .gap(10., Axis::Vertical)
        .into(),
    );
    let traffic = card("Traffic sources", None, {
        let sources = [
            ("Search", 4210.),
            ("Direct", 2980.),
            ("Social", 1730.),
            ("Referral", 940.),
            ("Email", 610.),
        ];
        let (value, caption) = match s.dash_slice.filter(|i| *i < sources.len()) {
            Some(i) => (short_number(sources[i].1), sources[i].0.to_lowercase()),
            None => ("10.5k".to_owned(), "visits".to_owned()),
        };
        vstack![donut_chart(sources)
            .key("dash-traffic")
            .size(132.)
            .thickness(20.)
            .center(value, caption)
            .legend(true)
            .selected(s.dash_slice)
            .on_select(|app: &mut App, i| toggle_pick(&mut app.kit.dash_slice, i))]
        .into()
    });
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let plans = [
        ("Pro", walk(5, 12, 18., 4.)),
        ("Team", walk(9, 12, 12., 3.)),
        ("Enterprise", walk(13, 12, 8., 3.)),
    ];
    let month_total = s.dash_month.filter(|m| *m < 12).map(|m| {
        let total: f32 = plans.iter().map(|(_, v)| v[m]).sum();
        El::from(
            text(format!("{} · ${}", months[m], short_number(total * 1000.)))
                .font_size(13.)
                .font_weight(600)
                .color(ColorToken::Primary),
        )
    });
    let revenue = card(
        "Revenue by plan",
        month_total,
        area_chart(plans)
            .key("dash-revenue")
            .selected(s.dash_month)
            .on_select(|app: &mut App, m| toggle_pick(&mut app.kit.dash_month, m))
            .stacked(true)
            .size(568., 230.)
            .x_labels(months)
            .value_format(|v| format!("${}", short_number(v * 1000.)))
            .into(),
    );
    let regions = card(
        "Signups by region",
        None,
        stacked_bar_chart(
            ["Q1", "Q2", "Q3", "Q4"],
            [
                ("Americas", vec![420., 510., 580., 640.]),
                ("Europe", vec![310., 360., 400., 470.]),
                ("Asia", vec![180., 240., 330., 410.]),
            ],
        )
        .key("dash-regions")
        .selected(s.dash_quarter)
        .on_select(|app: &mut App, q| toggle_pick(&mut app.kit.dash_quarter, q))
        .size(266., 230.)
        .into(),
    );
    let orders = card(
        "Recent orders",
        Some(
            badge(format!("{} today", ORDERS.len()))
                .rounded(Rounding::Full)
                .into(),
        ),
        table(
            [
                table_column(0u8, "Order").width(80.),
                table_column(1, "Customer").width(190.),
                table_column(2, "Plan").width(170.),
                table_column(3, "Status").width(110.),
                table_column(4, "Amount").width(120.).align(Align::End),
            ],
            ORDERS.iter().enumerate().map(|(i, o)| {
                table_row(i as u32, [o.0, o.1, o.2, o.3, o.4]).key(format!("dash-order-{i}"))
            }),
        )
        .key("dash-orders")
        .width(882.)
        .selected(s.dash_order)
        .on_select(|app: &mut App, r| app.kit.dash_order = Some(r))
        .on_sort(|_: &mut App, _, _| {})
        .font_size(13.)
        .into(),
    );
    let dashboard = vstack![
        grid(kpi_cards).columns(4).gap(12., Axis::Both),
        // Exact column widths: 604 + 12 + 300 = the 916 px inside the frame.
        hstack![vstack![price].width(604.), vstack![traffic].width(300.)]
            .gap(12., Axis::Horizontal)
            .align(Align::Stretch),
        hstack![vstack![revenue].width(604.), vstack![regions].width(300.)]
            .gap(12., Axis::Horizontal)
            .align(Align::Stretch),
        orders,
    ]
    .key("dashboard")
    .gap(12., Axis::Vertical)
    .padding(12., Edge::All)
    .rounded(16.)
    .background(ColorToken::Base200)
    .width(940.);
    Doc {
        sections: vec![section(
            "dashboard",
            "Analytics dashboard",
            "A dense, data-heavy screen built only from Volt components: stats, sparklines, candlesticks with volume, donut, stacked area and bars, and a sortable table.",
            dashboard,
            r#"candlestick_chart(candles).size(560., 250.).x_labels(dates).volume(true)
donut_chart([("Search", 4210.), ("Direct", 2980.)]).center("10.5k", "visits")
area_chart([("Pro", pro), ("Team", team)]).stacked(true).x_labels(months)
stacked_bar_chart(["Q1", "Q2"], [("Americas", vec![420., 510.])])"#,
        )],
        api: vec![
            ("area_chart(series)", ".stacked / .x_labels / .legend / .value_format / .size"),
            ("candlestick_chart(candles)", "Candle::new(o, h, l, c).volume(v); .volume(true) for a strip"),
            ("donut_chart(slices)", ".center(value, caption) / .thickness / .legend"),
            ("stacked_bar_chart(categories, series)", "Series stacked per category, with legend"),
            ("nice_ticks(lo, hi, n) / short_number(v)", "Axis helpers: round ticks, 1.2k-style labels"),
        ],
    }
}

#[cfg(test)]
mod workflow_tests {
    use super::*;

    #[test]
    fn catalog_builds_workflow_and_event_examples_with_and_without_selection() {
        let mut app = App::new();
        for selected in [false, true] {
            app.kit.stage_pick = selected.then(|| "build".to_owned());
            app.kit.event_pick = selected.then_some(2);
            let mut found = Vec::new();
            for section in charts_doc(&app).sections {
                if matches!(section.id, "chart-events" | "chart-flow") {
                    section.demo.build().expect("valid chart demo");
                    found.push(section.id);
                }
            }
            assert!(found.contains(&"chart-events") && found.contains(&"chart-flow"));
        }
    }
}
