# Platform support and verification

Reviewed **2026-12-01**. This inventory is based on merged source
`171f4cd7ad1ab7057d181dd7f097e429e238c51a` and the SDK-readiness fixes that
introduce this document. Version **0.6.0 is pre-1.0**; a package version alone
does not identify an API revision. Pin a reviewed Git commit and Cargo.lock.

Implementation, compilation and native acceptance are different facts. This
matrix is not a claim that every platform, widget or accessibility workflow is
production-ready. **Maps remain an example-level prototype, not a reusable SDK.**

## Legend

- **I** — implemented in the toolkit/host. Read the evidence table before
  treating it as runtime validated on your device.
- **E** — implemented through an experimental host or incomplete adapter.
- **P** — example/prototype only, not a reusable public toolkit contract.
- **—** — no toolkit adapter; unsupported or planned. An OS having a feature
  does not mean Volt implements it.

## Capabilities by platform

| Capability | macOS | Windows | Linux | Web / WASM | iOS | Android |
| --- | --- | --- | --- | --- | --- | --- |
| Rust declarations, state, typed callbacks and layout | I | I | I | E | E | E |
| Vello GPU rendering | I / Metal | I / DX12 | I / Vulkan | E / WebGPU | E / Metal | E / Vulkan |
| Explicit software drawing / fallback | I | I | I | E / Canvas2D | E | E |
| Shared controls, canvas, charts and 2D motion | I | I | I | E | E | E |
| Text editing, selection and IME | I | I | I | E / DOM bridge | E / UIKit | E / native editor |
| Password/secret masking and semantic redaction | I | I | I | E | E / secure native editing limited | E / secure native editing limited |
| Keyboard focus and semantic accessibility | I / AccessKit | I / AccessKit | I / AccessKit | E / DOM semantics | E / UIKit proxies | E / basic proxies |
| Native desktop / integrated custom window controls | I | I | I | — | — | — |
| Desktop backdrop blur | I / material, optional private compositor path | — | I / compositor-dependent Wayland; not X11 | — | — | — |
| Blur of arbitrary app content behind a panel | — | — | — | — | — | — |
| Native file/folder dialogs | I | — | I / XDG portals | — | — | — |
| Default-app HTTP(S) links, file opening and reveal | I | — | I / desktop services | E / explicit browser links only | — | — |
| Checked Move to Trash | I | — | I / freedesktop | — | — | — |
| OS notifications and removal | I / local, optional scheduling | — | I / immediate only | — | — | — |
| Native global application menu | I | — | — | — | — | — |
| Tray / menu-bar commands | I | — | I / compatible StatusNotifier host | — | — | — |
| Native navigation, tabs, sheets and controls | — | — | — | — | E / UIKit subset | E / native input plus Volt-drawn parts |
| Bounded worker-to-UI state delivery | I | I | I | E / browser event loop, no general worker pool | E | E |
| Multi-window application orchestration | — | — | — | — | — | — |
| Reusable map/provider API or map-editing component | — | — | — | — | — | — |
| Provider maps, search/routes in the Maps example | P | P | P | P / free-vector subset | — | — |
| Inline video player (`video_player`) | E / WKWebView, `native-webview` | E / WebView2, `native-webview` | — / Open video fallback | — / Open video fallback | E / WKWebView | — / Open video fallback |
| Arbitrary embedded native views / webviews | — | — | — | — | — | — |
| Secure storage and device-owner authentication | I / separate security crate | — | — | — | — | — |
| Device-bound P-256 signing | E / Secure Enclave, provisioned app | — | — | — | — | — |
| Sign in with Apple client adapter | I / separate security crate | — | — | — | — | — |

### Platform-specific limits

