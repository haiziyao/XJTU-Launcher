import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import sync_preview as sync


class SyncTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.site = Path(temp.name)
        self.page = self.site / "android/index.html"
        self.manifest = self.site / "mobile/preview/latest.json"
        self.state = self.site / "verified.json"
        self.page.parent.mkdir()
        self.manifest.parent.mkdir(parents=True)
        source = Path(__file__).resolve().parents[2] / "website/android/index.html"
        self.original = source.read_bytes()
        self.page.write_bytes(self.original)
        self.data = self.publish(6)

    def publish(self, code):
        name = "Launcher-0.1.0-preview.{}-arm64.apk".format(code)
        content = b"x" * 1048576
        (self.manifest.parent / name).write_bytes(content)
        data = dict(channel="preview", applicationId="cn.xjtu.launcher.preview",
                    versionCode=code, versionName="0.1.0-preview.{}".format(code),
                    minSdk=26, abi="arm64-v8a", bytes=len(content),
                    url=sync.ORIGIN + "/mobile/preview/" + name,
                    sha256=hashlib.sha256(content).hexdigest())
        self.manifest.write_text(json.dumps(data))
        return data

    def run_sync(self):
        sync.sync(self.site, self.state)

    @patch("sync_preview.upload")
    @patch("sync_preview.verify_download")
    def test_publish_only_once(self, verify, upload):
        self.run_sync()
        self.run_sync()
        upload.assert_called_once()
        verify.assert_called_once()
        html = self.page.read_text()
        self.assertIn("v0.1.0-preview.6", html)
        self.assertIn("1.0 MiB", html)
        self.assertIn(sync.BASE + "Launcher-0.1.0-preview.6-arm64.apk", html)
        self.publish(5)
        with self.assertRaises(ValueError):
            self.run_sync()
        self.assertEqual(html, self.page.read_text())

    @patch("sync_preview.upload")
    @patch("sync_preview.verify_download")
    def test_failure_keeps_page(self, verify, upload):
        upload.side_effect = IOError()
        with self.assertRaises(IOError):
            self.run_sync()
        verify.assert_not_called()
        upload.side_effect = None
        verify.side_effect = ValueError()
        with self.assertRaises(ValueError):
            self.run_sync()
        verify.side_effect = lambda *_: self.publish(7)
        with self.assertRaises(ValueError):
            self.run_sync()
        self.assertEqual(self.page.read_bytes(), self.original)
        self.assertFalse(self.state.exists())

    @patch("sync_preview.upload")
    def test_bad_input_stops_before_upload(self, upload):
        for field, value in (("sha256", "0" * 64), ("url", "https://elsewhere.example/file"),
                             ("bytes", 0), ("versionCode", 7), ("channel", "stable"),
                             ("applicationId", "other"), ("abi", "x86")):
            self.manifest.write_text(json.dumps(dict(self.data, **{field: value})))
            with self.assertRaises(ValueError):
                self.run_sync()
        upload.assert_not_called()
