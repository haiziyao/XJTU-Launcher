import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import release


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        root = patch.object(release, "ROOT", self.root)
        root.start()
        self.addCleanup(root.stop)
        self.write("package.json", '{\n  "version": "1.2.3"\n}')
        self.write("src-tauri/tauri.conf.json", release.read("package.json"))
        self.write("package-lock.json", json.dumps({
            "version": "1.2.3",
            "packages": {"": {"version": "1.2.3"}, "other": {"version": "1.2.3"}},
        }, indent=2))
        cargo = 'name = "xjtu-launcher"\nversion = "1.2.3"\n'
        self.write("src-tauri/Cargo.toml", "[package]\n" + cargo)
        self.write("src-tauri/Cargo.lock", "[[package]]\n" + cargo)
        self.write("README.md", "当前开发版本为 `1.3.0`\n" + "\n".join(
            f"[下载]({release.DOWNLOAD}v1.2.3/XJTU.Launcher_1.2.3_{asset})"
            for asset in release.ASSETS))
        self.target("1.2.3")

    def write(self, path, text):
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text, encoding="utf-8")

    def target(self, version):
        self.write("dev-tools/release.json", json.dumps({"version": version}))
        self.write("docs/releases/README.md", f"| [{version}](v{version}.md) | 2026-01-01 | 最新 | 测试 |")
        self.write(f"docs/releases/v{version}.md", f"# XJTU Launcher v{version}\n" +
                   "".join(f"## {name}\n\n正文\n" for name in ("摘要", "验证", "已知限制", "下载")))

    @patch("release.subprocess.check_output", return_value=b'{"version":"1.2.3"}')
    def test_bump_and_repeat(self, _git):
        release.verify()
        with self.assertRaises(ValueError):
            release.verify(base="a" * 40)
        self.target("1.2.10")
        release.verify(sync=True)
        release.verify(sync=True)
        release.verify(base="a" * 40)
        self.assertEqual(release.manifest("package-lock.json")["packages"]["other"]["version"], "1.2.3")
        self.assertIn("`1.3.0`", release.read("README.md"))
        self.assertEqual(release.read("README.md").count("1.2.10"), 6)

    def test_development_can_be_ahead(self):
        for path, text in release.package_files("1.3.0"):
            self.write(path, text)
        release.verify()
        with self.assertRaises(ValueError):
            release.verify(sync=True)

    def test_incomplete_release_writes_nothing(self):
        self.target("1.3.0")
        self.write("docs/releases/v1.3.0.md", "YYYY-MM-DD")
        with self.assertRaises(ValueError):
            release.verify(sync=True)
        self.assertEqual(release.manifest("package.json")["version"], "1.2.3")

    def test_mixed_download_versions(self):
        self.write("README.md", release.read("README.md").replace("1.2.3", "1.2.4", 1))
        with self.assertRaises(ValueError):
            release.verify()

    def test_stale_lock(self):
        self.write("src-tauri/Cargo.lock", release.read("src-tauri/Cargo.lock").replace("1.2.3", "1.2.4"))
        with self.assertRaises(ValueError):
            release.verify()
