//! A native confirmation must own input even over a toolkit-drawn sheet.
use volt_ui_kit::ui::prelude::*;
use volt_ui_kit_mobile::{Application, HostContext, PlatformEvent};

struct State {
    sheet: bool,
    confirm: bool,
    discarded: usize,
    background_actions: usize,
    prompt_first: bool,
    extra_prompt: bool,
}
fn view(s: &State) -> Element<State> {
    let page: Element<State> = button("Background action")
        .key("background-action")
        .on_click(|s: &mut State| s.background_actions += 1)
        .into();
    let sheet: Element<State> = bottom_sheet(
        button("Sheet action")
            .key("sheet-action")
            .on_click(|s: &mut State| s.background_actions += 1),
    )
    .key("editor")
    .title("Edit")
    .open(s.sheet)
    .on_dismiss(|s: &mut State| s.sheet = false)
    .into();
    let prompt: Element<State> = alert_dialog("Discard changes?")
        .key("confirm")
        .open(s.confirm)
        .cancel("Keep editing")
        .action(
            prompt_action("Discard")
                .destructive()
                .on_press(|s: &mut State| {
                    s.discarded += 1;
                    s.sheet = false;
                }),
        )
        .on_close(|s: &mut State| s.confirm = false)
        .into();
    let mut parts = if s.prompt_first {
        vec![page, prompt, sheet]
    } else {
        vec![page, sheet, prompt]
    };
    if s.extra_prompt {
        parts.push(
            alert_dialog("Another prompt")
                .key("extra")
                .open(true)
                .action(
                    prompt_action("Continue").on_press(|s: &mut State| s.background_actions += 1),
                )
                .on_close(|s: &mut State| s.extra_prompt = false)
                .into(),
        );
    }
    zstack(parts).flex(1.).into()
}

#[test]
fn native_confirmation_over_a_drawn_sheet_must_dispatch_its_action() {
    confirmation(false, false);
}

#[test]
fn native_confirmation_precedes_later_drawn_sheets() {
    confirmation(true, false);
}

#[test]
fn only_the_presented_native_prompt_accepts_actions() {
    confirmation(false, true);
}

fn confirmation(prompt_first: bool, extra_prompt: bool) {
    let mut app = Application::new(
        HostContext {
            font_family: "sans-serif".into(),
        },
        State {
            sheet: true,
            confirm: true,
            discarded: 0,
            background_actions: 0,
            prompt_first,
            extra_prompt,
        },
        view,
    )
    .unwrap();
    app.handle(PlatformEvent::Host {
        native_scrolling: true,
        native_navigation: true,
        native_controls: true,
    })
    .unwrap();
    app.handle(PlatformEvent::Resize {
        width: 390.,
        height: 800.,
        scale: 2.,
    })
    .unwrap();
    // An OS-hosted prompt must isolate the page and sheet, not simply bypass
    // all modal scope checks to make its own buttons work.
    app.handle(PlatformEvent::Navigation {
        id: "unknown-action".into(),
    })
    .unwrap();
    assert!(app.state().sheet && app.state().confirm);
    assert_eq!(app.snapshot()["prompt"]["id"], "confirm-layer");
    app.handle(PlatformEvent::Navigation {
        id: "background-action".into(),
    })
    .unwrap();
    assert_eq!(app.state().background_actions, 0);
    for id in ["sheet-action", "extra-action-0"] {
        app.handle(PlatformEvent::Navigation { id: id.into() })
            .unwrap();
        assert_eq!(app.state().background_actions, 0);
    }
    app.handle(PlatformEvent::Navigation {
        id: "confirm-action-0".into(),
    })
    .unwrap();
    // The invisible native prompt still owns the top modal input scope.
    assert_eq!(app.state().discarded, 1);
    assert!(!app.state().confirm);
    assert!(!app.state().sheet);
    if extra_prompt {
        assert_eq!(app.snapshot()["prompt"]["id"], "extra-layer");
        app.handle(PlatformEvent::Navigation {
            id: "extra-action-0".into(),
        })
        .unwrap();
        assert_eq!(app.state().background_actions, 1);
        assert!(!app.state().extra_prompt);
    }
}
