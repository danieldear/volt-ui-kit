"""Regression checks for the static site and public-repository tooling."""
import contextlib
import io
import json
import re
import subprocess
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import build_docs_site
from check_repo import Site, check_link, inspect_site
import configure_github


class PackageBoundaryTests(unittest.TestCase):
    def test_metadata_basename_patterns_are_anchored_to_the_package_root(self):
        manifest = (build_docs_site.ROOT / "Cargo.toml").read_text()
        include = json.loads(next(line.partition("=")[2].strip()
                                  for line in manifest.splitlines()
                                  if line.startswith("include =")))
        for name in ("Cargo.toml", "README.md", "LICENSE", "CHANGELOG.md"):
            self.assertIn("/" + name, include)
            self.assertNotIn(name, include,
                             "unanchored basenames can package ignored tooling files")


class SecurityWorkflowTests(unittest.TestCase):
    def test_audit_covers_all_tracked_lockfiles_not_only_the_root(self):
        workflow = (build_docs_site.ROOT / ".github/workflows/security.yml").read_text()
        self.assertIn("git ls-files -z -- Cargo.lock '**/Cargo.lock'", workflow)
        self.assertIn('cargo audit --file "$lock" || status=1', workflow)
        self.assertIn('exit "$status"', workflow)

    def test_history_scan_includes_merge_resolution_diffs_and_redacts_values(self):
        workflow = (build_docs_site.ROOT / ".github/workflows/security.yml").read_text()
        command = next(line for line in workflow.splitlines()
                       if 'gitleaks" git ' in line)
        self.assertIn('--log-opts="--all -m"', command)
        self.assertIn('--redact=100', command)
        self.assertIn('contents: read', workflow)


class AttributionTests(unittest.TestCase):
    def test_shared_settings_disable_commit_pr_and_session_attribution(self):
        settings = json.loads((build_docs_site.ROOT / ".claude/settings.json").read_text())
        self.assertEqual(settings, {
            "attribution": {"commit": "", "pr": "", "sessionUrl": False},
        })

    def test_local_agent_state_is_ignored_but_shared_policy_is_not(self):
        root = build_docs_site.ROOT
        local = [".claude/settings.local.json", ".claude/worktrees/example/README.md",
                 ".claude/sessions/local.json"]
        with tempfile.TemporaryDirectory() as directory:
            empty_ignore = Path(directory) / "empty-ignore"
            empty_ignore.write_text("")
            command = ["git", "-c", f"core.excludesFile={empty_ignore}", "check-ignore", "--no-index", "--"]
            result = subprocess.run(command + local, cwd=root, capture_output=True, text=True, check=True)
            self.assertEqual(result.stdout.splitlines(), local)
            result = subprocess.run(command + [".claude/settings.json"], cwd=root, capture_output=True, text=True)
            self.assertEqual(result.returncode, 1, result.stderr)


