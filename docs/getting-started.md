# Getting started

Volt UI Kit builds desktop interfaces in plain Rust. You write a function from
your application state to a tree of elements; the kit lays it out, draws it on
the GPU (or the CPU as a fallback), routes input and accessibility, and calls
your Rust closures when something happens.

## Add the dependency

Version **0.6.0** is prepared in the repository but is not yet on crates.io.
Use a Git or path dependency until it is published:

```toml
[dependencies]
volt-ui-kit = { git = "https://github.com/danieldear/volt-ui-kit", features = ["native-gpu"] }
# or, from a local checkout:
# volt-ui-kit = { path = "../volt-ui-kit", features = ["native-gpu"] }
```

Rust 1.89 or newer is required. Pin a reviewed Git revision using `rev` and
commit your app's `Cargo.lock` for reproducibility; a moving default branch is
not a versioned release.

### Features

Nothing is enabled by default; pick what your application needs.

| Feature | Adds |
| --- | --- |
| `native` | A window host: winit, cosmic-text, software drawing (tiny-skia), images, clipboard, IME and AccessKit accessibility. Includes `rust-ui`. |
| `native-gpu` | GPU drawing with Vello on wgpu (Metal, DX12 or Vulkan), with automatic software fallback. Includes `native`. |
| `native-desktop` | macOS integrations; Linux portal dialogs, file actions, immediate notifications, checked Trash and supported tray hosts. |
| `native-notifications` | macOS local notifications; Linux immediate desktop notifications. |
| `rust-ui` | The Rust builders (`ui` module) without a window, for custom hosts. |
| `declarative` | The validated document tree, runtime and optional JSON frontend. |
| `dev-tools` | The `cargo volt` command: project templates, a rebuild-and-restart dev loop, and macOS app bundles. |

Most applications want `native-gpu`. Add `native-desktop` for menus and file
panels.

## Your first window

```rust,no_run
use volt_ui_kit::{native::Application, ui::prelude::*};

#[derive(Default)]
struct App {
    count: u32,
}

fn view(app: &App) -> Element<App> {
    vstack![
        text(format!("Clicked {} times", app.count))
            .font_size(24.)
            .font_weight(600),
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
    Application::new("Counter", App::default(), view)
        .size(480, 320)
        .run()
}
```

- `App` is your state. The kit never owns or copies it.
- `view` describes the screen for the current state. It runs once at start and
  again after every callback, so keep it free of I/O and side effects.
- Callbacks receive `&mut App`. Change state there; the next `view` shows it.
- `.key("add")` gives the button a stable identity, so focus and animation
  survive recomposition. Key every interactive element in a dynamic list.

`Application` defaults to the system light/dark theme, GPU drawing when
compiled in, and an ordinary native title bar. See
[Windows and rendering](windows-and-rendering.md) to change that.

## Start from a template

`cargo volt` creates a project and runs it with automatic rebuilds:

```sh
# From a checkout of this repository:
cargo install --locked --path . --features dev-tools --bin cargo-volt

cargo volt new my-app --template navigation
cargo volt dev my-app
```

Desktop starters use a pinned Git dependency by default, so moving the project
does not require a sibling toolkit checkout. Commit the generated Cargo.lock
after the first build. Use `--kit-path /path/to/volt-ui-kit` for local toolkit
development; the iOS and Android host templates still require that option.
The pin is deliberate: update it explicitly after validating a newer toolkit
revision. Bundle/release commands use `--locked` and require an up-to-date lockfile.

