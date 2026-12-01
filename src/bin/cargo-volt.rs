//! Local scaffolding, rebuild/restart, Linux registration and macOS packaging. No shell evaluation.
#![forbid(unsafe_code)]
#[path = "volt/android.rs"]
mod android;
#[path = "volt/bundle.rs"]
mod bundle;
#[cfg(test)]
#[path = "volt/bundle_tests.rs"]
mod bundle_tests;
#[path = "volt/ios.rs"]
mod ios;
#[path = "volt/linux.rs"]
mod linux;
#[cfg(test)]
#[path = "volt/linux_tests.rs"]
mod linux_tests;
#[path = "volt/release.rs"]
mod release;
// Releases are macOS-only; the tests compare macOS paths.
#[cfg(all(test, target_os = "macos"))]
#[path = "volt/release_tests.rs"]
mod release_tests;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

fn error(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}
fn template(kind: &str) -> io::Result<String> {
    if !["minimal", "navigation", "mail", "settings", "agent"].contains(&kind) {
        return Err(error(
            "template must be minimal, navigation, mail, settings or agent",
        ));
    }
    if kind == "minimal" {
        return Ok(String::from(
            r#"use volt_ui_kit::{native::{Application, WindowChrome, WindowState, UiSender}, ui::prelude::*};
#[derive(Default)]
struct App { window: WindowState, window_actions: Option<UiSender<WindowAction>> }
fn view(app: &App) -> Element<App> {
    vstack![
        window_header(text("My app").key("window-title").font_size(15.).font_weight(600), window_buttons(app))
            .key("window-header").height(60.)
            .padding(if cfg!(target_os = "macos") && matches!(window_chrome(), WindowChrome::Overlay | WindowChrome::CompactOverlay | WindowChrome::Custom) { 96. } else { 20. }, Edge::Left)
            .padding(20., Edge::Right),
        divider().background(ColorToken::Border),
        vstack![text("Hello, Volt").font_size(28.)]
            .key("app-content").flex(1.).padding(24., Edge::All),
    ].align(Align::Stretch).font_family("SF")
        .background(ColorToken::Base100).color(ColorToken::BaseContent).into()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Built-in component animations; Motion::None turns them all off.
    Application::new("My app", App::default(), view)
        .motion(Motion::Default)
        .app_id("dev.volt.my_app")
        .window_actions(|app, sender| app.window_actions = Some(sender))
        .on_window_state(|app, state| app.window = state)
        .chrome(window_chrome()).theme_with(theme).run()
}
"#,
        ) + THEME
            + WINDOW_CHROME
            + WINDOW_BUTTONS);
    }
    let (title,items,body)=match kind {
        "mail"=>("Mailbox","Inbox|Sent|Drafts", "text(\"Your mail interface\").font_size(24.).into()"),
        "settings"=>("Settings","General|Appearance|Privacy", "toggle(\"Enable feature\", app.enabled).key(\"enabled\").on_change(|app: &mut App, value| app.enabled = value).into()"),
        "agent"=>("Agent workspace","Chats|Tasks|History", "text_area(&app.draft).key(\"draft\").height(160.).on_change(|app: &mut App, value| app.draft = value).into()"),
        _=>("Workspace","Overview|Projects|Activity", "text(format!(\"Selected destination: {}\", app.page)).font_size(24.).into()"),
    };
    let extra_state = match kind {
        "settings" => ", enabled: bool",
        "agent" => ", draft: String",
        _ => "",
    };
    let labels: Vec<&str> = items.split('|').collect();
    let names = labels
        .iter()
        .map(|label| format!("\"{label}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let count = labels.len();
    let items = labels
        .iter()
        .enumerate()
        .map(|(i, label)| format!("navigation_item({i}u8, \"{label}\").key(\"destination-{i}\")"))
        .collect::<Vec<_>>()
        .join(",\n                ");
    Ok(format!(
        r#"use volt_ui_kit::{{native::{{Application, WindowChrome, WindowState, UiSender}}, ui::prelude::*}};
const PAGES: [&str; {count}] = [{names}];
// sidebar_width stays None until the sidebar's divider is first dragged.
#[derive(Default)]
struct App {{ page: u8, nav_open: bool, sidebar_width: Option<f32>, window: WindowState, window_actions: Option<UiSender<WindowAction>>{extra_state} }}
fn view(app: &App) -> Element<App> {{
    let content: Element<App> = {body};
    // The Catalog's shell: the sidebar beside the page. Below 1024pt the
    // sidebar moves into a drawer opened from the toolbar.
    navigation_split_view(
        |place| {{
            navigation([
                {items}
            ])
            .key(place.key("destinations"))
            .selected(app.page)
            .on_select(|app: &mut App, page| {{
                app.page = page;
                app.nav_open = false;
            }})
        }},
        vstack![content].key("page").padding(24., Edge::All),
    )
    .key("app")
    .title("{title}")
    .sidebar_header(
        hstack![text("{title}").font_size(15.).font_weight(700)]
            .key("app-name").height(40.).align(Align::Center).padding(18., Edge::Horizontal),
    )
    .integrated_header(window_chrome() == WindowChrome::Custom)
    .titlebar_inset(cfg!(target_os = "macos") && matches!(window_chrome(), WindowChrome::Overlay | WindowChrome::CompactOverlay | WindowChrome::Custom))
    .toolbar(window_header(text(PAGES[app.page as usize]).key("page-title").font_weight(600), window_buttons(app)).key("app-toolbar"))
    // Drag the divider to resize the sidebar (200-420pt), as in the Catalog.
    .sidebar_width(app.sidebar_width.unwrap_or(248.))
    .on_sidebar_resize(|app: &mut App, width| app.sidebar_width = Some(width.round()))
    .drawer_open(app.nav_open)
    .on_drawer_change(|app: &mut App, open| app.nav_open = open)
    .font_family("SF").color(ColorToken::BaseContent).into()
}}
fn main() -> Result<(), Box<dyn std::error::Error>> {{
    // Catalog-style macOS chrome; native controls remain. Blur is your choice.
    // Built-in component animations; Motion::None turns them all off.
    Application::new("{title}", App::default(), view)
        .motion(Motion::Default)
        .app_id("dev.volt.my_app")
        .window_actions(|app, sender| app.window_actions = Some(sender))
        .on_window_state(|app, state| app.window = state)
        .size(1100, 760).chrome(window_chrome()).theme_with(theme).run()
}}
"#
    ) + THEME
        + WINDOW_CHROME
        + WINDOW_BUTTONS)
}
// The Catalog's colours, not the kit's default warm palette.
const THEME: &str = r#"
fn theme<C>(_: &C, system: ThemeMode) -> UiTheme {
    // The Catalog's neutral Zinc palette, light or dark with the system.
    // Add .with_accent([0.49, 0.23, 0.93, 1.]) for a violet primary.
    let palette = if system == ThemeMode::Dark {
        Palette::zinc_dark()
    } else {
        Palette::zinc_light()
    };
    UiTheme::from_palette(palette)
}
"#;
// Kept in the generated source so developers can edit the chrome directly.
const WINDOW_CHROME: &str = r#"
fn window_chrome() -> WindowChrome {
    if cfg!(target_os = "macos") {
        WindowChrome::Overlay
    } else if cfg!(target_os = "linux") {
        WindowChrome::Custom
    } else {
        WindowChrome::Native
    }
}
"#;
// Only app-drawn controls use this helper; never duplicate macOS native buttons.
const WINDOW_BUTTONS: &str = r#"
fn window_buttons(app: &App) -> Element<App> {
    if window_chrome() != WindowChrome::Custom || cfg!(target_os = "macos") || app.window.fullscreen {
        return spacer().width(0.).flex(0.).into();
    }
    window_controls_with_style(
        WindowControlsState { maximized: app.window.maximized,
            can_maximize: app.window.resizable, ..Default::default() },
        WindowControlStyle::Symbols, // or TrafficLights; spacing remains configurable
        |app: &mut App, action| { if let Some(sender) = &app.window_actions { let _ = sender.send(action); } },
    ).key("app-window-controls").into()
}
"#;
fn desktop_template(source: String, kind: &str) -> String {
    let callback = if kind == "minimal" {
        "|_: &mut App, id| println!(\"Native command: {id}\")"
    } else if kind == "agent" {
        "|app: &mut App, id| { if id == \"settings\" { app.page = 2; } else if id == \"clear\" { app.draft.clear(); } }"
    } else {
        "|app: &mut App, id| { if id == \"settings\" { app.page = 2; } }"
    };
    let source = source.replace(".run()", &format!(".desktop(desktop(), {callback}).run()"));
    let desktop = source
        + r#"
fn desktop() -> volt_ui_kit::native::system::DesktopConfig {
    use volt_ui_kit::native::system::{DesktopConfig, DesktopMenu, DesktopCommand, TrayConfig};
    let commands = vec![DesktopCommand::new("settings", "Settings"), DesktopCommand::new("clear", "Clear draft")];
    let rgba = (0..16 * 16).flat_map(|n| {
        let (x,y) = (n % 16 - 8i32, n / 16 - 8i32);
        [255,255,255,if x*x+y*y <= 36 {255} else {0}]
    }).collect();
    DesktopConfig::new("Volt App").menu(DesktopMenu::new("Workspace", commands.clone()))
        .tray(TrayConfig { tooltip: "Volt App".into(), rgba, width: 16, height: 16,
            template: true, commands })
}
"#;
    if kind == "agent" || kind == "minimal" {
        desktop
    } else {
        desktop.replace(", DesktopCommand::new(\"clear\", \"Clear draft\")", "")
    }
}
#[derive(Default)]
struct WindowScaffold<'a> {
    chrome: Option<&'a str>,
    style: Option<&'a str>,
    app_id: Option<&'a str>,
}
#[cfg(test)]
fn scaffold(destination: &Path, kind: &str, kit: &Path, desktop: bool) -> io::Result<()> {
    scaffold_configured(
        destination,
        kind,
        Some(kit),
        desktop,
        &WindowScaffold::default(),
    )
}
// Desktop templates target this tested toolkit API. Bump with a relocated starter build.
const STARTER_REV: &str = "171f4cd7ad1ab7057d181dd7f097e429e238c51a";
fn scaffold_configured(
    destination: &Path,
    kind: &str,
    kit: Option<&Path>,
    desktop: bool,
    window: &WindowScaffold<'_>,
) -> io::Result<()> {
    if matches!(kind, "ios" | "android")
        && (window.chrome.is_some() || window.style.is_some() || window.app_id.is_some())
    {
        return Err(error(
            "--chrome, --control-style and --app-id are desktop scaffold options",
        ));
    }
    let chrome = match window.chrome {
        None => None,
        Some("native") => Some("Native"),
        Some("custom") => Some("Custom"),
        Some("overlay") => Some("Overlay"),
        Some("borderless") => Some("Borderless"),
        _ => {
            return Err(error(
                "--chrome must be native, custom, overlay or borderless",
            ))
        }
    };
    let style = match window.style {
        None | Some("symbols") => "Symbols",
        Some("traffic-lights") => "TrafficLights",
        _ => return Err(error("--control-style must be symbols or traffic-lights")),
    };
    if kind == "android" {
        ios::resolve(kind, None, desktop)?;
        return android::scaffold(
            destination,
            kit.ok_or_else(|| error("mobile host scaffolding requires --kit-path PATH"))?,
        );
    }
    if kind == "ios" {
        ios::resolve(kind, None, desktop)?;
        return ios::scaffold(
            destination,
            kit.ok_or_else(|| error("mobile host scaffolding requires --kit-path PATH"))?,
        );
    }
    let mut source = template(kind)?;
    if let Some(chrome) = chrome {
        source = source.replace(
            WINDOW_CHROME,
            &format!("\nfn window_chrome() -> WindowChrome {{ WindowChrome::{chrome} }}\n"),
        );
    }
    source = source.replace(
        "WindowControlStyle::Symbols, // or TrafficLights;",
        &format!("WindowControlStyle::{style}, // or Symbols / TrafficLights;"),
    );
    let source = if desktop {
        desktop_template(source, kind)
    } else {
        source
    };
    let features = if desktop {
        "\"native-gpu\", \"native-desktop\""
    } else {
        "\"native-gpu\""
    };
    let name = destination
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| error("invalid project name"))?;
    if name.is_empty()
        || !name.as_bytes()[0].is_ascii_alphabetic()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(error(
            "project name must start with a letter and use ASCII letters/digits/-/_",
        ));
    }
    let app_id = window
        .app_id
        .map(str::to_owned)
        .unwrap_or_else(|| format!("dev.volt.{}", name.to_ascii_lowercase().replace('-', "_")));
    if app_id.len() > 247
        || !app_id.contains('.')
        || !app_id.split('.').all(|part| {
            !part.is_empty()
                && (part.as_bytes()[0].is_ascii_alphabetic() || part.starts_with('_'))
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
    {
        return Err(error("--app-id must be a reverse-DNS ASCII identifier with letters/digits/underscores, at most 247 bytes"));
    }
    if fs::symlink_metadata(destination).is_ok() {
        return Err(error("destination already exists; nothing overwritten"));
    }
    let dependency = if let Some(kit) = kit {
        let kit = kit.canonicalize()?;
        let manifest = fs::read_to_string(kit.join("Cargo.toml"))?;
        if !manifest.contains("name = \"volt-ui-kit\"") {
            return Err(error("--kit-path is not Volt UI Kit"));
        }
        let path = kit
            .to_str()
            .ok_or_else(|| error("toolkit path must be UTF-8"))?;
        format!(
            "path = {}",
            serde_json::to_string(path).map_err(|e| error(e.to_string()))?
        )
    } else {
        format!(r#"git = "https://github.com/danieldear/volt-ui-kit.git", rev = "{STARTER_REV}""#)
    };
    // create_dir is atomic and refuses an existing/symlink destination.
    fs::create_dir(destination)?;
    let result = (|| {
        fs::create_dir(destination.join("src"))?;
        fs::write(destination.join("Cargo.toml"),format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\nresolver = \"3\"\nrust-version = \"1.89\"\n\n[dependencies]\nvolt-ui-kit = {{ {dependency}, features = [{features}] }}\n"))?;
        fs::write(
            destination.join("src/main.rs"),
            source.replace("dev.volt.my_app", &app_id),
        )?;
        fs::create_dir_all(destination.join("packaging/linux"))?;
        fs::write(destination.join(format!("packaging/linux/{app_id}.desktop")), format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={name}\nTryExec={name}\nIcon={app_id}\nTerminal=false\nCategories=Utility;\nStartupNotify=false\nStartupWMClass={app_id}\n"
        ))?;
        fs::write(
            destination.join(format!("packaging/linux/{app_id}.svg")),
            linux::DEFAULT_ICON,
        )?;
        fs::write(destination.join(".gitignore"), "/target\n")?;
        let (shell, native) = if kind == "minimal" {
            ("", "")
        } else {
            ("The sidebar and page come from navigation_split_view, the Catalog's own shell: drag the divider to resize the sidebar, and below 1024pt it moves into a drawer.\n", " (and turn off .titlebar_inset on macOS)")
        };
        fs::write(destination.join("README.md"),format!("# {name}\n\nRun `cargo run`. GPU is preferred; no renderer flags needed.\nThis {kind} template is a UI starting point, not a mail backend, AI client or editor engine. Linux --desktop adds portal/file/notification services and a tray where the desktop supplies a StatusNotifier host; no global native menu or GNOME extension is installed.\nOn macOS the generated app uses Catalog-style unified chrome: no separate title strip, native traffic lights and a draggable header with reserved control space. By default Linux uses integrated Custom controls; Windows retains native decorations. Choose --chrome, --control-style and --app-id at creation, or edit the generated Rust policy. The shared window_header() composes the existing toolbar; window_buttons() routes minimize/maximize/close through the host, without a second title bar.\n{shell}Change window_chrome() to WindowChrome::Native for a standard title bar{native}. Background blur/transparency is not forced.\ntheme() gives the app the Catalog's neutral Zinc palette, light or dark with the system; add .with_accent(..) there for a brand colour.\nCustomize layouts, themes and window backgrounds in Rust. Change WindowControlStyle::Symbols to TrafficLights for app-drawn coloured controls. macOS keeps native traffic lights.\n\nLinux: VOLT_UI_BACKEND=wayland cargo run (or x11 / auto). The startup VOLT_UI_WINDOW line reports the actual backend, app_id, renderer and blur request status. Native blur currently needs Wayland and a supporting compositor; software and X11 cannot show it.\nA matching packaging/linux/*.desktop launcher is generated, never installed automatically. Build with cargo build --release. Then explicitly register the app and its editable starter icon:\n\n```sh\ncargo volt install-linux --binary target/release/{name} --app-id {app_id} --name {name} --icon packaging/linux/{app_id}.svg\n```\n\nThe binary stays at its build path; do not move/delete it. Re-run with --replace after updates (only managed entries are replaced). Registration writes only per-user application/icon files; it never runs the app, requests permissions or changes compositor settings. Without registration, KDE may show a generic Wayland icon even when the app_id is correct.\n\nUse `cargo-volt dev .` for rebuild/restart (state is not retained).\n\nOn macOS, build with `cargo build --release`, then see `cargo-volt bundle --help`\nfor a local .app with explicit identity/resources and ad-hoc signing. This is not\nDeveloper ID signing or notarization; keep bundle resources immutable.\n"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(destination);
    }
    result
}
fn fingerprint(path: &Path, hash: &mut u64) -> io::Result<()> {
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Ok(());
    }
    if path.is_dir() {
        let mut entries = fs::read_dir(path)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name();
            if name == "target" || name == ".git" || name == "Cargo.lock" {
                continue;
            }
            fingerprint(&entry.path(), hash)?;
        }
    } else {
        // Watch metadata, not unbounded content; this is rebuild/restart, not hot reload.
        let metadata = fs::metadata(path)?;
        for b in format!(
            "{}:{}:{:?}",
            path.display(),
            metadata.len(),
            metadata.modified()?
        )
        .bytes()
        {
            *hash = (*hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    Ok(())
}
/// A new, non-reused handoff directory. Atomic creation rejects pre-existing
/// paths (including symlinks); Unix permissions keep saved state owner-only.
struct DevHandoff(PathBuf);
impl DevHandoff {
    fn create_at(path: PathBuf) -> io::Result<Self> {
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = builder;
            builder.mode(0o700);
            builder
        };
        builder.create(&path)?;
        Ok(Self(path))
    }
    fn new(base: &Path) -> io::Result<Self> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| error("system clock is before the Unix epoch"))?
            .as_nanos();
        for attempt in 0..16 {
            let path = base.join(format!("volt-dev-{}-{stamp}-{attempt}", std::process::id()));
            match Self::create_at(path) {
                Ok(directory) => return Ok(directory),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(error(
            "could not create a fresh private dev handoff directory",
        ))
    }
}
impl Drop for DevHandoff {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Running(Option<Child>);
impl Running {
    fn stop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}
fn rebuild(root: &Path) -> io::Result<Option<PathBuf>> {
    let output = Command::new("cargo")
        .args(["build", "--message-format=json-render-diagnostics"])
        .current_dir(root)
        .stderr(Stdio::inherit())
        .output()?;
    let mut binary = None;
    for line in output.stdout.split(|b| *b == b'\n') {
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(line) else {
            continue;
        };
        if value["reason"] == "compiler-message" {
            if let Some(rendered) = value["message"]["rendered"].as_str() {
                eprint!("{rendered}");
            }
        }
        if value["reason"] == "compiler-artifact"
            && value["target"]["kind"]
                .as_array()
                .is_some_and(|k| k.iter().any(|v| v == "bin"))
            && value["profile"]["test"] == false
        {
            if let Some(executable) = value["executable"].as_str() {
                if binary.is_some() {
                    return Err(error("dev requires a project with one binary target"));
                }
                binary = Some(PathBuf::from(executable));
            }
        }
    }
    Ok(if output.status.success() {
        binary
    } else {
        None
    })
}
fn dev(root: &Path) -> io::Result<()> {
    let root = root.canonicalize()?;
    // Declare before Running: stop/reap the child before removing its state.
    let handoff_guard = DevHandoff::new(&std::env::temp_dir())?;
    let handoff = &handoff_guard.0;
    let mut running = Running(None);
    let mut last = None;
    // Apps that opt in with `Application::dev_state` save their state and
    // window frame here when asked to restart, and restore them on launch.
    loop {
        let mut hash = 0xcbf29ce484222325;
        // Only source/manifests/config, never generated logs/assets/target.
        for path in [
            root.join("src"),
            root.join("Cargo.toml"),
            root.join(".cargo"),
        ] {
            if path.exists() {
                fingerprint(&path, &mut hash)?;
            }
        }
        if last != Some(hash) {
            last = Some(hash);
            if let Some(binary) = rebuild(&root)? {
                if let Some(child) = running.0.as_mut() {
                    // Ask for a state-preserving exit; fall back to stopping it.
                    fs::write(handoff.join("restart"), b"")?;
                    let asked = std::time::Instant::now();
                    while asked.elapsed() < Duration::from_secs(3) {
                        if child.try_wait()?.is_some() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    let _ = fs::remove_file(handoff.join("restart"));
                }
                running.stop();
                running.0 = Some(
                    Command::new(binary)
                        .current_dir(&root)
                        .env("VOLT_DEV_STATE", handoff)
                        .spawn()?,
                );
            } else {
                eprintln!(
                    "Build failed/no executable; previous app retained. Save a change to retry."
                );
            }
        }
        if let Some(child) = running.0.as_mut() {
            if child.try_wait()?.is_some() {
                running.0 = None;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "volt") {
        args.remove(0);
    }
    match args.first().map(String::as_str) {
        Some("new") if args.get(1).is_some_and(|s| s == "--help") && args.len() == 2 => {
            println!("cargo volt new PATH [--kit-path PATH] [--template minimal|navigation|mail|settings|agent]\n  --chrome native|custom|overlay|borderless   Initial desktop window policy\n  --control-style symbols|traffic-lights     App-drawn controls (macOS keeps native buttons)\n  --app-id com.example.my_app                Linux app_id/WM_CLASS and matching desktop filename\n  --desktop                                 Opt into macOS menus/tray and Linux services\n  --platform ios|android                    Separate mobile host templates; require --kit-path\n\nDesktop starters use a pinned Git dependency by default. Pass --kit-path for local toolkit development.\nDefault: integrated Custom on Linux, native integrated traffic lights on macOS, native decorations on Windows. No extra global title bar. Generated Linux launchers are not installed automatically.");
        }
        Some("new") if args.len()>=2 => {
            let mut kind="minimal"; let mut kit=None; let mut desktop=false; let mut platform=None; let mut window=WindowScaffold::default(); let mut i=2;
            while i<args.len() {match args[i].as_str() {
                "--desktop" => {desktop=true;i+=1;},
                "--chrome" if i+1<args.len()=>{window.chrome=Some(&args[i+1]);i+=2;},
                "--control-style" if i+1<args.len()=>{window.style=Some(&args[i+1]);i+=2;},
                "--app-id" if i+1<args.len()=>{window.app_id=Some(&args[i+1]);i+=2;},
                "--platform" if i+1<args.len()=>{platform=Some(args[i+1].as_str());i+=2;},
                "--template" if i+1<args.len()=>{kind=&args[i+1];i+=2;},
                "--kit-path" if i+1<args.len()=>{kit=Some(Path::new(&args[i+1]));i+=2;},
                _=>return Err(error("unknown/missing scaffold option").into()),
            }}
            let kind=ios::resolve(kind,platform,desktop)?;
            scaffold_configured(Path::new(&args[1]),kind,kit, desktop, &window)?;
            if kind=="android" {println!("Created {}. Build: cd {}/android && ./gradlew assembleDebug; edit src/lib.rs.",args[1],args[1]);}
            else if kind=="ios" {println!("Created {}. Open {}/ios/VoltApp.xcodeproj; edit src/lib.rs (no Swift glue required).",args[1],args[1]);}
            else {println!("Created {}. Run: cargo run --manifest-path {}/Cargo.toml",args[1],args[1]);}
        }
        Some("install-linux") if args.len() == 2 && args[1] == "--help" => println!("{}", linux::HELP),
        Some("install-linux") => linux::run(&args[1..])?,
        Some("bundle" | "release") if args.get(1).is_some_and(|s| s == "--help") && args.len()==2 => {
            println!("{}\n\nManual bundling from a prebuilt binary:\n{}", release::HELP, bundle::HELP)
        }
        // Explicit flags bundle a prebuilt binary; otherwise Cargo.toml metadata.
        Some("bundle") if args.iter().any(|a| a == "--binary") => bundle::run(bundle::BundleOptions::parse(&args[1..])?)?,
        Some("bundle") => release::main(&args[1..], false)?,
        Some("release") => release::main(&args[1..], true)?,
        Some("dev") if args.len()<=2=>dev(Path::new(args.get(1).map_or(".",String::as_str)))?,
        _=>return Err(error("Usage: cargo volt new PATH [--kit-path PATH] [--platform desktop|ios|android] [--template minimal|navigation|mail|settings|agent|ios|android] [--desktop] [--chrome native|custom|overlay|borderless] [--control-style symbols|traffic-lights] [--app-id com.example.my_app]\n       cargo volt dev [PATH] (runs trusted local project; rebuild/restart; apps using Application::dev_state keep state and window)\n       cargo volt bundle [--universal]   (app from [package.metadata.volt.bundle])\n       cargo volt release [--universal]  (Developer ID, notarized app and disk image)\n       cargo volt install-linux --help    (explicit Linux app/icon registration)\n       cargo volt bundle --help").into()),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relocated_desktop_starter_has_no_checkout_dependency() {
        let parent = DevHandoff::new(&std::env::temp_dir()).unwrap();
        let source = parent.0.join("portable");
        scaffold_configured(&source, "navigation", None, false, &Default::default()).unwrap();
        let moved = parent.0.join("relocated");
        fs::rename(source, &moved).unwrap();
        let manifest = fs::read_to_string(moved.join("Cargo.toml")).unwrap();
        assert!(manifest.contains(STARTER_REV) && !manifest.contains("path ="));
        assert!(scaffold_configured(
            &parent.0.join("phone"),
            "ios",
            None,
            false,
            &Default::default()
        )
        .is_err());
    }
    #[test]
    fn scaffold_window_options_are_validated_before_creation() {
        let parent = DevHandoff::new(&std::env::temp_dir()).unwrap();
        let path = parent.0.join("chosen");
        let kit = Path::new(env!("CARGO_MANIFEST_DIR"));
        let options = WindowScaffold {
            chrome: Some("custom"),
            style: Some("traffic-lights"),
            app_id: Some("com.example.chosen"),
        };
        scaffold_configured(&path, "minimal", Some(kit), false, &options).unwrap();
        let source = fs::read_to_string(path.join("src/main.rs")).unwrap();
        assert!(source.contains("fn window_chrome() -> WindowChrome { WindowChrome::Custom }"));
        assert!(source.contains("WindowControlStyle::TrafficLights,"));
        assert!(source.contains(".app_id(\"com.example.chosen\")"));
        assert!(path
            .join("packaging/linux/com.example.chosen.desktop")
            .is_file());
        for options in [
            WindowScaffold {
                app_id: Some("com.bad\nExec=anything"),
                ..Default::default()
            },
            WindowScaffold {
                chrome: Some("bad"),
                ..Default::default()
            },
            WindowScaffold {
                style: Some("bad"),
                ..Default::default()
            },
        ] {
            let invalid = parent.0.join("invalid");
            assert!(
                scaffold_configured(&invalid, "navigation", Some(kit), false, &options).is_err()
            );
            assert!(!invalid.exists());
        }
        assert!(
            scaffold_configured(&parent.0.join("mobile"), "ios", Some(kit), false, &options)
                .is_err()
        );
    }
    #[test]
    fn linux_launcher_matches_generated_identity_and_is_not_installed() {
        let parent = DevHandoff::new(&std::env::temp_dir()).unwrap();
        let destination = parent.0.join("My-Starter");
        scaffold(
            &destination,
            "navigation",
            Path::new(env!("CARGO_MANIFEST_DIR")),
            false,
        )
        .unwrap();
        let id = "dev.volt.my_starter";
        let launcher =
            fs::read_to_string(destination.join(format!("packaging/linux/{id}.desktop"))).unwrap();
        assert!(launcher.contains("Exec=My-Starter\n"));
        assert!(launcher.contains(&format!("StartupWMClass={id}\n")));
        assert!(launcher.contains(&format!("Icon={id}\n")));
        assert!(destination
            .join(format!("packaging/linux/{id}.svg"))
            .is_file());
        assert!(launcher.contains("Terminal=false\n"));
        assert!(!launcher.contains("DBusActivatable=true"));
        let source = fs::read_to_string(destination.join("src/main.rs")).unwrap();
        assert!(source.contains(&format!(".app_id(\"{id}\")")));
        assert!(source.contains("window_buttons(app)"));
        assert_eq!(fs::read_dir(&parent.0).unwrap().count(), 1);
    }
    #[test]
    fn dev_handoff_is_fresh_private_and_removed_on_drop() {
        let directory = DevHandoff::new(&std::env::temp_dir()).unwrap();
        let path = directory.0.clone();
        let second = DevHandoff::new(&std::env::temp_dir()).unwrap();
        assert_ne!(path, second.0);
        fs::write(path.join("state.json"), "private test state").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        }
        drop(directory);
        assert!(!path.exists());
        assert!(second.0.is_dir());
    }
    #[test]
    fn dev_handoff_never_reuses_existing_directory_or_file() {
        let parent = DevHandoff::new(&std::env::temp_dir()).unwrap();
        let directory = parent.0.join("existing");
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("sentinel"), "retained").unwrap();
        assert!(DevHandoff::create_at(directory.clone()).is_err());
        assert_eq!(
            fs::read_to_string(directory.join("sentinel")).unwrap(),
            "retained"
        );
        let file = parent.0.join("file");
        fs::write(&file, "retained").unwrap();
        assert!(DevHandoff::create_at(file.clone()).is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), "retained");
    }
    #[cfg(unix)]
    #[test]
    fn dev_handoff_refuses_symlink_without_touching_target() {
        let parent = DevHandoff::new(&std::env::temp_dir()).unwrap();
        let victim = parent.0.join("target");
        fs::create_dir(&victim).unwrap();
        fs::write(victim.join("sentinel"), "retained").unwrap();
        let link = parent.0.join("link");
        std::os::unix::fs::symlink(&victim, &link).unwrap();
        assert!(DevHandoff::create_at(link).is_err());
        assert_eq!(
            fs::read_to_string(victim.join("sentinel")).unwrap(),
            "retained"
        );
    }
    #[test]
    fn every_template_uses_application_and_does_not_claim_a_backend() {
        for kind in ["minimal", "navigation", "mail", "settings", "agent"] {
            let s = template(kind).unwrap();
            assert!(s.contains("Application::new"));
            assert!(s.contains(".motion(Motion::Default)"), "{kind}");
        }
        assert!(template("unknown").is_err());
    }
    #[test]
    fn every_template_defaults_to_catalog_chrome_with_a_safe_drag_header() {
        for kind in ["minimal", "navigation", "mail", "settings", "agent"] {
            for desktop in [false, true] {
                let source = template(kind).unwrap();
                let source = if desktop {
                    desktop_template(source, kind)
                } else {
                    source
                };
                assert!(
                    source.contains(".chrome(window_chrome())"),
                    "{kind}, desktop={desktop}"
                );
                assert!(source.contains("WindowChrome::Overlay"));
                assert!(source.contains("WindowChrome::Native"));
                assert!(source.contains("WindowChrome::Custom"));
                assert!(source.contains(".app_id(\"dev.volt.my_app\")"));
                assert!(source.contains(".window_actions("));
                assert!(source.contains(".on_window_state("));
                assert!(source.contains("window_controls_with_style("));
                assert!(source.contains("cfg!(target_os = \"macos\")"));
                if kind == "minimal" {
                    assert!(source.contains("window_header(text("));
                    assert!(source.contains(".height(60.)"));
                    assert!(source.contains(".key(\"window-header\")"));
                    assert!(source.contains("{ 96. } else { 20. }"));
                } else {
                    // The split view brings the drag header, the window-control
                    // lane and the narrow-window drawer.
                    assert!(source.contains("navigation_split_view("));
                    assert!(source.contains(".key(place.key(\"destinations\"))"));
                    assert!(source.contains(".drawer_open(app.nav_open)"));
                    assert!(source.contains(".on_drawer_change("));
                    assert!(source.contains(".sidebar_width(app.sidebar_width.unwrap_or(248.))"));
                    assert!(source.contains(".on_sidebar_resize("));
                    assert!(!source.contains("fn window_header"), "no dead helper");
                }
                assert!(!source.contains("WindowChrome::Borderless"));
                assert!(!source.contains("WindowBackground::Blur"));
                assert_eq!(source.matches(".run()").count(), 1);
                assert_eq!(source.contains(".desktop(desktop(),"), desktop);
            }
        }
    }
    #[test]
    fn every_template_uses_the_catalog_zinc_palette_in_both_modes() {
        for kind in ["minimal", "navigation", "mail", "settings", "agent"] {
            for desktop in [false, true] {
                let source = template(kind).unwrap();
                let source = if desktop {
                    desktop_template(source, kind)
                } else {
                    source
                };
                assert_eq!(
                    source.matches(".theme_with(theme)").count(),
                    1,
                    "{kind}, desktop={desktop}"
                );
                assert_eq!(source.matches("fn theme<C>(").count(), 1);
                assert!(source.contains("if system == ThemeMode::Dark"));
                assert!(source.contains("Palette::zinc_dark()"));
                assert!(source.contains("Palette::zinc_light()"));
                assert!(!source.contains("Palette::dark()"), "not the warm default");
                assert!(!source.contains("Palette::light()"));
            }
        }
    }
    #[test]
    fn scaffold_never_overwrites_and_preserves_custom_paths() {
        let dir = std::env::temp_dir().join(format!("volt-scaffold-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let dest = dir.join("mail-app");
        scaffold(&dest, "mail", Path::new(env!("CARGO_MANIFEST_DIR")), false).unwrap();
        let original = fs::read(dest.join("Cargo.toml")).unwrap();
        assert!(String::from_utf8_lossy(&original).contains("resolver = \"3\""));
        let source = fs::read_to_string(dest.join("src/main.rs")).unwrap();
        assert!(source.contains(".chrome(window_chrome())"));
        assert!(source.contains(".title(\"Mailbox\")"));
        let readme = fs::read_to_string(dest.join("README.md")).unwrap();
        assert!(readme.contains("native traffic lights"));
        assert!(readme.contains("navigation_split_view"));
        assert!(readme.contains("drag the divider to resize the sidebar"));
        assert!(readme.contains("Background blur/transparency is not forced"));
        assert!(readme.contains("Catalog's neutral Zinc palette"));
        assert!(scaffold(
            &dest,
            "settings",
            Path::new(env!("CARGO_MANIFEST_DIR")),
            false
        )
        .is_err());
        assert_eq!(fs::read(dest.join("Cargo.toml")).unwrap(), original);
        assert!(scaffold(
            &dir.join("bad;name"),
            "minimal",
            Path::new(env!("CARGO_MANIFEST_DIR")),
            false
        )
        .is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
