#!/usr/bin/env bash
# Build only an isolated test package on this host. Other OSes use Desktop Build.
set -euo pipefail
cd "$(dirname "$0")/.."
case "$(uname -s)" in
  Darwin) host=macos; bundle=app ;;
  MINGW*|MSYS*|CYGWIN*) host=windows; bundle=nsis ;;
  Linux) host=linux; bundle=deb ;;
  *) echo '当前系统不支持桌面验收包。' >&2; exit 1 ;;
esac
if [[ $# -gt 1 || ${1:-$host} != "$host" ]]; then
  echo "本机可运行 ./dev-tools/build.sh ${host}。跨平台或全部构建请在 GitHub Actions 选择 Desktop Build。" >&2
  exit 2
fi
version=$(node -p "require('./src-tauri/tauri.conf.json').version")
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo '桌面版本号格式错误。' >&2; exit 1; }
export XJTU_LAUNCHER_HOME_DIR=".xjtu-launcher-acceptance-v${version//./}"
export XJTU_UPDATE_PUBLIC_KEY=''
if [[ -n ${GITHUB_ENV:-} ]]; then
  echo "ACCEPTANCE_HOME=$XJTU_LAUNCHER_HOME_DIR" >> "$GITHUB_ENV"
fi
npm run app:build -- --debug --bundles "$bundle" --config src-tauri/tauri.acceptance.conf.json --no-sign
echo "验收包目录 src-tauri/target/debug/bundle/，应用设置目录 ~/$XJTU_LAUNCHER_HOME_DIR/"
