# Volt Signing Catalog

This is the Catalog with the **Desktop services → Secure Enclave signing**
controls enabled for a provisioned Mac app. The ordinary Catalog and browser
reference only show a preview. The demo uses a fixed message, one reserved key
ID, and no network. Opening it does not look up a key or prompt.

## Preview without provisioning

Run from the repository root:

```sh
cargo run --locked --manifest-path crates/volt-ui-kit-security/catalog-demo/Cargo.toml -- --page desktop-services
```

Scroll to **Secure Enclave signing**. A normal `cargo run` shows **Not
entitled** on macOS and disables the actions. This tests layout, not hardware.

## Run the signed app on a compatible Mac

Use a dedicated explicit bundle ID you own and a macOS App Development
provisioning profile that matches that ID, your Apple Development certificate
and this Mac. Keep the profile outside the repository. No Sign in with Apple
capability is needed.

```sh
VOLT_BUNDLE_IDENTIFIER=com.yourcompany.volt-signing-qa \
cargo run --locked --features dev-tools --bin cargo-volt -- volt release \
  --manifest-path crates/volt-ui-kit-security/catalog-demo/Cargo.toml \
  --identity "Apple Development" \
  --provisioning-profile "$HOME/signing/VoltSigningQA.provisionprofile" \
  --no-notarize --no-dmg

open -n "crates/volt-ui-kit-security/catalog-demo/target/release/bundle/Volt Signing Catalog.app" --args --page desktop-services
```

Replace the bundle ID and profile path with yours. If you use a custom Cargo
target directory, open the bundle at the path printed by the release command.

1. Select **Look up test key**. If absent, select **Create test key**. Leave
   **Create without Touch ID or password** unchecked for the presence test.
2. Select **Sign test message**. Cancel once and confirm the UI shows a
   cancellation. Retry and approve. Use the displayed SEC1 public key and raw
   P-256/SHA-256 signature with your verifier, after removing line breaks
   from the hex. The panel reports signing, not verification.
3. Quit, reopen, and look up the key again. Compare the public key with the
   previous result and sign again to test a fresh prompt.
4. Check the deletion confirmation, select **Delete test key**, and look it
   up again. The panel never offers to delete a different key.

The checkbox changes only a newly created key. Looking up an existing key
does not reveal or change its policy.
