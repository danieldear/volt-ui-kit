#!/usr/bin/env python3
"""Generate versioned context only from a fixed list of checked-in example sources."""
import argparse
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
PATTERNS = {
    "rust_counter.rs": "Typed callbacks and recomposition",
    "port_one_panel.rs": "Scoped child state and an existing reducer",
    "rust_keyed_list.rs": "Stable identity through reorder/removal",
    "rust_responsive.rs": "Responsive stacks and breakpoints",
    "ui_lab/jobs.rs": "Cancellation, bounded messages and obsolete results",
}


def outputs():
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version = "([^"]+)"', manifest, re.M)[1]
    guide = f"""# Volt UI Kit {version} — Rust UI context

For the source revision containing this file; package version alone is not an API pin.
Use volt_ui_kit::ui::prelude::* for typed views. A view borrows &State and returns
Element<State>. Events receive &mut State; do not capture a borrow from view().
Use .key(stable_id) on interactive controls; scope child state with .map_state().
Start a native window with native::Application::new(title, state, view).run().
Start a portable desktop project: cargo volt new my-app --template navigation.
The JSON format is data, not executable Rust; see docs/json-ui.md for its limits.
Worker messages are bounded: coalesce optional progress; retry required completions
off the UI thread, stop on Closed and reject obsolete generations in update().
For complete signatures, generate cargo doc for the same revision and features.

Five source-backed patterns:\n"""
    full = []
    for filename, label in PATTERNS.items():
        path = "examples/" + filename
        guide += f"- {label}: {path}\n"
        source = (ROOT / path).read_text(encoding="utf-8").split("#[cfg(test)]", 1)[0].rstrip()
        full.append(f"## {label}\nSource: {path}\n\n```rust\n{source}\n```\n")
    return {"llms.txt": guide, "llms-full.txt": guide + "\n" + "\n".join(full)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    for name, text in outputs().items():
        path = ROOT / name
        if args.check:
            if not path.exists() or path.read_text(encoding="utf-8") != text:
                raise SystemExit(f"{name} is stale: run python3 scripts/generate_ai_docs.py")
        else:
            path.write_text(text, encoding="utf-8")
