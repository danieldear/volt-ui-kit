#![cfg(feature = "rust-ui")]
//! Live canvases draw at paint time while on screen, like ambient motion,
//! rest at `t = 0` while motion is reduced and are not drawn offscreen.
use std::sync::{Arc, Mutex};
use std::time::Duration;
use volt_ui_kit::{
    declarative::{Bindings, DocumentPainter, Runtime, TextMetrics},
    ui::prelude::*,
    Painter, Theme, Viewport,
};

/// Records the colour of every canvas path it paints.
struct Recorder;
impl Painter for Recorder {
    type Shape = [f32; 4];
    type Glyph = ();
    fn viewport(&self) -> Viewport {
        Viewport::new(200., 180., 1.).unwrap()
    }
    fn draw_rect(&self, _: &mut Vec<[f32; 4]>, _: f32, _: f32, _: f32, _: f32, _: [f32; 4]) {}
    fn card_triangle(&self, _: &mut Vec<[f32; 4]>, _: [[f32; 2]; 3], _: [f32; 4]) {}
    fn card_text(&mut self, _: &mut Vec<()>, _: &str, _: f32, _: f32, _: f32, _: [f32; 4]) {}
    fn draw_text_colored(
        &mut self,
        _: &mut Vec<()>,
        _: &str,
        _: f32,
        _: f32,
        _: f32,
        _: f32,
        _: &dyn Fn(usize) -> [f32; 4],
    ) {
    }
}
impl TextMetrics for Recorder {
    fn measure(&mut self, text: &str, _: f32, _: f32) -> [f32; 2] {
        [text.chars().count() as f32 * 10., 20.]
    }
}
impl DocumentPainter for Recorder {
    fn ui_text(&mut self, _: &mut Vec<()>, _: &str, _: [f32; 4], _: f32, _: [f32; 4]) {}
    fn ui_path(
        &mut self,
        out: &mut Vec<[f32; 4]>,
        _: &VectorPath,
        color: [f32; 4],
        _: Option<f32>,
    ) {
        out.push(color);
    }
}

/// Every call of a live canvas's draw function: the clock and the size.
type Calls = Arc<Mutex<Vec<(f64, [f32; 2])>>>;

fn meter(calls: &Calls, colour: &'static str) -> Element<()> {
    let calls = calls.clone();
    canvas_live(move |c, size, t| {
        calls.lock().unwrap().push((t, size));
        c.fill(VectorPath::rectangle(0., 0., size[0], size[1]), colour);
    })
    .key("meter")
    .width(40.)
    .height(10.)
}
fn page(calls: &Calls, colour: &'static str) -> Element<()> {
    vstack![meter(calls, colour)].key("page").into()
}
fn layout(r: &mut Runtime) {
    r.layout(Recorder.viewport(), &Bindings::default(), &mut Recorder)
        .unwrap();
}
fn mount(tree: Element<()>) -> Runtime {
    let (d, h) = tree.build().unwrap().into_parts();
    let mut r = Runtime::new(d, &h, &Bindings::default()).unwrap();
    r.advance_animations(Duration::from_millis(1000));
    layout(&mut r);
    r
}
fn painted(r: &Runtime) -> Vec<[f32; 4]> {
    r.paint(&mut Recorder, &Theme::dark())
        .into_iter()
        .flat_map(|b| b.shapes)
        .collect()
}
/// Paints once and returns the draw calls that paint made.
fn draws(r: &Runtime, calls: &Calls) -> Vec<(f64, [f32; 2])> {
    calls.lock().unwrap().clear();
    painted(r);
    calls.lock().unwrap().clone()
}

#[test]
fn a_live_canvas_draws_now_at_its_size() {
    let calls = Calls::default();
    let mut r = mount(page(&calls, "#ff0000"));
    r.advance_animations(Duration::from_millis(1500));
    assert_eq!(draws(&r, &calls), [(1.5, [40., 10.])]);
    assert_eq!(painted(&r), [[1., 0., 0., 1.]], "its drawing is painted");
    r.advance_animations(Duration::from_millis(1525));
    assert_eq!(draws(&r, &calls), [(1.525, [40., 10.])], "and redrawn now");
}

