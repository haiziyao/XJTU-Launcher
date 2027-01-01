#!/usr/bin/env python3
"""Synchronize desktop release files, without building, tagging or publishing."""
import argparse
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION = r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)"
DOWNLOAD = "https://github.com/haiziyao/XJTU-Launcher/releases/download/"
ASSETS = ("aarch64.dmg", "x64.dmg", "x64-setup.exe")


def number(value):
    if not isinstance(value, str) or not re.fullmatch(VERSION, value):
        raise ValueError(f"版本应为 X.Y.Z，实际为 {value!r}")
    return tuple(map(int, value.split(".")))


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def manifest(path):
    return json.loads(read(path))


def check_notes(version):
    path = f"docs/releases/v{version}.md"
    notes = read(path)
    if (not notes.startswith(f"# XJTU Launcher v{version}\n")
            or "YYYY-MM-DD" in notes or "一句话说明这个版本" in notes
            or any(not re.search(rf"^## {section}\s*\n(?!#)\S", notes, re.M)
                   for section in ("摘要", "验证", "已知限制", "下载"))):
        raise ValueError(f"{path} 需要完整版本标题、摘要、验证、已知限制和下载说明，请移除模板占位符")
    index = read("docs/releases/README.md")
    latest = re.findall(r"^\|\s*([^|]+?)\s*\|[^|\n]*\|\s*最新\s*\|", index, re.M)
    if latest != [f"[{version}](v{version}.md)"]:
        raise ValueError(f"请在 docs/releases/README.md 将 {version} 登记为唯一最新版本")


def downloads(text, version):
    for name in ASSETS:
        pattern = re.escape(DOWNLOAD) + rf"v{VERSION}/XJTU\.Launcher_{VERSION}_{re.escape(name)}(?=\))"
        url = f"{DOWNLOAD}v{version}/XJTU.Launcher_{version}_{name}"
        text, count = re.subn(pattern, url, text)
        if count != 1:
            raise ValueError(f"README.md 应包含唯一的 {name} 官方下载链接")
    return re.sub(rf"请下载上面的 {VERSION} 覆盖安装", f"请下载上面的 {version} 覆盖安装", text)


def package_files(version):
    # Preserve ordering, indentation, and dependency versions in both lockfiles.
    for path in ("package.json", "package-lock.json", "src-tauri/tauri.conf.json"):
        text = read(path)
        data = json.loads(text)
        data["version"] = version
        if path == "package-lock.json":
            data["packages"][""]["version"] = version
        updated = re.sub(r'^  "version": "[^"]+"', f'  "version": "{version}"', text, flags=re.M)
        if path == "package-lock.json":
            updated = re.sub(r'("":\s*\{[^{}]*?"version": )"[^"]+"',
                             rf'\1"{version}"', updated, count=1)
        if json.loads(updated) != data:
            raise ValueError(f"{path} 结构变化，请检查版本字段")
        yield path, updated
    for path in ("src-tauri/Cargo.toml", "src-tauri/Cargo.lock"):
        prefix = r'\[package\]\n' if path.endswith(".toml") else r'\[\[package\]\]\n'
        pattern = '^(' + prefix + r'name = "xjtu-launcher"\nversion = )"[^"]+"'
        updated, count = re.subn(pattern, rf'\1"{version}"', read(path), flags=re.M)
        if count != 1:
            raise ValueError(f"{path} 找不到唯一的 xjtu-launcher 包")
        yield path, updated


def verify(sync=False, base=None):
    target = manifest("dev-tools/release.json")["version"]
    app = manifest("package.json")["version"]
    if sync and number(app) > number(target):
        raise ValueError("禁止降低开发包版本，请先更新 dev-tools/release.json")
    if not sync and number(app) < number(target):
        raise ValueError("应用版本落后于发版清单，请运行 sync")
    if base is not None:
        if not re.fullmatch("[a-fA-F0-9]{40}", base):
            raise ValueError("--base 需要完整的 40 位提交 SHA")
        previous = json.loads(subprocess.check_output(
            ["git", "show", f"{base}:package.json"], cwd=ROOT
        ))["version"]
        if app != target or number(target) <= number(previous):
            raise ValueError(f"发版要求应用版本 {app} 与清单 {target} 一致并高于基线 {previous}")
    check_notes(target)
    expected = dict(package_files(target if sync else app))
    expected["README.md"] = downloads(read("README.md"), target)
    changes = {path: text for path, text in expected.items() if read(path) != text}
    if changes and not sync:
        raise ValueError("以下文件版本不一致，请核查并运行 sync：" + ", ".join(changes))
    for path, text in changes.items():
        (ROOT / path).write_text(text, encoding="utf-8")
        print(f"已同步 {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("sync")
    commands.add_parser("check").add_argument("--base", metavar="SHA")
    args = parser.parse_args()
    try:
        verify(args.command == "sync", getattr(args, "base", None))
    except (KeyError, TypeError, ValueError, OSError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))
    print("桌面版本、下载链接与发布记录校验通过")


if __name__ == "__main__":
    main()
