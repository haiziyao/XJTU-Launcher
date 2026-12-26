"""Publish only verified Launcher previews, keeping the last good HTML on error."""
import hashlib
import json
import os
from pathlib import Path
import re
import tempfile
from urllib.parse import urlsplit
import urllib.request

from preview_upload import upload

SITE = Path("/srv/xjtu-launcher/site")
ORIGIN = "https://xjtu-launcher.cn"
VERSION = r"[0-9]+\.[0-9]+\.[0-9]+-preview\.([1-9][0-9]*)"
BASE = ORIGIN + "/download/android-preview/"


def release(data):
    version = data["versionName"]
    match = re.fullmatch(VERSION, version)
    name = "Launcher-" + version + "-arm64.apk"
    if not (match and data["channel"] == "preview"
            and data["applicationId"] == "cn.xjtu.launcher.preview"
            and data["abi"] == "arm64-v8a" and data["minSdk"] == 26
            and type(data["versionCode"]) is int and int(match[1]) == data["versionCode"]
            and type(data["bytes"]) is int and 0 < data["bytes"] <= 256 * 1024 * 1024
            and re.fullmatch("[0-9a-f]{64}", data["sha256"])
            and data["url"] == ORIGIN + "/mobile/preview/" + name):
        raise ValueError("unexpected preview manifest")
    return name


def render(html, data, name):
    fields = [
        (r'(?<=class="tag-item tag-version">v)' + VERSION, data["versionName"]),
        (re.escape(BASE) + r'Launcher-' + VERSION + r'-arm64\.apk', BASE + name),
        (r'(?<=ARM64 · APK · )[0-9.]+ MiB', '%.1f MiB' % (data["bytes"] / 1048576)),
    ]
    for pattern, replacement in fields:
        html, count = re.subn(pattern, replacement, html)
        if count != 1:
            raise ValueError("missing or duplicate Android field")
    return html


def verify_download(name, data):
    # Range suppresses download statistics and still returns all bytes.
    request = urllib.request.Request(BASE + name, headers={"Range": "bytes=0-"})
    digest = hashlib.sha256()
    size = 0
    with urllib.request.urlopen(request, timeout=45) as response:
        url = urlsplit(response.geturl())
        if (url.scheme, url.netloc, url.path) != (
                "https", "dl.xjtu-launcher.cn", "/android-preview/" + name):
            raise ValueError("expected signed OSS download")
        for chunk in iter(lambda: response.read(1024 * 1024), b""):
            size += len(chunk)
            if size > data["bytes"]:
                raise ValueError("oversize APK")
            digest.update(chunk)
    if size != data["bytes"] or digest.hexdigest() != data["sha256"]:
        raise ValueError("download verification failed")


def replace(path, text):
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=str(path.parent),
                                     delete=False) as handle:
        handle.write(text)
        os.fchmod(handle.fileno(), 0o644)
    try:
        os.replace(handle.name, str(path))
    finally:
        if os.path.exists(handle.name):
            os.unlink(handle.name)


def sync(site, state):
    manifest = site / "mobile/preview/latest.json"
    page = site / "android/index.html"
    raw = manifest.read_bytes()
    data = json.loads(raw)
    name = release(data)
    identity = {key: data[key] for key in ("versionName", "versionCode", "bytes", "sha256")}
    previous = json.loads(state.read_bytes()) if state.exists() else None
    html = page.read_text(encoding="utf-8")
    updated = render(html, data, name)
    if previous == identity and updated == html:
        return
    if previous and previous != identity and data["versionCode"] <= previous["versionCode"]:
        raise ValueError("refusing downgrade or republished version")
    apk = manifest.parent / name
    if apk.is_symlink() or apk.stat().st_size != data["bytes"]:
        raise ValueError("missing or incomplete local APK")
    content = apk.read_bytes()
    if hashlib.sha256(content).hexdigest() != data["sha256"]:
        raise ValueError("source checksum mismatch")
    if previous != identity:
        upload(name, content)
    verify_download(name, data)
    if raw != manifest.read_bytes() or html != page.read_text(encoding="utf-8"):
        raise ValueError("release or website changed during sync")
    if updated != html:
        replace(page, updated)
    replace(state, json.dumps(identity))
    print("Verified website download:", name)


if __name__ == "__main__":
    sync(SITE, Path("/var/lib/xjtu-preview/verified.json"))
