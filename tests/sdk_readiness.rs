//! Regressions discovered during the SDK readiness review.

#[cfg(feature = "rust-ui")]
mod composer {
    use volt_ui_kit::{
        declarative::{Bindings, EditKey, Runtime, TextMetrics},
        ui::prelude::*,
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

    #[test]
    fn busy_composer_must_not_submit_another_request() {
        #[derive(Default)]
        struct Chat {
            sent: usize,
        }
        let ui: Element<Chat> = composer("A nonempty draft")
            .key("chat")
            .busy(true)
            .on_stop(|_: &mut Chat| {})
            .on_change(|_: &mut Chat, _| {})
            .on_send(|s: &mut Chat| s.sent += 1)
            .into();
        let (doc, mut handlers) = ui.build().unwrap().into_parts();
        let mut runtime = Runtime::new(doc, &handlers, &Bindings::default()).unwrap();
        runtime
            .layout(
                Viewport::new(600., 400., 1.).unwrap(),
                &Bindings::default(),
                &mut Metrics,
            )
            .unwrap();
        assert!(runtime.accessibility_focus("chat-field"));
        let mut state = Chat::default();
        runtime
            .editor_key(EditKey::Submit, false, &mut handlers, &mut state)
            .unwrap();
        // Regression assertion: current main incorrectly calls on_send once.
        assert_eq!(
            state.sent, 0,
            "Stop replaces Send, so Cmd/Ctrl+Enter must not send while busy"
        );
    }
}

#[cfg(feature = "rust-ui")]
mod credentials {
    use volt_ui_kit::{
        declarative::{Bindings, Runtime, TextMetrics},
        ui::prelude::*,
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

    fn confidential_value_is_withheld(kind: InputKind) {
        let ui: Element<()> = text_field("generated-qa-secret-not-a-real-credential")
            .key("credential")
            .input_kind(kind)
            .on_change(|_: &mut (), _| {})
            .into();
        let (doc, handlers) = ui.build().unwrap().into_parts();
        let mut runtime = Runtime::new(doc, &handlers, &Bindings::default()).unwrap();
        runtime
            .layout(
                Viewport::new(600., 400., 1.).unwrap(),
                &Bindings::default(),
                &mut Metrics,
            )
            .unwrap();
        let node = runtime
            .accessibility_nodes()
            .into_iter()
            .find(|n| n.id == "credential")
            .unwrap();
        // Current main yields Some("generated-qa-secret-not-a-real-credential")
        // and password=false, even though UIKit/Android mask the same native editor.
        assert_eq!(
            node.value, None,
            "{kind:?} must not publish its plaintext to accessibility/mobile snapshots"
        );
        assert!(node.password);
        assert!(runtime.accessibility_focus("credential"));
        assert!(runtime.editor_select_all());
        assert!(runtime.editor_copy().is_none());
    }

    #[test]
    fn password_input_kind_does_not_publish_plaintext() {
        confidential_value_is_withheld(InputKind::Password);
    }

    #[test]
    fn secret_input_kind_does_not_publish_plaintext() {
        confidential_value_is_withheld(InputKind::Secret);
    }

    #[test]
    fn a_later_password_false_does_not_reveal_a_secret_kind() {
        let ui: Element<()> = text_field("generated-secret")
            .key("secret")
            .input_kind(InputKind::Secret)
            .password(false)
            .on_change(|_: &mut (), _| {})
            .into();
        let (doc, handlers) = ui.build().unwrap().into_parts();
        let mut runtime = Runtime::new(doc, &handlers, &Bindings::default()).unwrap();
        runtime
            .layout(
                Viewport::new(400., 300., 1.).unwrap(),
                &Bindings::default(),
                &mut Metrics,
            )
            .unwrap();
        let nodes = runtime.accessibility_nodes();
        let field = nodes.iter().find(|n| n.id == "secret").unwrap();
        assert!(field.password);
        assert_eq!(field.value, None);
    }
}

#[cfg(feature = "native")]
#[test]
fn oversized_parallel_frame_is_rejected_before_allocating_workers() {
    use volt_ui_kit::{native::RasterPainter, Viewport};
    let mut painter = RasterPainter::new(Viewport::new(9000., 9000., 1.).unwrap());
    assert!(painter
        .rasterize_incremental_parallel(&[], [0., 0., 0., 1.], 6)
        .is_err());
}

#[cfg(feature = "native")]
mod dpi {
    //! A valid logical stroke must stay visible at both 1x and 2x.
    use volt_ui_kit::{
        declarative::{Bindings, Runtime},
        native::RasterPainter,
        ui::prelude::*,
        Theme, Viewport,
    };

    fn stroke_pixel(scale: f32) -> [u8; 4] {
        let viewport = Viewport::new(200. * scale, 100. * scale, scale).unwrap();
        let mut painter = RasterPainter::new(viewport);
        let ui: Element<()> = canvas(|c| {
            c.stroke_with(
                VectorPath::new().move_to(50., 40.).line_to(150., 40.),
                "#ffffff",
                StrokeStyle::new(150.).round(),
            );
        })
        .width(200.)
        .height(100.)
        .background("#000000");
        let (document, handlers) = ui.build().unwrap().into_parts();
        let mut runtime = Runtime::new(document, &handlers, &Bindings::default()).unwrap();
        runtime
            .layout(viewport, &Bindings::default(), &mut painter)
            .unwrap();
        let batches = runtime.paint(&mut painter, &Theme::dark());
        let image = painter.rasterize(&batches, [0., 0., 0., 1.]).unwrap();
        let x = (100. * scale) as usize;
        let y = (40. * scale) as usize;
        let pixel = image.pixels()[y * image.width() as usize + x];
        [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
    }

    #[test]
    fn valid_logical_stroke_stays_visible_at_retina_scale() {
        let at_one = stroke_pixel(1.);
        let at_two = stroke_pixel(2.);
        assert!(at_one[0] > 240, "1x baseline must paint white: {at_one:?}");
        assert!(
            at_two[0] > 240,
            "valid 150pt stroke vanished at 2x: {at_two:?}"
        );
    }
}
