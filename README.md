# Volt UI Kit

Native desktop interfaces in plain Rust, drawn on the GPU.

[Guides](docs/README.md) · [Documentation landing page](docs/index.html) ·
[Examples](examples/README.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

**Pre-1.0:** macOS is the primary native platform. Rust 1.89+ is required.
See the [platform support matrix](docs/platform-support.md) for implemented,
experimental and unsupported capabilities, separate from build and runtime evidence.

Write a function from your state to a tree of elements. Volt UI Kit lays it
out, draws it with [Vello](https://github.com/linebender/vello) on Metal, DX12
or Vulkan (with a CPU fallback), handles input, focus and accessibility, and
calls your closures when something happens. The Rust frontend needs no markup
language or webview. The optional JSON frontend is data-only; application
behavior stays in Rust.

![The Catalog's analytics dashboard in dark mode](docs/images/dashboard-dark.png)

```rust
use volt_ui_kit::{native::Application, ui::prelude::*};

#[derive(Default)]
struct App {
    count: u32,
}

fn view(app: &App) -> Element<App> {
    vstack![
        text(format!("Clicked {} times", app.count)).font_size(24.),
        button("Click me")
            .key("add")
            .variant(ButtonVariant::Primary)
            .on_click(|app: &mut App| app.count += 1),
    ]
    .padding(24., Edge::All)
    .gap(12., Axis::Vertical)
    .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new("Counter", App::default(), view).run()
}
```

## Try the complete Catalog

From a checkout of this repository:

```sh
./scripts/run_catalog.sh
```

Builds and opens the full GPU Catalog, including macOS desktop services and
local notifications, with app packaging handled automatically. Permission is
requested only when you click the notification permission button. Use
`--check` to build/verify without opening it. Requires Cargo, Python 3 and, on
macOS, the command-line tools. Individual library features remain optional.

For the new interactive recipes, choose **Motion studio**, **Instruments** or
**Image** in the Catalog. The same Rust examples run in the
[live component reference](https://danieldear.github.io/volt-ui-kit/reference/)
after the corresponding documentation revision is deployed.

## Experimental Rust-first iOS apps

Write iPhone apps in Rust: [the iOS guide](docs/ios-prototype.md). iOS supplies
the navigation bar and back swipe, scrolling, switches, sliders and the
keyboard; Volt draws your pages in iOS's colours and system font, or in your
own brand. Generate an app with
`cargo volt new my-ios-app --platform ios --kit-path /path/to/volt-ui-kit`;
no per-app Swift is needed. The [iPhone gallery](examples/ios-gallery) shows
every part, including a branded shop, and its UI tests run on a physical
iPhone. An [experimental Android host/template](docs/android-prototype.md)
shares the Rust layer. Neither mobile path is production support yet; desktop
remains the primary supported host.

## Highlights

- **Plain Rust.** Views are functions and callbacks are closures over your own
  state type. Conditionals, loops and reusable components are ordinary Rust.
- **Application components.** Buttons, fields, selects, date pickers, menus, dialogs,
  command palettes, tables, trees, virtual lists, split panes, toasts and
  interactive charts.
- **Themes you define.** Every colour role is yours to set, from code or a JSON
  theme file that reloads live, with contrast checks built in. Bring any SVG
  icon set.
- **GPU first.** Vello renders on the GPU through wgpu, falls back to the CPU
  automatically. Rendering is event-driven; animations and application tasks
  can still wake the app.
- **Desktop integration.** Window chrome and blur, native menus and tray, file
  panels, notifications, commands with shortcuts, close guards and `.app`
  bundles (macOS first). Optional custom chrome embeds controls in the existing app layout (native macOS
  traffic lights, inline Linux/Windows controls), with live Native/Custom/Borderless switching; see [window chrome](docs/windows-and-rendering.md#custom-controls-and-live-mode-switching).
- **Accessible.** Roles, labels, values and actions go to screen readers
  through AccessKit, with full keyboard navigation.
- **App-owned navigation.** Typed route links, bounded Back/Forward history and
  standalone keyboard-accessible web links. Browser opening is explicit; see
  [navigation and links](docs/components.md#typed-navigation-and-web-links).
- **Deliberate motion.** Interactive 2D transforms, keyed/shared layout transitions,
  bounded drag momentum, pose timelines and animated text, alongside spring
  responses and staggered entrances. Sliding carousels, scroll-triggered reveals,
  bottom sheets and floating quick actions are showcased in Motion studio.
  Logical-pixel scaling and reduced-motion support. See [motion recipes](docs/styling-and-themes.md#animation-and-transitions).
- **A fast dev loop.** `cargo volt dev` rebuilds on save and restarts the app
  with its state and window position intact.

![The Theme editor in light mode](docs/images/theme-editor-light.png)

## Try it

```sh
git clone https://github.com/danieldear/volt-ui-kit
cd volt-ui-kit
./scripts/run_catalog.sh
```

The launcher enables all demo capabilities and handles the identified macOS
app bundle required by local notifications. It does not request permission or
send a notification automatically. Run it from a **repository checkout**, not
an extracted crates.io source package; source-maintenance scripts are not
shipped in the crate.

For targeted component development, direct Cargo launches accept example
arguments after `--`:

```sh
cargo run --release --locked --features native-gpu,native-desktop --example catalog -- --page dashboard --theme dark --accent violet
```

Direct launches do not package an app: the command above supports GPU drawing,
menus and file panels, but not the local-notification demo. Adding
`native-notifications` alone is not enough on macOS; use the launcher for that
end-to-end test. For software-only component testing, use `--features native`.
See [examples](examples/README.md#catalog-launch-modes) for the launch modes.
Button, Select and Table Code panels also provide complete runnable Rust programs.
See [component recipes](examples/README.md#runnable-component-recipes) for the
eight sample commands and copied-program setup.

## Use it

Version **0.6.0** is prepared in this repository but is **not published on
crates.io**. Until publication, depend on it from Git:

```toml
[dependencies]
volt-ui-kit = { git = "https://github.com/danieldear/volt-ui-kit", features = ["native-gpu"] }
```

For reproducible applications, pin the Git dependency to a reviewed commit
with `rev = "<full-commit-sha>"` and commit `Cargo.lock`. No crates.io release
or stable API is implied by the current package version.

Or start from a desktop template. Its manifest pins a toolkit Git revision; no sibling checkout is required. Use `--kit-path` for local toolkit development (still required for mobile hosts). Commit Cargo.lock after the first build.

```sh
cargo install --locked --git https://github.com/danieldear/volt-ui-kit --features dev-tools --bin cargo-volt
cargo volt new my-app --template navigation
cargo volt dev my-app
```

On Linux, register a built app's matching icon and launcher explicitly with
[`cargo volt install-linux`](docs/windows-and-rendering.md#linux-identity-launchers-and-backend-diagnostics).
This avoids generic Wayland icons; `new` and `run` never install anything.

Desktop templates include shared integrated-header controls and Linux app
identity/launcher metadata. The launcher is opt-in, never auto-installed; macOS
keeps native traffic lights. See [window controls and Linux diagnostics](docs/windows-and-rendering.md#linux-identity-launchers-and-backend-diagnostics).


| Feature | Adds |
| --- | --- |
| `native` | A window with software drawing, text, images, clipboard, IME and accessibility |
| `native-gpu` | GPU drawing with Vello (implies `native`) |
| `native-desktop` | macOS integrations; Linux portals, notifications, checked Trash and supported tray hosts |
| `native-notifications` | macOS local / Linux immediate notifications |
| `native-webview` | Experimental macOS/Windows video-only embeds; other hosts keep the drawn fallback ([limits](docs/components.md#video)) |
| `rust-ui` / `declarative` | The builders and runtime without a window, for custom hosts |
| `dev-tools` | The `cargo volt` command |
| `rendering` / `rendering-gpu` | Shared drawing adapters without desktop window/clipboard integration |
| `mobile` | Experimental touch controller for a platform-owned view; see the iOS prototype |

Rust 1.89 or newer.

## Status

Version 0.6.0, pre-1.0. macOS on Apple silicon is the primary native acceptance
platform. Linux has recorded user/VM runtime acceptance on selected desktops;
that is not every compositor, driver or revision. Windows has CI build/headless
coverage but incomplete native runtime acceptance. The
[platform matrix](docs/platform-support.md) records these distinctions. Check
[Actions](https://github.com/danieldear/volt-ui-kit/actions) for actual remote
results; configured jobs are not evidence of a passing run. The core compiles to
WebAssembly; an [experimental browser host](docs/web-prototype.md) now renders the original Catalog components directly in the documentation, with WebGPU/software rendering. This is not full web parity. Expect API changes before 1.0.

Linux native backdrop blur now negotiates modern and legacy Wayland protocols;
Catalog reports the request status and unsupported cases. The compositor still
controls the visible effect. See [Linux blur and diagnostics](docs/windows-and-rendering.md#linux-desktop-blur).

## Documentation

- [Getting started](docs/getting-started.md)
- [Building interfaces](docs/building-uis.md)
- [Components](docs/components.md) — including [component spacing overrides](docs/components.md#customizing-component-spacing)
- [Styling and themes](docs/styling-and-themes.md)
- [Windows and rendering](docs/windows-and-rendering.md)
- [Application services](docs/app-services.md)
- [JSON interfaces](docs/json-ui.md)
- [Architecture](docs/architecture.md)
- [Platform support and verification](docs/platform-support.md)
- [Async work and responsive events](docs/async-and-events.md)
- [Examples](examples/README.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md)

## Preview the documentation site

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory docs
# Open http://127.0.0.1:8000
```

The site uses local assets, an OFL-licensed display font, system interface
fonts and no analytics. Prose stays static; opt-in live component previews use a small JavaScript/WASM browser host.
GitHub Pages publishing is a separate, manual maintainer step; see the
[public-release checklist](docs/public-release.md). The landing page leads to
the [component reference](docs/reference/index.html) and HTML how-to guides.
The reference includes source-backed Rust excerpts, API notes and toolkit-rendered
previews. See [site maintenance](docs/site-maintenance.md) to regenerate them.

## Security and maintenance

Report vulnerabilities using the [security policy](SECURITY.md), not public
issues. Dependency alerts, scheduled advisory checks, redacted history scans
and SHA-pinned workflows help maintain the project; they do not certify that
application code or native dependencies are free of vulnerabilities.

## License

MIT. See [LICENSE](LICENSE) and [third-party notes](docs/third-party.md).

## Publishing

A merged PR, package version or Git tag does not upload a crate. Maintainers:
follow the [crates.io publication checklist](docs/public-release.md#publish-the-crate)
for package verification, account prerequisites and the separately approved
`cargo publish` operation. `cargo push` is not a Cargo command.

### Experimental live web components

Try real Rust components in a browser rather than static images. The separate,
opt-in web host supports a first slice of buttons, tabs, editable forms and
scrolling, with WebGPU preferred and clearly labeled software fallback. This
is not full browser/desktop parity. See the [web setup and limitations](docs/web-prototype.md).

```sh
python3 scripts/build_web.py  # requires wasm32 target and wasm-bindgen-cli 0.2.129
python3 -m http.server 8768 --bind 127.0.0.1 --directory docs
# Open http://127.0.0.1:8768/index.html or /reference/index.html
```

Linux desktop services use optional Rust D-Bus adapters, not GTK or a WebView.
See [Linux desktop services](docs/app-services.md#linux-desktop-services) for
portal dialogs, default-app dispatch, notifications, checked Trash and tray limits.

### Port one screen

[From egui](docs/porting/from-egui.md) · [From Iced](docs/porting/from-iced.md) · [From Tauri or Electron](docs/porting/from-tauri.md). For coding assistants use [llms.txt](llms.txt) or [the source examples](llms-full.txt) from the same revision as your dependency.
