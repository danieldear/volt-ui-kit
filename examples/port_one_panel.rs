//! Port one settings panel without replacing a message-based domain model.
use volt_ui_kit::{native::Application, ui::prelude::*};

#[derive(Default)]
struct App {
    settings: Settings,
    unrelated: usize,
}
#[derive(Default)]
struct Settings {
    enabled: bool,
}
enum Message {
    Toggle,
}
impl Settings {
    fn update(&mut self, msg: Message) {
        match msg {
            Message::Toggle => self.enabled = !self.enabled,
        }
    }
}
fn panel(s: &Settings) -> Element<Settings> {
    button(if s.enabled { "Enabled" } else { "Disabled" })
        .key("toggle-setting")
        .on_click(|s: &mut Settings| s.update(Message::Toggle))
        .into()
}
fn view(app: &App) -> Element<App> {
    vstack![
        text(format!("Other app state: {}", app.unrelated)),
        panel(&app.settings).map_state(|app: &mut App| &mut app.settings),
    ]
    .into()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    Application::new("Port one panel", App::default(), view).run()
}
#[cfg(test)]
mod tests {
    use super::*;
    use volt_ui_kit::{
        declarative::{Bindings, Runtime},
        native::RasterPainter,
        Viewport,
    };
    #[test]
    fn routed_activation_only_changes_the_child() {
        let mut app = App {
            unrelated: 17,
            ..App::default()
        };
        let (doc, mut actions) = view(&app).build().unwrap().into_parts();
        let bindings = Bindings::default();
        let mut runtime = Runtime::new(doc, &actions, &bindings).unwrap();
        let viewport = Viewport::new(400., 300., 1.).unwrap();
        runtime
            .layout(viewport, &bindings, &mut RasterPainter::new(viewport))
            .unwrap();
        runtime.focus_next(false);
        assert_eq!(runtime.focused(), Some("toggle-setting"));
        runtime.key_down();
        runtime.key_up(&mut actions, &mut app).unwrap();
        assert!(app.settings.enabled);
        assert_eq!(app.unrelated, 17);
    }
}
