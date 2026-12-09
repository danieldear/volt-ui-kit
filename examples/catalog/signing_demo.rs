//! The Internet-facing Catalog preview never calls the Keychain. The same
//! panel is interactive only in the separately packaged signing QA app.
use super::{App, Section};
use volt_ui_kit::ui::prelude::*;

pub(super) const SECTION_ID: &str = "desktop-secure-enclave";
pub(super) const TITLE: &str = "Secure Enclave signing";
pub(super) const NOTE: &str = "Try a disposable P-256 key in a provisioned macOS app. Nothing creates a key or requests authentication until you click.";
pub(super) const CODE: &str = r#"use volt_ui_kit_security::signing::{self, KeyId, Presence};
let id = KeyId::new("dev.volt.catalog.qa.secure-enclave.v1", "catalog-demo")?;
// Request these as separate actions; wait for each worker result.
signing::create(&id, Presence::BiometricsOrPassword, move |result| {
    // Forward the public key or error to your UI.
})?;
// Once enrolled, use public_key(), sign() and remove().
// A verifiable signature is not proof of hardware or user presence."#;

pub(super) fn section(_app: &App) -> Section {
    #[cfg(volt_catalog_signing)]
    let demo = live::view(_app);
    #[cfg(not(volt_catalog_signing))]
    let demo = vstack![
        badge("Provisioned macOS app required"),
        text("The standard Catalog can't access Secure Enclave signing. Build the Volt Signing Catalog using your own macOS development profile."),
        text("The signing build can create, look up, sign with, and explicitly delete one dedicated test key.")
            .font_size(13.).color(ColorToken::Muted),
    ]
    .width(620.)
    .gap(12., Axis::Vertical)
    .into();
    Section {
        id: SECTION_ID,
        title: TITLE,
        note: NOTE,
        demo,
        code: CODE,
    }
}

#[cfg(volt_catalog_signing)]
pub(super) use live::State;

#[cfg(volt_catalog_signing)]
mod live {
    use super::*;
    use crate::catalog::Message;
    use std::sync::{Arc, Mutex};
    use volt_ui_kit_security::signing::{
        self, KeyId, Presence, PublicKey, Signature, SigningError,
    };

