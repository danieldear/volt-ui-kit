//! Optional native host: software rasterization or opt-in Vello GPU drawing.
//! Native backdrop blur is an OS request, not a widget-renderer blur simulation.
mod accessibility;
mod application;
pub use application::{Application, RendererPreference};
mod backdrop;
pub use backdrop::{BackdropProtocol, BackdropStatus, BackdropUnavailable};
mod identity;
pub use identity::{LinuxBackend, WindowBackend, WindowDiagnostics};
mod chrome;
pub use chrome::WindowState;
mod commands;
#[cfg(target_os = "linux")]
pub mod linux_backdrop;
pub use commands::{
    ApplicationRequest, CloseDecision, CloseReason, Command, CommandDispatch, CommandInfo,
    CommandRegistry, Shortcut,
};
mod assets;
pub mod clipboard;
pub mod file_dialog;
pub mod files;
pub mod links;
#[cfg(all(
    target_os = "linux",
    any(feature = "native-desktop", feature = "native-notifications")
))]
pub mod linux_services;
#[cfg(target_os = "macos")]
mod macos_chrome;
#[cfg(all(target_os = "macos", feature = "native-gpu"))]
mod macos_material;
pub mod notifications;
pub mod text_menu;
#[cfg(all(
    feature = "native-webview",
    any(target_os = "macos", target_os = "windows")
))]
mod webview;
pub(crate) use crate::rendering::raster;
pub mod system;
#[cfg(feature = "native-gpu")]
pub(crate) use crate::rendering::gpu;
#[cfg(feature = "native-gpu")]
pub(crate) use crate::rendering::gpu_scene;
pub use assets::{decode_image, load_image};
#[cfg(feature = "native-gpu")]
pub use gpu::GpuOffscreenRenderer;
#[cfg(feature = "native-gpu")]
pub use gpu_scene::{estimate_gpu_scene, GpuSceneEstimate};
#[cfg(all(test, feature = "native-gpu"))]
mod gpu_tests;
mod messages;
pub use messages::{UiSendError, UiSender};
mod window;
pub use raster::{font_families, register_font, Damage, RasterPainter};
pub use window::{
    load_document, run, run_ui, run_ui_with_messages, run_ui_with_messages_and_theme,
    run_ui_with_options, run_ui_with_theme, run_with_options, NativeOptions, SurfaceOptions,
    WindowBackground, WindowChrome, WindowOptions,
};
