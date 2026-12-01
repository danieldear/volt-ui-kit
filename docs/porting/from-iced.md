# Port an Iced update loop, not the whole application

Start with one panel whose state can be tested without a window. Keep your Message enum and reducer. Replace the widget that *produces* the message, not the domain operation that consumes it.

| Before | In the Volt panel |
|---|---|
| A button produces a message via on_press | on_click receives the panel state; call its existing update method with the same message |
| A parent forwards a child message | Map the child element with map_state; siblings do not receive a mutable reference |
| A command completes asynchronously | Deliver the result as a typed message to the UI thread; ignore obsolete generations |

[port_one_panel.rs](../../examples/port_one_panel.rs) is the complete port including a headless keyboard activation test. Run `cargo test --locked --features native --example port_one_panel`. For cancellable work see [UI Lab jobs](../../examples/ui_lab/jobs.rs); do not block a callback waiting for a worker. This example ports the view and update wiring, not an Iced runtime or subscription.
