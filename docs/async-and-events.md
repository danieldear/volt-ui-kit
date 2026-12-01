# Async work and responsive event delivery

The rule is **keep the UI thread available**, not "make every callback async".
Rust state, layout and platform UI objects remain owned by their UI thread.
Small callbacks update state synchronously. Network requests, file I/O,
decoding and expensive calculations belong off that thread; deliver only the
resulting state change back. No application-specific workflow is built in.

```text
UI event -> short state change / start work -> return to the event loop
                              |
                              v
                  worker or host async service
                  I/O, decode, cancellation checks
                              |
                              v
                  bounded result queue + wake
                              |
                              v
                  UI-thread state update -> draw
```

## Existing boundaries and limits

| Path | Execution and guarantee | Developer responsibility |
| --- | --- | --- |
| Typed callbacks / commands | Synchronous on the UI thread. | Never wait for a network reply, disk operation, lock held by a worker, thread join or future from a callback. |
| Desktop `Application::messages` / `UiSender` | Bounded 256-message queue, coalesced wakes, at most 64 messages serviced per turn; no idle polling executor. Full/closed results are explicit. | Coalesce optional progress, handle overload and shutdown; do not spin/retry on the UI thread. |
| Mobile `Updater` | Bounded 256-change FIFO, at most 64 callbacks per turn, wake remaining work for another turn. `try_update` returns the closure on full/closed errors. | Retry required completions on a worker using the returned closure; `update` is a convenience that drops a rejected change and returns false. |
| Linux portal dialogs, link/file dispatch, notification send/remove | Background D-Bus work; at most four concurrent explicit service operations; bounded method/portal waits. | Use callback/request/async entry points from the UI. A callback's thread is API-specific; route state updates through the sender. |
| macOS native panels and notification submission | Begin on the main thread as required by AppKit; OS completions are asynchronous. Some acceptance/removal callbacks may complete inline. | Keep completion callbacks short and reentrancy-safe; do not assume a method named `async` always defers its callback. |
| File helpers (`read_text_file`, `save_text_file`, checked Trash/preflight) | Some are intentionally blocking, bounded helpers; asynchronous request variants exist for OS dispatch. | Run blocking filesystem and Trash work on a worker, never during paint or UI event handling. |
| Keychain / device authentication | Separate optional security crate. Secret operations use an ordered bounded worker; authentication uses native completion APIs. | Handle unsupported, denied, busy and cancelled results; never print secrets. |
| WASM | Browser promises/event callbacks and demand-driven animation frames; no general multithreaded CPU executor is supplied. | `async` alone does not move CPU work off the browser's main thread; use a host worker integration for heavy work. |
| Maps example | Native workers / bounded browser concurrency and response sizes; not a reusable maps executor. | Its long-session tile cache/job scheduling still needs SDK-level budgets and cancellation before promotion to a reusable component. |

Bounded callback count is not a millisecond latency guarantee: one application
callback can still block for a long time. UI handlers should apply prepared
results, not perform the expensive computation themselves.

## Cancellation and stale results

- Give replaceable jobs a generation/request ID. Discard obsolete results on
  delivery and, where possible, before queued work starts.
- Poll a cancellation flag between CPU batches; use native/network deadlines.
  Dropping a sender does not automatically cancel arbitrary application work.
- Coalesce progress updates. Keep required completions distinct and retry
  overload off the UI thread. Do not silently treat a rejected enqueue as success.
- Close queues during shutdown and ignore callbacks after their owner is gone.
  Do not hold internal locks while invoking callbacks or dropping their captures.
- Keep state borrows out of futures that outlive the callback. Send owned data
  to a worker and apply an owned result through the toolkit queue.

## Verification and open work

The SDK-readiness regressions exercise mobile queue saturation, FIFO ordering,
ownership-preserving retry, per-turn batching, wakeup and shutdown, alongside
existing desktop message-pump and native-service tests. These do not replace
native latency profiling under load.

Async I/O does not remove UI composition, layout or painting costs. State
changes can rebuild the declarative tree. `canvas_live` can request paint
without recomposition, but it is not a retained large-scene editor. Cull and
reuse expensive draw data; benchmark representative primitive counts.
The parallel software fallback still uses full-frame worker scratch buffers,
and tiled-opacity work can be repeated across workers. Its early framebuffer
limit is not a complete aggregate memory budget; that remains a performance
hardening gate, not an async success claim.

Before claiming responsiveness for a large scene, record release-mode event
latency and frame-time distributions, input while workers are busy, maximum
queued work, cancellation latency, memory after a long session, and shutdown
with requests in flight. Compare the same workload and rendering fidelity.
Do not promise that native rendering or `async` automatically makes an app faster.