    const SERVICE: &str = "dev.volt.catalog.qa.secure-enclave.v1";
    const LABEL: &str = "catalog-demo";
    const MESSAGE: &str = "Volt Catalog Secure Enclave test v1";

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    enum Availability {
        #[default]
        NotChecked,
        Unsupported,
        NotEntitled,
        Ready,
    }

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    enum KeyStatus {
        #[default]
        Unknown,
        Missing,
        Present(PublicKey),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Operation {
        Lookup,
        Create,
        Sign,
        Remove,
    }

    enum Output {
        Key(Option<PublicKey>),
        Signature(Signature),
        Removed,
    }

    type Mailbox = Arc<Mutex<Option<Result<Output, SigningError>>>>;

    #[derive(Default)]
    pub(crate) struct State {
        availability: Availability,
        key: KeyStatus,
        pending: Option<Operation>,
        mailbox: Mailbox,
        allow_removal: bool,
        without_presence: bool,
        signature: Option<Signature>,
        status: Option<String>,
    }

    impl State {
        pub(crate) fn preflight(&mut self) {
            self.availability = if !signing::capabilities().secure_enclave {
                Availability::Unsupported
            } else if !signing::entitled() {
                Availability::NotEntitled
            } else {
                Availability::Ready
            };
        }

        fn allows(&self, operation: Operation) -> bool {
            if self.availability != Availability::Ready || self.pending.is_some() {
                return false;
            }
            match operation {
                Operation::Lookup => true,
                Operation::Create => self.key == KeyStatus::Missing,
                Operation::Sign => matches!(self.key, KeyStatus::Present(_)),
                Operation::Remove => {
                    self.allow_removal && matches!(self.key, KeyStatus::Present(_))
                }
            }
        }

        pub(crate) fn drain(&mut self) {
            let result = self
                .mailbox
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take();
            if let Some(result) = result {
                self.finish(result);
            }
        }

        fn finish(&mut self, result: Result<Output, SigningError>) {
            self.pending = None;
            self.allow_removal = false;
            self.status = Some(match result {
                Ok(Output::Key(Some(key))) => {
                    self.signature = None;
                    self.key = KeyStatus::Present(key);
                    "Test key found. Its private key was not exported.".into()
                }
                Ok(Output::Key(None)) | Ok(Output::Removed) => {
                    self.signature = None;
                    self.key = KeyStatus::Missing;
                    "No Catalog test key is stored.".into()
                }
                Ok(Output::Signature(signature)) => {
                    self.signature = Some(signature);
                    "Signed the fixed test message. Verify the signature externally using the public key below.".into()
                }
                Err(error) => {
                    self.signature = None;
                    if matches!(error, SigningError::NotFound | SigningError::AlreadyExists) {
                        self.key = KeyStatus::Unknown;
                    }
                    error.to_string()
                }
            });
        }
    }

    fn start(app: &mut App, operation: Operation) {
        let state = &mut app.services.signing;
        if !state.allows(operation) {
            return;
        }
        let Some(sender) = app.sender.clone() else {
            return;
        };
        let id = KeyId::new(SERVICE, LABEL).expect("valid fixed reserved Catalog key ID");
        state.pending = Some(operation);
        state.allow_removal = false;
        state.signature = None;
        state.status = Some("Waiting for macOS…".into());
        let mailbox = state.mailbox.clone();
        let done = move |result| {
            *mailbox.lock().unwrap_or_else(|p| p.into_inner()) = Some(result);
            // Every other Catalog message drains this mailbox as well.
            let _ = sender.send(Message::NotificationWake);
        };
        let result = match operation {
            Operation::Lookup => signing::public_key(&id, move |r| done(r.map(Output::Key))),
            Operation::Create => {
                let presence = if state.without_presence {
                    Presence::None
                } else {
                    Presence::BiometricsOrPassword
                };
                signing::create(&id, presence, move |r| {
                    done(r.map(|key| Output::Key(Some(key))))
                })
            }
            Operation::Sign => signing::sign(
                &id,
                MESSAGE.as_bytes().to_vec(),
                "sign the catalog test message",
                move |r| done(r.map(Output::Signature)),
            ),
            Operation::Remove => signing::remove(&id, move |r| done(r.map(|()| Output::Removed))),
        };
        if let Err(error) = result {
            state.finish(Err(error));
        }
    }

    fn hex(bytes: &[u8]) -> String {
        // Line breaks keep outputs legible at narrow window widths.
        bytes
            .chunks(16)
            .map(|line| line.iter().map(|b| format!("{b:02x}")).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn view(app: &App) -> Element<App> {
        let state = &app.services.signing;
        let can = |op| app.sender.is_some() && state.allows(op);
        let mut fields = vec![
            badge(match state.availability {
                Availability::Ready => "App ID entitlement detected",
                Availability::Unsupported => "Unsupported on this platform",
                Availability::NotEntitled => "Not entitled — provision and sign this app",
                Availability::NotChecked => "Offline preview",
            }).into(),
            text("This demo uses one dedicated local test key, not account credentials. No network or automatic key operations.").into(),
            text(format!("Test message: {MESSAGE}")).font_size(13.).into(),
            hstack![
                button("Look up test key").key("signing-lookup").enabled(can(Operation::Lookup))
                    .on_click(|app| start(app, Operation::Lookup)),
                button("Create test key").key("signing-create").enabled(can(Operation::Create))
                    .on_click(|app| start(app, Operation::Create)),
                button("Sign test message").key("signing-sign").enabled(can(Operation::Sign))
                    .on_click(|app| start(app, Operation::Sign)),
            ].gap(8., Axis::Horizontal).wrap(true).into(),
            checkbox("Create without Touch ID or password (optional)", state.without_presence)
                .key("signing-presence").enabled(can(Operation::Create))
                .on_change(|app: &mut App, value| app.services.signing.without_presence = value).into(),
            text(state.status.as_deref().unwrap_or("Start by looking up the dedicated test key."))
                .key("signing-result").font_size(13.).into(),
        ];
        if let KeyStatus::Present(key) = &state.key {
            fields.push(
                text("Public key (uncompressed SEC1)")
                    .font_weight(600)
                    .into(),
            );
            fields.push(
                text(hex(key.sec1_uncompressed()))
                    .selectable(true)
                    .font_family("monospace")
                    .font_size(12.)
                    .into(),
            );
            fields.push(
                checkbox(
                    "I understand: delete only this disposable Catalog key",
                    state.allow_removal,
                )
                .key("signing-delete-confirm")
                .enabled(can(Operation::Sign))
                .on_change(|app: &mut App, value| app.services.signing.allow_removal = value)
                .into(),
            );
            fields.push(
                button("Delete test key")
                    .key("signing-delete")
                    .enabled(can(Operation::Remove))
                    .variant(ButtonVariant::Danger)
                    .on_click(|app| start(app, Operation::Remove))
                    .into(),
            );
        }
        if let Some(signature) = state.signature {
            fields.push(
                text("P-256 / SHA-256 signature (64 bytes, raw r‖s)")
                    .font_weight(600)
                    .into(),
            );
            fields.push(
                text(hex(signature.raw()))
                    .selectable(true)
                    .font_family("monospace")
                    .font_size(12.)
                    .into(),
            );
        }
        vstack(fields).width(620.).gap(12., Axis::Vertical).into()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn operations_require_preflight_lookup_and_explicit_deletion_consent() {
            let mut state = State::default();
            assert!(!state.allows(Operation::Lookup));
            state.availability = Availability::Ready;
            assert!(state.allows(Operation::Lookup));
            assert!(!state.allows(Operation::Create));
            state.finish(Ok(Output::Key(None)));
            assert!(state.allows(Operation::Create));
            state.pending = Some(Operation::Create);
            assert!(!state.allows(Operation::Lookup));
            let mut shape = [0; 65];
            shape[0] = 4;
            state.finish(Ok(Output::Key(Some(
                PublicKey::from_sec1_uncompressed(&shape).unwrap(),
            ))));
            assert!(state.allows(Operation::Sign));
            assert!(!state.allows(Operation::Create));
            assert!(!state.allows(Operation::Remove));
            state.allow_removal = true;
            assert!(state.allows(Operation::Remove));
            state.finish(Ok(Output::Removed));
            assert!(!state.allows(Operation::Sign));
            assert!(!state.allow_removal);
        }

        #[test]
        fn a_canceled_signature_keeps_the_key_and_clears_pending_state() {
            let mut app = App::new();
            let state = &mut app.services.signing;
            state.availability = Availability::Ready;
            let mut shape = [0; 65];
            shape[0] = 4;
            state.key = KeyStatus::Present(PublicKey::from_sec1_uncompressed(&shape).unwrap());
            state.pending = Some(Operation::Sign);
            *state.mailbox.lock().unwrap() = Some(Err(SigningError::Canceled));
            state.drain();
            assert!(state.status.as_deref().unwrap().contains("canceled"));
            assert!(state.allows(Operation::Sign));
            assert!(state.signature.is_none());
            assert!(view(&app).build().is_ok());
        }
    }
}