- Inline video is experimental and video-only, not a general WebView or
  media-control API. Windows requires WebView2; Linux, Android and WASM
  retain the drawn fallback. Unsupported compositing uses that fallback.
  Host compilation and geometry tests do not establish real playback or
  assistive-technology acceptance. See [video limits](components.md#video).

- Linux blur is negotiated with the compositor. Request success is not proof
  of a visible effect. X11 transparency depends on a compositing manager; an
  opaque custom window must still work. GNOME usually needs an extension for
  tray icons; StatusNotifier support is not a global Linux guarantee.
- Password/Secret input kinds follow the shared password confidentiality
  contract. Mobile hosts currently expose those fields as read-only rather
  than publishing their value to recreate native editors. Do not advertise
  complete secure-native editing/autofill parity yet.
- Browser OS services are not simulated. Native blur, tray, filesystem panels,
  notifications and checked Trash are not supplied by the browser host.
- iOS uses UIKit for selected host parts. Android's shared Rust controls do
  not imply that all widgets are native Android views. Screen-reader, gesture,
  rotation, lifecycle and secure-editor acceptance remain separate gates.
- Sign in with Apple requires suitable developer-owned signing/provisioning
  and server-side token verification. The client adapter is not an auth server.
- Secure Enclave signing has automated format/preflight checks. A provisioned
  app and compatible Mac are needed to validate key creation, persistence,
  signing and presence prompts. Signatures are not attestation.

## Tooling and distribution

| Tool or artifact | Current status |
| --- | --- |
| `cargo volt new` desktop templates | Implemented; desktop starters default to a pinned Git dependency, with `--kit-path` for local development. CI checks both source modes. Mobile host templates still require `--kit-path`. Commit the generated Cargo.lock. |
| `cargo volt dev` | Desktop build/restart loop, not incremental code hot reload; mobile uses native build tools. |
| macOS `.app` bundle/sign/notarize pipeline | Implemented CLI; account credentials and distribution acceptance are maintainer-owned. Authenticated provisioning-profile signer/expiry validation is an open gate: CMS decode alone is not authentication. |
| Linux installation | Explicit matching `.desktop` launcher/icon registration; not a complete Flatpak/AppImage/repository release pipeline. |
| Windows installers | No toolkit MSI/MSIX release pipeline. |
| iOS and Android generators | Experimental reusable hosts/templates; signing, SDKs, permissions and store release are developer-owned. |
| Web documentation runtime | Shared Rust Catalog via WASM; build and deploy separately. A merged PR does not deploy Pages. |
| Agent-readable migration/skills support | Source-backed `llms.txt` / `llms-full.txt` and focused porting guides, with freshness checks in CI. These are versioned source context, not an installed Claude/Codex plugin or a promise of stable APIs. |

## What has actually been verified

| Area | Evidence | Remaining boundary |
| --- | --- | --- |
| Latest reviewed merged source | Main `171f4cd`; [three-OS CI run](https://github.com/danieldear/volt-ui-kit/actions/runs/46360498083) passed macOS, Linux and Windows checks. | CI is compilation/headless behavior, not a native UI session on all three systems. |
| macOS | Primary native acceptance platform; headless Rust/raster tests and prior native Catalog sessions. | This document is not fresh physical-device coverage of every new component. |
| Linux | Prior user-reported KDE/GNOME/COSMIC and VM acceptance, including notifications/removal and opaque X11 custom windows, recorded in the release checklist. | Do not erase that evidence by saying Linux was never tested; do not extrapolate it to every driver, compositor or new revision. |
| Windows | CI builds/tests and source-level platform integration. | Full native input/IME, accessibility, rendering and desktop-services acceptance is incomplete. |
| Browser | Real-browser Catalog/input tests exist separately from core WASM compilation. | Not full browser/accessibility parity. The public site must be checked against its deployed revision. |
| iOS | Rust shared-host/gallery tests and Simulator compilation in CI; local/device testing is documented separately. | CI's Xcode `build` is not an XCTest UI run or physical-device certification. |
| Android | Shared Rust/JNI checks and generated Rust contract in CI. | The workflow does not build/test the gallery APK on an emulator/device; 16 KiB device/page-size acceptance is separate. |
| Public website | Last verified Pages deployment: `3851795` on 2026-11-14; downloaded landing/iOS-guide hashes matched it during the 2026-11-30 review. | Newer merged components are not proof of deployment. Regenerate, deploy and recheck before announcing parity. |

## Conditions for a supported capability

1. A reusable public API, not only a gallery implementation.
2. Tested success, failure, cancellation, lifecycle and resource limits.
3. A documented platform adapter or an explicit unsupported result.
4. Reproducible native/browser acceptance at the revision being recommended.
5. Matching source docs, generated HTML, live examples and release notes.

Application business logic is never part of this matrix. Domain models,
calculations, persistence schemas, import/export and workflows remain owned
by applications. See the [roadmap](../ROADMAP.md) for the maps contract and
[async and event delivery](async-and-events.md) for responsiveness boundaries.
