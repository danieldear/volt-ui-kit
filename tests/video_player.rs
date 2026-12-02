#![cfg(feature = "rust-ui")]
//! Video slots report where a host should place its platform player.
use volt_ui_kit::{
    declarative::{
        embed::{Embed, VideoSource},
        Bindings, Runtime, TextMetrics,
    },
    ui::prelude::*,
    Viewport,
};

struct Metrics;
impl TextMetrics for Metrics {
    fn measure(&mut self, t: &str, size: f32, w: f32) -> [f32; 2] {
        [(t.chars().count() as f32 * size * 0.5).min(w), size * 1.2]
    }
}
#[derive(Default)]
struct App {
    opened: Option<String>,
}

fn view(dialog_open: bool, scroll: f32) -> Element<App> {
    let source = VideoSource::url("https://example.invalid/clip.mp4").unwrap();
    vstack![
        vstack![
            vstack![].key("spacer").height(scroll),
            video_player(source)
                .key("clip")
                .title("Market wrap")
                .width(320.)
                .on_open(|app: &mut App, url| app.opened = Some(url.to_string())),
            vstack![].key("tail").height(400.),
        ]
        .key("page")
        .scroll(Scroll::Vertical)
        .height(300.),
        dialog(text("Modal"))
            .key("modal")
            .open(dialog_open)
            .on_dismiss(|_: &mut App| {}),
    ]
    .padding(10., Edge::All)
    .into()
}

fn layout(dialog_open: bool, scroll: f32) -> Runtime {
    let (doc, handlers) = view(dialog_open, scroll).build().unwrap().into_parts();
    let mut runtime = Runtime::new(doc, &handlers, &Bindings::default()).unwrap();
    runtime
        .layout(
            Viewport::new(800., 800., 2.).unwrap(),
            &Bindings::default(),
            &mut Metrics,
        )
        .unwrap();
    runtime
}

#[test]
fn slot_reports_logical_bounds() {
    let embeds = layout(false, 0.).embeds();
    assert_eq!(embeds.len(), 1);
    let frame = &embeds[0];
    assert_eq!(frame.id, "clip");
    assert_eq!(frame.bounds, [10., 10., 320., 180.]);
    assert_eq!(frame.visible_bounds, frame.bounds);
    assert_eq!(frame.radius, 12.);
    assert!(frame.visible);
    let Embed::Video { source, .. } = &frame.content else {
        panic!("video content");
    };
    assert_eq!(source.external_url(), "https://example.invalid/clip.mp4");
}

#[test]
fn clipped_slots_report_their_visible_part() {
    // The page is 300 tall; a 200 spacer leaves 100 of the 180 showing.
    let frame = layout(false, 200.).embeds().remove(0);
    assert_eq!(frame.bounds, [10., 210., 320., 180.]);
    assert_eq!(frame.visible_bounds, [10., 210., 320., 100.]);
    assert!(frame.visible);
    // Fully scrolled away: either absent (hosts remove the view) or hidden.
    assert!(layout(false, 320.).embeds().iter().all(|f| !f.visible));
}

#[test]
fn overlays_hide_native_players() {
    let frame = layout(true, 0.).embeds().remove(0);
    assert!(!frame.visible, "a native view would draw over the dialog");
}

#[test]
fn players_without_a_key_are_rejected() {
    let source = VideoSource::youtube("dQw4w9WgXcQ").unwrap();
    let player: Element<App> = video_player(source).width(320.).into();
    assert!(player.build().is_err());
}