#[test]
fn a_visible_live_canvas_keeps_frames_coming() {
    let calls = Calls::default();
    let mut r = mount(page(&calls, "#ff0000"));
    assert!(r.is_animating());
    assert_eq!(r.animation_wait(), Some(Duration::ZERO));
    r.advance_animations(Duration::from_secs(60));
    assert!(r.is_animating(), "it never finishes");
}

#[test]
fn reduced_motion_rests_at_zero_and_asks_for_no_frames() {
    let calls = Calls::default();
    let mut r = mount(page(&calls, "#ff0000"));
    r.advance_animations(Duration::from_millis(1700));
    r.set_reduced_motion(true);
    assert!(!r.is_animating());
    assert_eq!(
        r.animation_wait(),
        None,
        "a resting canvas asks for no frames"
    );
    assert_eq!(draws(&r, &calls), [(0., [40., 10.])], "the resting pose");
    // A hidden or unfocused window reduces motion the same way, then lets it
    // run again on the shared clock.
    r.set_reduced_motion(false);
    assert!(r.is_animating());
    r.advance_animations(Duration::from_secs(2));
    assert_eq!(draws(&r, &calls), [(2., [40., 10.])]);
}

#[test]
fn reduced_motion_from_the_start_never_moves() {
    let calls = Calls::default();
    let (d, h) = page(&calls, "#ff0000").build().unwrap().into_parts();
    let mut r = Runtime::new(d, &h, &Bindings::default()).unwrap();
    r.set_reduced_motion(true);
    layout(&mut r);
    assert!(!r.is_animating());
    r.advance_animations(Duration::from_secs(5));
    assert_eq!(draws(&r, &calls), [(0., [40., 10.])]);
}

#[test]
fn an_offscreen_live_canvas_is_not_drawn_and_sleeps() {
    for transformed in [false, true] {
        let calls = Calls::default();
        let list = vstack![
            spacer().height(300.),
            meter(&calls, "#ff0000"),
            spacer().height(200.)
        ]
        .key("scroll")
        .height(180.)
        .scroll(Scroll::Vertical);
        let list = if transformed {
            list.transform(Transform2D::new())
        } else {
            list
        };
        let mut r = mount(list.into());
        assert_eq!(
            r.animation_wait(),
            None,
            "an offscreen canvas must not redraw forever (transformed: {transformed})"
        );
        assert!(
            draws(&r, &calls).is_empty(),
            "nor be drawn (transformed: {transformed})"
        );
        assert!(r.scroll_at(20., 20., [0., 280.]));
        layout(&mut r);
        assert!(r.is_animating(), "a canvas in view moves");
        assert_eq!(draws(&r, &calls).len(), 1, "and is drawn");
        assert!(r.scroll_at(20., 20., [0., -280.]));
        layout(&mut r);
        assert_eq!(r.animation_wait(), None, "and sleeps again out of view");
        assert!(draws(&r, &calls).is_empty());
    }
}

#[test]
fn a_recomposed_draw_function_takes_over_at_once() {
    let calls = Calls::default();
    let mut r = mount(page(&calls, "#ff0000"));
    assert_eq!(painted(&r), [[1., 0., 0., 1.]]);
    let (d, h) = page(&calls, "#0000ff").build().unwrap().into_parts();
    r.replace_document(d, &h, &Bindings::default()).unwrap();
    layout(&mut r);
    assert_eq!(painted(&r), [[0., 0., 1., 1.]]);
    assert!(r.is_animating());
}

#[test]
fn the_clock_keeps_frame_precision_in_a_window_open_for_weeks() {
    let calls = Calls::default();
    let mut r = mount(page(&calls, "#ff0000"));
    let three_weeks = Duration::from_secs(21 * 24 * 60 * 60);
    let frame = Duration::from_nanos(8_333_333); // 120 Hz
    r.advance_animations(three_weeks);
    let a = draws(&r, &calls)[0].0;
    r.advance_animations(three_weeks + frame);
    let b = draws(&r, &calls)[0].0;
    assert!(
        ((b - a) - frame.as_secs_f64()).abs() < 1e-6,
        "consecutive frames stay a frame apart, not {}",
        b - a
    );
}