class SiteTests(unittest.TestCase):
    def test_platform_matrix_and_async_guide_are_published_and_linked(self):
        root = build_docs_site.ROOT
        matrix = (root / "docs/platform-support.md").read_text()
        for platform in ("macOS", "Windows", "Linux", "Web / WASM", "iOS", "Android"):
            self.assertIn(platform, matrix)
        self.assertIn("Implementation, compilation and native acceptance are different facts", matrix)
        self.assertIn("Maps remain an example-level prototype", matrix)
        self.assertIn("platform-support.md", (root / "README.md").read_text())
        for slug in ("platform-support", "async-and-events"):
            self.assertIn(f"guides/{slug}.html", json.loads((root / "docs/site-manifest.json").read_text()))
            html = (root / f"docs/guides/{slug}.html").read_text()
            self.assertIn("bounded", html.lower())
        for path in ("docs/components.md", "docs/guides/components.html"):
            content = (root / path).read_text()
            self.assertIn("dedicated detented sheet", content)
            self.assertNotIn("`bottom_sheet(body)` reuses `Drawer`", content)

    def test_release_docs_agree_on_full_catalog_and_publication(self):
        root = build_docs_site.ROOT
        for name in ("README.md", "examples/README.md", "docs/getting-started.md",
                     "docs/README.md", "CONTRIBUTING.md"):
            with self.subTest(document=name):
                self.assertIn("./scripts/run_catalog.sh", (root / name).read_text())
        readme = (root / "README.md").read_text()
        version = re.search(r'^version = "([^"]+)"',
                            (root / "Cargo.toml").read_text(), re.M).group(1)
        self.assertIn(f"Version {version}, pre-1.0", readme)
        checklist = (root / "docs/public-release.md").read_text()
        self.assertIn("## Publish the crate", checklist)
        self.assertIn("cargo publish --dry-run --locked --all-features", checklist)
        self.assertIn("does not reserve the name", checklist)
        self.assertNotIn("Private; unchanged by this work", checklist)
        self.assertNotIn("portal can follow independently", checklist)
        modes = (root / "examples/README.md").read_text()
        self.assertIn("## Catalog launch modes", modes)
        self.assertIn("--check", modes)
        guide = (root / "docs/guides/getting-started.html").read_text()
        self.assertIn("./scripts/run_catalog.sh", guide)
        self.assertIn("not yet on crates.io", guide)

    def test_complete_recipe_sources_match_reference_and_keep_excerpt_labels_elsewhere(self):
        root = build_docs_site.ROOT
        catalog = json.loads((root / "docs/assets/catalog-data.json").read_text())
        recipes = {"button-variants", "button-sizes", "button-states", "select",
                   "select-disabled", "select-vs-combobox", "table", "table-square"}
        complete = set()
        for page in catalog:
            html = (root / f"docs/reference/{page['slug']}.html").read_text()
            for section in page["sections"]:
                if section["id"] in recipes:
                    complete.add(section["id"])
                    self.assertIn("pub fn main()", section["code"])
                    self.assertNotIn("catalog-only", section["code"])
                    self.assertIn(f"--example samples -- {section['id']}</code>", html)
                    self.assertIn("Complete native Rust program.", html)
                else:
                    self.assertNotIn("pub fn main()", section["code"])
        self.assertEqual(complete, recipes)
        self.assertIn("Catalog excerpt:", (root / "docs/reference/badge.html").read_text())

    def test_real_site_is_valid(self):
        self.assertEqual(inspect_site(build_docs_site.ROOT), [])

    def test_site_rejects_active_content_and_external_resources(self):
        site = Site()
        site.feed('<script src="https://evil.example/x.js"></script><img src="//evil.example/a"><a onclick="x()" style="color:red">x</a><iframe></iframe>')
        self.assertGreaterEqual(len(site.errors), 5)

    def test_duplicate_ids_rejected(self):
        site = Site()
        site.feed('<h1 id="x">A</h1><p id="x">B</p>')
        self.assertIn("duplicate HTML id: x", site.errors)

    def test_live_script_exception_is_exact_and_never_allows_inline_code(self):
        site = Site(live=True)
        site.feed('<script type="module" src="live.js"></script>')
        self.assertEqual(site.errors, [])
        for bad in ('<script type="module" src="other.js"></script>',
                    '<script type="module" src="live.js">alert(1)</script>',
                    '<script src="https://evil.example/x.js"></script>'):
            site = Site(live=True)
            site.feed(bad)
            self.assertTrue(site.errors, bad)

    def test_reference_previews_cannot_embed_frames_or_srcdoc(self):
        for frame in ('<iframe src="../live/index.html?embed=button" title="Live Rust" loading="lazy" sandbox="allow-scripts allow-same-origin"></iframe>',
                      '<iframe srcdoc="bad"></iframe>'):
            site = Site(modules=('../live/catalog-previews.js',))
            site.feed(frame)
            self.assertTrue(site.errors)

    def test_direct_catalog_script_exception_is_exact(self):
        for relative in ('live/catalog-previews.js', '../live/catalog-previews.js'):
            site = Site(modules=(relative,))
            site.feed(f'<script type="module" src="{relative}"></script>')
            self.assertEqual(site.errors, [])
            for extra in (' onclick="evil()"', ' async', ' integrity="unknown"'):
                bad = Site(modules=(relative,))
                bad.feed(f'<script type="module" src="{relative}"{extra}></script>')
                self.assertTrue(bad.errors)
        site = Site(modules=('live/catalog-previews.js',))
        site.feed('<script type="module" src="live/catalog-previews.js">evil()</script>')
        self.assertTrue(site.errors)

    def test_directory_and_reference_previews_are_source_backed_canvases(self):
        docs = build_docs_site.ROOT / 'docs'
        directory = (docs / 'reference/index.html').read_text()
        catalog = json.loads((docs / "assets/catalog-data.json").read_text())
        self.assertEqual(directory.count('data-volt-mode="directory"'),
                         sum(bool(page['sections']) for page in catalog))
        self.assertNotIn('images/components/', directory)
        slots = 0
        for path in (docs / 'reference').glob('*.html'):
            if path.name == 'index.html':
                continue
            html = path.read_text()
            slots += html.count('data-volt-page=')
            self.assertNotIn('<iframe', html)
            self.assertNotIn('images/components/', html)
        catalog = json.loads((docs / "assets/catalog-data.json").read_text())
        self.assertEqual(slots, sum(len(page["sections"]) for page in catalog))
        self.assertFalse(any(name.startswith('images/components/') for name in build_docs_site.FILES))

    def test_web_staging_publishes_only_expected_runtime_outputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            assets = Path(tmp) / 'pkg'
            assets.mkdir()
            for name in ('volt_web_catalog.js', 'volt_web_catalog_bg.wasm', 'private.txt'):
                (assets / name).write_bytes(b'test')
            output = Path(tmp) / 'site'
            build_docs_site.build(output, assets)
            self.assertTrue((output / 'live/pkg/volt_web_catalog_bg.wasm').is_file())
            self.assertFalse((output / 'live/pkg/private.txt').exists())
            self.assertTrue((output / 'live/volt-host.js').is_file())
            (assets / 'volt_web_catalog.js').unlink()
            (assets / 'volt_web_catalog.js').symlink_to(assets / 'private.txt')
            with self.assertRaises(ValueError):
                build_docs_site.build(Path(tmp) / 'refused', assets)
            self.assertFalse((Path(tmp) / 'refused').exists())

    def test_redesign_fonts_are_local_licensed_and_staged(self):
        docs = build_docs_site.ROOT / "docs"
        html = (docs / "index.html").read_text()
        css = (docs / "assets/site.css").read_text()
        self.assertIn("font-src 'self'", html)
        self.assertIn('font-display: swap', css)
        self.assertIn('assets/fonts/OFL.txt', build_docs_site.FILES)
        self.assertIn('SIL OPEN FONT LICENSE', (docs / "assets/fonts/OFL.txt").read_text())
        for resource in re.findall(r'url\([\"\x27]?([^\"\x27)]+)', css):
            self.assertNotRegex(resource, r'^(?:[a-z]+:|//)')
            target = (docs / "assets" / resource).resolve()
            self.assertTrue(target.is_relative_to(docs.resolve()))
            self.assertTrue(target.is_file())
            self.assertIn(target.relative_to(docs).as_posix(), build_docs_site.FILES)

    def test_landing_page_claims_match_the_kit(self):
        docs = build_docs_site.ROOT / "docs"
        html = (docs / "index.html").read_text()
        # Palettes and settings the kit does not have, and screen-capture
        # claims for what are headless renders, must not come back.
        for invented in ("Orchid", "Sage", "Graphite", "Soft corners",
                         "Native capture", "Actual native output", "translucent navigation"):
            self.assertNotIn(invented, html)
        self.assertNotIn("<img", html)
        self.assertNotIn("<iframe", html)
        self.assertEqual(html.count('data-volt-page='), 2)
        self.assertIn('src="live/catalog-previews.js"', html)
        # Gallery slots name only apps the browser build can mount, each once.
        apps = re.findall(r'data-volt-app="([a-z]+)"', html)
        web = (build_docs_site.ROOT / "examples/web/src/lib.rs").read_text()
        mountable = set(re.findall(r'^\s*"([a-z]+)" => WebView::new\(', web, re.M))
        self.assertEqual(sorted(apps), sorted(set(apps)))
        self.assertEqual(set(apps), mountable)
        # The Catalog's numbers and live dashboard open the Components index,
        # and its counts come from the Catalog's own metadata.
        catalog = json.loads((docs / "assets/catalog-data.json").read_text())
        components = sum(page["group"] == "Components" for page in catalog)
        patterns = sum(page["group"] == "Patterns" for page in catalog)
        examples = sum(len(page["sections"]) for page in catalog)
        index = (docs / "reference/index.html").read_text()
        text = re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", index))
        self.assertIn(f" {components} Components ", text)
        self.assertIn(f" {patterns} App patterns ", text)
        self.assertIn(f" {examples} Rendered examples ", text)
        self.assertIn('data-volt-page="dashboard" data-volt-section="dashboard"', index)
        self.assertIn("./scripts/run_catalog.sh", index)
        # Every image the page shows, at every size, exists and is published,
        # and is a Catalog render: apps that are not released stay off the page.
        images = re.findall(r'(?:src|srcset)="([^"]+)"', html)
        paths = {part.split()[0] for value in images for part in value.split(",")}
        for path in paths:
            if path.startswith("images/"):
                self.assertTrue((docs / path).is_file(), path)
                self.assertIn(path, build_docs_site.FILES + tuple(
                    build_docs_site.generated_files(build_docs_site.ROOT)))
                self.assertRegex(path, r"^images/(?:catalog|theming)/", path)

    def test_landing_motion_control_and_high_contrast_labels(self):
        docs = build_docs_site.ROOT / "docs"
        html = (docs / "index.html").read_text()
        css = (docs / "assets/site.css").read_text()
        self.assertIn('id="pause-motion"', html)
        self.assertIn('Pause decorative motion', html)
        self.assertIn('animation-play-state: paused', css)
        self.assertIn('.swatch .sr-only { position: static;', css)

    def test_links_cannot_escape_root_or_use_javascript(self):
        root = build_docs_site.ROOT
        source = root / "docs/index.html"
        for link in ["../../outside.txt", "javascript:alert(1)", "#missing", "assets/missing.css"]:
            self.assertIsNotNone(check_link(root, source, link, {"main"}))
        self.assertIsNone(check_link(root, source, "#main", {"main"}))

    def test_generated_manifest_rejects_escapes_active_files_and_duplicates(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "docs").mkdir()
            for entries in [["../private.txt"], ["assets/runtime.js"],
                            ["reference/one.html", "reference/one.html"],
                            [1], {"reference/one.html": True}]:
                (root / "docs/site-manifest.json").write_text(json.dumps(entries))
                with self.assertRaises(ValueError):
                    build_docs_site.generated_files(root)

    def test_published_component_pages_and_preview_dimensions_match_metadata(self):
        docs = build_docs_site.ROOT / "docs"
        catalog = json.loads((docs / "assets/catalog-data.json").read_text())
        manifest = set(build_docs_site.generated_files(build_docs_site.ROOT))
        self.assertEqual(len(catalog), 52)
        for page in catalog:
            target = f"reference/{page['slug']}.html"
            self.assertIn(target, manifest)
            html = (docs / target).read_text()
            self.assertIn('Try it in the native Catalog', html)
            for section in page['sections']:
                image = f"images/components/{section['image']}"
                self.assertNotIn(image, manifest)
                self.assertNotIn(f'src="../{image}"', html)
                self.assertIn(f'data-volt-page="{page["slug"]}"', html)
                self.assertIn(f'data-volt-section="{section["id"]}"', html)
                self.assertIn('src="../live/catalog-previews.js"', html)
                self.assertGreater(section['width'], 0)
                self.assertGreater(section['height'], 0)
                height = max(160, min(760, section['height']))
                self.assertIn(f'data-volt-section="{section["id"]}" data-volt-height="{height}"', html)
                # Old PNGs are archival, not a requirement for new live previews.
                # Pixel rendering of every section is covered by real-browser QA.
                if (docs / image).is_file():
                    data = (docs / image).read_bytes()
                    self.assertEqual(data[:8], b'\x89PNG\r\n\x1a\n')
                    self.assertEqual(int.from_bytes(data[16:20], 'big'), section['width'])
                    self.assertEqual(int.from_bytes(data[20:24], 'big'), section['height'])

    def test_cross_page_html_anchor_checked(self):
        root = build_docs_site.ROOT
        source = root / 'docs/index.html'
        self.assertIsNone(check_link(root, source, 'guides/getting-started.html#your-first-window'))
        self.assertIsNotNone(check_link(root, source, 'guides/getting-started.html#missing-anchor'))

    def test_staging_is_allowlisted_and_refuses_existing_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "site"
            build_docs_site.build(output)
            files = {p.relative_to(output).as_posix() for p in output.rglob("*") if p.is_file()}
            self.assertEqual(files, set(build_docs_site.FILES) | {"live/volt-host.js", "live/text-input.js", "llms.txt", "llms-full.txt"})
            for name in ("llms.txt", "llms-full.txt"):
                self.assertEqual((output / name).read_bytes(), (build_docs_site.ROOT / name).read_bytes())
            with self.assertRaises(ValueError):
                build_docs_site.build(output)
            self.assertTrue((output / "index.html").is_file())

    def test_staging_rejects_linked_assets_before_creating_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "docs").mkdir()
            (root / "outside.html").write_text("private")
            (root / "docs/index.html").symlink_to(root / "outside.html")
            with patch.object(build_docs_site, "ROOT", root), patch.object(build_docs_site, "FILES", ("index.html",)):
                with self.assertRaises(ValueError):
                    build_docs_site.build(root / "output")
            self.assertFalse((root / "output").exists())


