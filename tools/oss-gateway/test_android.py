import http.client
import threading
import unittest
from unittest.mock import patch

import gateway


@patch.object(gateway, "APK_HOST", "dl.example.org")
class AndroidDownloads(unittest.TestCase):
    path = "/download/v0.1.0/XJTU-Launcher-0.1.0-preview.3-arm64.apk"
    origin = "https://android.xjtu-launcher.cn/"

    def test_custom_host_only_for_apk(self):
        self.assertTrue(gateway.signed_url(self.path[10:]).startswith("https://dl.example.org/"))
        self.assertTrue(gateway.signed_url("v0.8.2/app.exe").startswith(
            "https://" + gateway.PUBLIC_HOST + "/"))

    def test_preview_keys(self):
        name = "Launcher-0.1.0-preview.5-arm64.apk"
        self.assertTrue(gateway.allowed_key("android-preview/" + name))
        for suffix in ("../" + name, name + ".sig", "other.apk", "latest.json"):
            self.assertFalse(gateway.allowed_key("android-preview/" + suffix))

    def test_charon_apk(self):
        key = "v0.1.1/Charon-0.1.1-arm64.apk"
        self.assertTrue(gateway.allowed_key(key))
        self.assertTrue(gateway.is_installer(key))
        self.assertTrue(gateway.signed_url(key).startswith("https://dl.example.org/" + key + "?"))

    def test_origins(self):
        key = self.path[len("/download/"):]
        with patch.object(gateway, "SITE_ORIGIN", "https://xjtu-launcher.cn"):
            for origin in ("", self.origin, "https://xjtu-launcher.cn/android/",
                           "https://www.xjtu-launcher.cn/android/"):
                self.assertTrue(gateway.allowed_referer(origin, key))
            self.assertFalse(gateway.allowed_referer(self.origin, "v0.8.2/app.exe"))
            self.assertFalse(gateway.allowed_referer("https://android.xjtu-launcher.cn.example/", key))

    @patch.object(gateway, "log_event")
    @patch.object(gateway, "count_download")
    @patch.object(gateway, "object_exists", return_value=True)
    def test_download_start(self, exists, count, log):
        server = gateway.HTTPServer(("127.0.0.1", 0), gateway.Handler)
        self.addCleanup(server.server_close)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)

        def request(method="GET", **headers):
            conn = http.client.HTTPConnection(*server.server_address, timeout=3)
            try:
                headers.setdefault("Referer", self.origin)
                conn.request(method, self.path, headers=headers)
                return conn.getresponse().status
            finally:
                conn.close()

        with patch.object(gateway, "APK_HOST", ""):
            self.assertEqual(request(), 503)
        self.assertEqual(request("HEAD"), 302)
        self.assertEqual(request(Range="bytes=0-1"), 302)
        self.assertEqual(request(Referer="https://example.org/"), 403)
        count.assert_not_called()
        self.assertEqual(request(), 302)
        count.assert_called_once_with(self.path[len("/download/"):])
        exists.return_value = False
        self.assertEqual(request(), 404)
        self.assertEqual(count.call_count, 1)
