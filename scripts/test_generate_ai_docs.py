"""Agent context must be deterministic, source-backed and explicitly bounded."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import generate_ai_docs as generator


class AgentContextTests(unittest.TestCase):
    def test_context_tracks_version_and_only_the_reviewed_example_list(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'Cargo.toml').write_text('[package]\nversion = "0.6.99"\n')
            for name in generator.PATTERNS:
                source = root / 'examples' / name
                source.parent.mkdir(parents=True, exist_ok=True)
                source.write_text('fn reviewed_example() {}\n#[cfg(test)]\nmod tests { const TEST_ONLY: u8 = 1; }\n')
            (root / 'examples/private.txt').write_text('DO_NOT_PUBLISH')
            with patch.object(generator, 'ROOT', root):
                first = generator.outputs()
                self.assertEqual(first, generator.outputs())
            self.assertEqual(set(first), {'llms.txt', 'llms-full.txt'})
            self.assertIn('0.6.99', first['llms.txt'])
            full = first['llms-full.txt']
            self.assertEqual(full.count('fn reviewed_example()'), len(generator.PATTERNS))
            self.assertNotIn('TEST_ONLY', full)
            self.assertNotIn('DO_NOT_PUBLISH', full)
            for name in generator.PATTERNS:
                self.assertIn(f'examples/{name}', full)


if __name__ == '__main__':
    unittest.main()
