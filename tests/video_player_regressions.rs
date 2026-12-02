#![cfg(feature = "rust-ui")]
use volt_ui_kit::{
    declarative::{
        embed::{VideoSource, WebLoad},
        Bindings, Runtime, TextMetrics,
    },
    ui::{prelude::*, VideoPlayer},
    Viewport,
};
struct Metrics;
impl TextMetrics for Metrics {
    fn measure(&mut self, text: &str, size: f32, width: f32) -> [f32; 2] {
        [
            (text.chars().count() as f32 * size * 0.5).min(width),
            size * 1.2,
        ]
    }
}
fn mount(element: Element<()>, size: [f32; 2]) -> Runtime {
    let (doc, handlers) = element.build().unwrap().into_parts();
    let mut runtime = Runtime::new(doc, &handlers, &Bindings::default()).unwrap();
    runtime
        .layout(
            Viewport::new(size[0], size[1], 1.).unwrap(),
            &Bindings::default(),
            &mut Metrics,
        )
        .unwrap();
    runtime
}
fn direct() -> VideoPlayer<()> {
    video_player(VideoSource::url("https://example.invalid/test.mp4").unwrap())
        .key("clip")
        .width(320.)
}
#[test]
fn invisible_and_translucent_subtrees_use_the_drawn_fallback() {
    for opacity in [0., 0.5] {
        let r = mount(vstack![direct()].opacity(opacity).into(), [400., 300.]);
        assert!(
            !r.embeds()[0].visible,
            "native surface must not ignore inherited opacity {opacity}"
        );
    }
}
#[test]
fn translated_video_obeys_the_stationary_scroll_view_clip() {
    let r = mount(
        vstack![
            vstack![].height(100.),
            vstack![direct().transform(Transform2D::new().translate(0., -50.))]
                .height(100.)
                .scroll(Scroll::Vertical)
        ]
        .into(),
        [400., 300.],
    );
    let f = &r.embeds()[0];
    assert_eq!(f.visible_bounds, [0., 100., 320., 100.]);
}
#[test]
fn unsupported_rotation_uses_fallback_not_an_unrotated_native_rectangle() {
    let r = mount(
        vstack![direct().transform(Transform2D::new().rotate(20.))].into(),
        [400., 300.],
    );
    assert!(!r.embeds()[0].visible);
}
#[test]
fn malformed_public_enum_variants_cannot_bypass_builder_validation() {
    let el: Element<()> = video_player(VideoSource::Url("file:///etc/passwd".into()))
        .key("invalid")
        .into();
    assert!(el.build().is_err());
}
#[test]
fn circular_clip_and_rounded_ancestors_cannot_be_covered_by_a_rectangle() {
    let r = mount(vstack![direct().clip(Clip::Circle)].into(), [400., 300.]);
    assert!(!r.embeds()[0].visible);
    let r = mount(
        vstack![direct()].rounded(20.).clip(Clip::Rounded).into(),
        [400., 300.],
    );
    assert!(!r.embeds()[0].visible);
}
#[test]
fn uniform_scale_updates_native_radius_and_logical_geometry() {
    let r = mount(
        vstack![direct()
            .rounded(12.)
            .transform(Transform2D::new().scale(0.5, 0.5))]
        .into(),
        [400., 300.],
    );
    assert!(r.embeds()[0].visible);
    assert_eq!(r.embeds()[0].radius, 6.);
    assert_eq!(r.embeds()[0].bounds[2], 160.);
}
#[test]
fn explicit_rounding_overrides_player_defaults() {
    for radius in [0., 24.] {
        let r = mount(vstack![direct().rounded(radius)].into(), [400., 300.]);
        assert_eq!(r.embeds()[0].radius, radius);
    }
}
#[test]
fn native_frames_report_all_fallback_semantics_for_host_replacement() {
    let r = mount(
        vstack![direct().title("Demo").on_open(|_: &mut (), _| {})].into(),
        [400., 300.],
    );
    let f = &r.embeds()[0];
    assert!(f.fallback_ids.contains(&"clip".into()));
    assert!(f.fallback_ids.contains(&"clip-open".into()));
    assert!(f.visible);
}
#[test]
fn tooltip_is_not_covered_by_a_native_player() {
    let r = mount(
        vstack![
            direct(),
            tooltip(
                "Help",
                button("Target").key("target").on_click(|_: &mut ()| {})
            )
            .key("help")
        ]
        .into(),
        [600., 600.],
    );
    let mut r = r;
    r.focus_next(false);
    assert_eq!(r.focused(), Some("target"));
    r.layout(
        Viewport::new(600., 600., 1.).unwrap(),
        &Bindings::default(),
        &mut Metrics,
    )
    .unwrap();
    assert!(r.boxes().iter().any(|b| b.id == "help-tooltip"));
    assert!(!r.embeds()[0].visible);
}
#[test]
fn youtube_requires_a_usable_viewport_and_does_not_autoplay_a_sliver() {
    let yt = || {
        video_player(VideoSource::youtube("dQw4w9WgXcQ").unwrap())
            .key("yt")
            .width(480.)
            .autoplay(true)
    };
    let r = mount(
        vstack![vstack![].height(299.), yt()]
            .height(300.)
            .scroll(Scroll::Vertical)
            .into(),
        [600., 300.],
    );
    let f = &r.embeds()[0];
    let autoplay = matches!(f.content.web_load("com.example.qa"), WebLoad::Url { url, .. } if url.contains("autoplay=1"));
    assert!(!(f.visible && autoplay));
    let small = mount(
        vstack![video_player(VideoSource::youtube("dQw4w9WgXcQ").unwrap())
            .key("small")
            .width(320.)]
        .into(),
        [600., 600.],
    );
    assert!(
        !small.embeds()[0].visible,
        "YouTube requires at least 200x200 viewport pixels"
    );
}
#[test]
fn only_one_youtube_player_may_autoplay() {
    let r = mount(
        vstack![
            video_player(VideoSource::youtube("dQw4w9WgXcQ").unwrap())
                .key("one")
                .width(480.)
                .autoplay(true),
            video_player(VideoSource::youtube("dQw4w9WgXcQ").unwrap())
                .key("two")
                .width(480.)
                .autoplay(true),
        ]
        .into(),
        [600., 700.],
    );
    assert_eq!(r.embeds().iter().filter(|f| f.visible && matches!(f.content.web_load("com.example.qa"), WebLoad::Url { url, .. } if url.contains("autoplay=1"))).count(), 1);
}
