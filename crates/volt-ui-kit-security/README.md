# Volt UI Kit Security

Opt-in secure storage, device-owner confirmation, device-bound signing keys
and Sign in with Apple for Volt UI Kit apps.
It's a separate crate so `volt-ui-kit` keeps forbidding unsafe code and apps
that don't need these services don't download Apple's bindings.

| Module | What it does | macOS | Linux, Windows |
|---|---|---|---|
| `secrets` | Store, read and remove small secrets (API keys, tokens, passwords) | Login Keychain | `Unsupported` for now |
| `local_auth` | Ask the person to confirm with Touch ID or their account password | LocalAuthentication | `Unsupported` for now |
| `signing` | P-256 keys made in the Secure Enclave; each signature can require Touch ID or the password | Security framework (provisioned apps) | `Unsupported` |
| `apple_id` | Sign in with Apple and check whether the person still allows access | AuthenticationServices | `Unsupported` |

Planned: Secret Service on Linux, Credential Manager and Windows Hello on
Windows, then passkeys and saved passwords.

## Use

```toml
[dependencies]
volt-ui-kit-security = { path = "crates/volt-ui-kit-security" }
```

```rust,no_run
use volt_ui_kit_security::{
    local_auth::{self, Policy},
    secrets::{self, Secret, SecretKey},
};

let key = SecretKey::new("com.example.maps", "mapbox")?;
secrets::store(&key, Secret::new("pk.your-key".to_owned()), |saved| {
    // Background thread: send `saved` to the UI with a UiSender message.
    let _ = saved;
})?;
local_auth::confirm("show your saved keys", Policy::BiometricsOrPassword, |confirmed| {
    let _ = confirmed; // Ok(()) when the person confirmed
})?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

- Callbacks run on a background thread. Forward results to the UI with a
  message; don't edit UI state from them.
- Secret operations run in order on one worker, so a read after a save sees
  the saved value, and a Keychain prompt never freezes the window.
- `Secret` zeroes its buffer when dropped and prints as `Secret(<redacted>)`.
- Secrets are 1 to 2,560 bytes, the smallest limit among the platform stores.
- `local_auth::check` tells you, without showing anything, whether a policy
  can be used and whether the Mac has Touch ID.

## How macOS behaves

- Items are generic passwords in the login Keychain, kept on this Mac and not
  synced. Keychain Access lists each item under its service name.
- macOS remembers which app saved an item. A rebuilt development binary counts
  as a different app, so reading an item it saved before shows an "allow
  access" prompt; choose Always Allow. Signed releases keep their identity
  and don't prompt.
- The confirmation sheet reads "<App> is trying to <reason>." Pass a short,
  lowercase reason that finishes that sentence.
- A confirmation is a gate in your app, not encryption. Keep the data itself
  in `secrets`.

## Device-bound signing keys

`signing` makes P-256 keys inside the Secure Enclave. The private key never
leaves the Secure Enclave. A key can enforce local user presence. A server
can verify a signature over the supplied bytes against a registered public
key, but neither the public key nor the signature attests hardware
provenance, the key's presence policy, or what the user saw. For approvals,
enroll keys through a trusted flow and sign a server-issued one-time challenge
bound to the user and action; reject expired and replayed challenges.

```rust,no_run
use volt_ui_kit_security::signing::{self, KeyId, Presence};

let key = KeyId::new("com.example.terminal", "governance")?;
signing::create(&key, Presence::BiometricsOrPassword, |public| {
    // Enroll once: send public?.coordinates() (JWK x, y) to your server.
    let _ = public;
})?;
signing::sign(&key, b"canonical request bytes".to_vec(), "approve the new limits", |sig| {
    // sig?.raw() is r‖s (64 bytes); sig?.to_der() for X9.62 DER.
    let _ = sig;
})?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

- **Algorithm:** ECDSA P-256 with SHA-256. The message is hashed inside the
  call, so there is no way to sign a digest the app was handed.
- **Signature encoding:** low-S isn't enforced, so verifiers must accept both
  forms. Standard P-256 verifiers do.
- **`Presence`:**
  - `None` signs silently while the device is unlocked.
  - `BiometricsOrPassword` asks every time with Touch ID, Face ID or the password.
  - `CurrentBiometrics` asks for biometrics only. Changing the enrolled
    fingers or face makes the key unusable, so the app must enroll a new one.
- **Presence-enabled signatures** use a fresh authentication context, with
  no app-configured reuse window. Only one signature can be pending at a time;
  a second call gets `Busy`.
- **Keys can't be exported, imported or synced.** `remove` is irreversible.
  Serialize creation of a given ID across app processes; the in-process queue
  does not coordinate separate processes.

**macOS needs a provisioned app.** Apple treats Secure Enclave keys like
[data-protection Keychain items](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains):
- The app must be signed with an App ID that a provisioning profile authorises.
- It must run in a user session.
- There is no separate Secure Enclave entitlement.

`signing::entitled()` preflights the presence of the App ID entitlement on
the running process. It does not validate the profile, check hardware, or
guarantee Keychain access. Ordinary unpackaged `cargo run` builds get
`NotEntitled`. See the [provisioning example](#sign-in-with-apple) below;
device-bound signing does not require the Sign in with Apple capability.

`signing` keys live in the data-protection Keychain, not in the login Keychain
that `secrets` uses. A compatible Mac and user session are required.
The adapter is experimental: the automated tests do not create native keys or
exercise presence prompts. iOS is not implemented.

Use the [Volt Signing Catalog](catalog-demo/README.md) to exercise these
operations without writing a test app. For hardware acceptance in a provisioned development build, use a disposable
key ID. Create it, confirm that its public key survives an app restart, verify
a signature against that key, cancel a presence prompt, and confirm a second
request asks again. Remove only that test key and confirm the lookup is empty.

## Sign in with Apple

Apple allows it only for a signed app that has the Sign in with Apple
entitlement and an embedded provisioning profile. `apple_id::entitled()` tells
you at runtime; `sign_in` returns `NotEntitled` otherwise, so `cargo run`
builds can't sign in. Package with:

```sh
cargo volt release --entitlements app.entitlements \
  --provisioning-profile ~/Downloads/MyApp.provisionprofile
```

- On macOS Apple grants it to Mac App Store apps and development builds, not
  to Developer ID apps; those use Apple's web sign-in flow instead.
- `sign_in` must start on the main thread, from a deliberate action such as a
  button. The sheet appears over the app's key window.
- The credential's `user` is the stable account key. Email and name arrive
  only on the first sign-in.
- The identity token is a claim until your server verifies it: Apple's
  signature, issuer, audience (your bundle ID), expiry and nonce.
- Call `credential_state` at launch and sign the person out when Apple says
  `Revoked`.

The [signin-demo](signin-demo/README.md) walks through the developer account
setup and runs the whole flow.

## Demo

```sh
cd crates/volt-ui-kit-security
cargo run --example vault
```

Save a key, quit, and open the demo again: the key is still there. Show asks
for Touch ID or your password before the key appears. Remove deletes it.

## Tests

`cargo test` runs on every platform. The Keychain round trip writes one
item to the login Keychain and removes it, so it runs only on request:

```sh
cargo test secrets -- --ignored
```
