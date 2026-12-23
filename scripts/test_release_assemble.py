"""Offline unit tests for scripts/release-assemble.py (run: python3 -m unittest discover -s scripts -p 'test_release_assemble.py')."""
import importlib.util
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("release_assemble", os.path.join(HERE, "release-assemble.py"))
ra = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ra)


class DefuseMentions(unittest.TestCase):
    def test_bare_username_becomes_code(self):
        self.assertEqual(
            ra.defuse_mentions("- Inline @gif results download as soon as they arrive."),
            "- Inline `@gif` results download as soon as they arrive.",
        )
        self.assertEqual(ra.defuse_mentions("(@vote, @bing)"), "(`@vote`, `@bing`)")

    def test_leaves_code_emails_and_urls(self):
        for text in (
            "Run `@gif` in the composer",
            "mail idan@example.com",
            "https://t.me/@gif and https://github.com/@x",
            "```\n@gif\n```",
        ):
            self.assertEqual(ra.defuse_mentions(text), text)

    def test_keeps_changelog_credit(self):
        line = "* Inline @gif results load at once by @kotikdetka in https://github.com/kotikdetka/Qiro/pull/880"
        self.assertEqual(
            ra.defuse_mentions(line),
            "* Inline `@gif` results load at once by @kotikdetka in https://github.com/kotikdetka/Qiro/pull/880",
        )

        first = "* @kotikdetka made their first contribution in https://github.com/kotikdetka/Qiro/pull/1"
        self.assertEqual(ra.defuse_mentions(first), first)


class WithoutMacos(unittest.TestCase):
    def assemble(self, *extra):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            assets = root / "out"
            assets.mkdir()
            for p in ra.PACKAGES:
                if not p["id"].startswith("macos-"):
                    (assets / p["asset"]).write_bytes(b"x")
            for name in ra.UPDATE_BINARIES.values():
                (assets / name).write_bytes(b"x")
            (root / "changes.md").write_text("", encoding="utf-8")
            argv = ["ra", "--assets", str(assets), "--version", "1.2.3", "--repo", "o/r", "--changes",
                    str(root / "changes.md"), "--credentials", "none", "--notes-out", str(root / "n.md"), *extra]
            with mock.patch("sys.argv", argv):
                ra.main()
            return json.loads((assets / "latest.json").read_text(encoding="utf-8")), (root / "n.md").read_text(encoding="utf-8")

    def test_only_the_flag_allows_missing_mac_packages(self):
        with self.assertRaises(SystemExit):
            self.assemble()
        manifest, notes = self.assemble("--without-macos")
        self.assertEqual(len(manifest["platforms"]), 4)
        self.assertNotIn("qiro-macos", notes)
        self.assertIn("no Mac build", notes)
        self.assertIn("**Windows (x86_64", notes)


if __name__ == "__main__":
    unittest.main()