Templates: `minimal`, `navigation`, `mail`, `settings` and `agent`. Add
`--desktop` for macOS menus and a tray item. `new` never overwrites an existing
directory. All but `minimal` start from `navigation_split_view`, the Catalog's
own sidebar-and-detail shell, with a sidebar you resize by dragging its
divider. All templates wire window actions through the shared header/control
helpers. Linux defaults to integrated Custom controls (editable Symbols or
TrafficLights); macOS keeps native integrated traffic lights, and Windows keeps
native decorations. No extra global title bar is added. The app ID and generated
`packaging/linux/*.desktop` entry and editable SVG icon match; nothing is installed or run.
After `cargo build --release`, use `cargo volt install-linux --binary target/release/my-app --app-id dev.volt.my_app --name "My App" --icon packaging/linux/dev.volt.my_app.svg`
to explicitly register your Linux app for proper menu/taskbar identity. The binary
stays at that path; use `--replace` to update a registration made by this command.
See [Linux identity and diagnostics](windows-and-rendering.md#linux-identity-launchers-and-backend-diagnostics)
for backend selection, launcher setup and capability limits.

You can choose these at creation (desktop templates only):

```sh
cargo volt new my-workspace --kit-path /path/to/volt-ui-kit --template navigation --chrome custom --control-style traffic-lights --app-id com.example.my_workspace
```

`--chrome native` keeps the system title bar; `borderless` intentionally hides
controls. The generated helpers remain editable Rust, not a mandatory app shell.

Every template also uses the Catalog's colours:
its `theme()` function picks `Palette::zinc_light()` or `Palette::zinc_dark()`
to match the system appearance (see
[Built-in palettes](styling-and-themes.md#built-in-palettes)).

`cargo volt dev` watches your sources, rebuilds on save and restarts the app
after a successful build; a failed build leaves the running app alone. Apps that
call [`Application::dev_state`](app-services.md#the-development-loop) keep their
state and window position across restarts.

## Explore the components

The Catalog example shows components with live previews, source code,
API tables, themes and a working dashboard. From a repository checkout:

```sh
./scripts/run_catalog.sh
```

This is the recommended full-demo path: it enables GPU, desktop integrations
and notifications, builds and signs an identified macOS `.app`, registers it
before launch, and opens it. Notification permission is requested only when
you click its button. The launcher requires Cargo and Python 3; macOS also
needs the command-line tools. Use `--check` to build/verify without opening.
The script is a repository tool, not part of the crates.io package.

For targeted component development or snapshot flags, launch directly:

```sh
cargo run --release --locked --features native-gpu,native-desktop --example catalog -- --page dashboard --theme dark --accent violet
```

That direct command does **not** package the app or enable the notification
adapter; use the full launcher for the notification demo. `--features native`
is the software-only alternative. See the [launch-mode table](../examples/README.md#catalog-launch-modes).

Useful direct flags: `--page dashboard`, `--theme light|dark`, `--accent violet`.
Page names are the sidebar titles in lowercase with hyphens, for example
`--page theme-editor` or `--page form-inputs`. These flags are not accepted by
the launcher script, which intentionally only accepts `--check` and `--help`.

## Platform support

| Platform | Status |
| --- | --- |
| macOS 11+ | Primary platform; tested on Apple silicon with Metal. |
| Windows | Cross-compilation checked; headless CI configured (DX12). Native runtime not yet validated. |
| Linux | Cross-compilation checked; headless CI configured (Vulkan, X11/Wayland). Native runtime not yet validated. |
| iOS | [Experimental host/template](ios-prototype.md): Rust pages with UIKit's bar, scrolling, controls and keyboard, no per-app Swift. UI tests pass on a physical iPhone; still experimental. |
| Android | [Experimental host/template](android-prototype.md): Rust UI + shared SurfaceView/JNI/native editor; APK/emulator validation separate from hardware GPU acceptance. |
| WebAssembly | [Experimental browser host](web-prototype.md): live Rust buttons, tabs, forms and scrolling with WebGPU/software rendering; not full web parity. |

## Next

- [Building interfaces](building-uis.md): state, callbacks, keys, layout and scrolling.
- [Components](components.md): everything from buttons to tables and charts.
- [Styling and themes](styling-and-themes.md): colours, custom themes, icons, effects and motion.
- [Application services](app-services.md): background work, commands, files, menus and packaging.
