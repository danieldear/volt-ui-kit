# Port a Tauri or Electron screen while keeping backend boundaries

Start with a read-only screen. Keep validation, authorization and the service API where they are. Replace DOM state and click listeners with a typed Rust view and callbacks; route requests through the existing service. Return async results through UI messages, not a shared mutable view or a blocking wait on the UI thread.

Use [port_one_panel.rs](../../examples/port_one_panel.rs) to establish local state ownership and [UI Lab jobs](../../examples/ui_lab/jobs.rs) for cancellation, queue saturation and stale-generation handling. Preserve the existing process boundary for privileged filesystem, network, or untrusted-content operations. Neither example embeds a webview or ports arbitrary HTML/CSS. Port the next screen only after the two clients satisfy the same service contract.