class GitHubTests(unittest.TestCase):
    def setUp(self):
        # Mocked API examples must not look like live configuration receipts.
        self.output = contextlib.redirect_stdout(io.StringIO())
        self.output.__enter__()
        self.addCleanup(self.output.__exit__, None, None, None)

    def test_inspection_does_not_write(self):
        calls = []
        def fake(endpoint, method="GET", payload=None):
            calls.append(method)
            return {"full_name": "danieldear/volt-ui-kit", "visibility": "private", "default_branch": "main"}
        with patch("sys.argv", ["configure_github.py"]), patch.object(configure_github, "api", side_effect=fake):
            configure_github.main()
        self.assertTrue(all(method == "GET" for method in calls))

    def test_apply_does_not_change_visibility_or_publish_pages(self):
        calls = []
        policy = json.loads((configure_github.ROOT / ".github/main-protection.json").read_text())
        def fake(endpoint, method="GET", payload=None):
            calls.append((endpoint, method, payload))
            if endpoint.endswith("/protection") and method == "GET":
                return policy
            if endpoint.endswith("/actions/permissions") and method == "GET":
                return {"enabled": True, "allowed_actions": "selected"}
            return {"full_name": "danieldear/volt-ui-kit", "visibility": "public", "default_branch": "main"}
        with patch("sys.argv", ["configure_github.py", "--apply"]), patch.object(configure_github, "api", side_effect=fake):
            configure_github.main()
        self.assertTrue(any(endpoint.endswith("/protection") and method == "PUT" for endpoint, method, _ in calls))
        self.assertFalse(any("visibility" in (payload or {}) or "/pages" in endpoint for endpoint, _, payload in calls))
        self.assertTrue(any(payload and payload.get("allowed_actions") == "selected" for _, _, payload in calls))

    def test_policy_readback_rejects_missing_or_weakened_rules(self):
        policy = json.loads((configure_github.ROOT / ".github/main-protection.json").read_text())
        configure_github.verify_protection(policy, policy)
        for key in ["enforce_admins", "required_conversation_resolution", "allow_force_pushes", "allow_deletions"]:
            wrong = dict(policy)
            wrong[key] = not policy[key]
            with self.assertRaises(RuntimeError):
                configure_github.verify_protection(wrong, policy)
        wrong = dict(policy)
        wrong["required_status_checks"] = {"strict": False, "contexts": []}
        with self.assertRaises(RuntimeError):
            configure_github.verify_protection(wrong, policy)
        wrong = dict(policy)
        wrong["required_pull_request_reviews"] = None
        with self.assertRaises(RuntimeError):
            configure_github.verify_protection(wrong, policy)

    def test_non_main_repository_refused_before_writes(self):
        with patch("sys.argv", ["configure_github.py", "--apply"]), patch.object(configure_github, "api", return_value={"full_name": "owner/repo", "visibility": "private", "default_branch": "other"}) as api:
            with self.assertRaises(RuntimeError):
                configure_github.main()
        self.assertEqual(api.call_count, 1)


if __name__ == "__main__":
    unittest.main()
