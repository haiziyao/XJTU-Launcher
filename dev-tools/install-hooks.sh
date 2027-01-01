#!/bin/sh
set -eu
cd "$(git rev-parse --show-toplevel)"
if git config --get core.hooksPath >/dev/null; then
    echo '保留已有 core.hooksPath，请将 dev-tools/hooks 里的检查接入现有脚本。' >&2
    exit 1
fi
hooks=$(git rev-parse --git-path hooks)
mkdir -p "$hooks"
for hook in commit-msg pre-push; do
    dst="$hooks/$hook"
    if [ -e "$dst" ] || [ -L "$dst" ]; then
        echo "保留已有 $dst，请核对其检查命令。"
        continue
    fi
    cp "dev-tools/hooks/$hook" "$dst"
    chmod +x "$dst"
    echo "已安装 $dst"
done
