# Port an egui panel in isolation

Keep the domain struct and first replace a single immediate-mode panel in a standalone Volt host. Where an egui frame branches on a button's clicked response, Volt describes a button with a stable key and registers an on_click callback. Read state to build the view; mutate it only when the event arrives.

[port_one_panel.rs](../../examples/port_one_panel.rs) is a small executable boundary: only the settings field changes; Tab and keyboard activation exercise the same callback as a click. For a reorderable list, use the record ID, not its current row index ([keyed list](../../examples/rust_keyed_list.rs)). Do not move a per-frame polling loop into the view. This is a screen-level port, not a claim that an egui painter or its event loop can directly host a Volt widget.
