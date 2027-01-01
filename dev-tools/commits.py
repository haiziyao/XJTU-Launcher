"""Validate desktop commit subjects at commit, push and CI time."""
import argparse
from pathlib import Path
import re
import subprocess
import sys

TYPES = 'feat fix docs refactor perf test build ci chore style revert'.split()
# Both tips predate the convention. Never exempt a moving branch name.
LEGACY_TIPS = (
    '43b0342a6807cf4598c7b13e6b38c1e3fedb9b09',  # main
    'e55b6ff689e1b1be709d2e93d576f941e618b378',  # dev-v0.9.3
)


def git(*args):
    return subprocess.check_output(['git', *args], encoding='utf-8').rstrip('\n')


def exists(ref):
    return subprocess.run(['git', 'cat-file', '-e', ref + '^{commit}'],
                          stderr=subprocess.DEVNULL).returncode == 0


def iteration(revision=''):
    # The index may differ from the working copy during a partial commit.
    readme = git('show', revision + ':README.md')
    match = re.search(r'^当前开发版本为 `(\d+\.\d+\.\d+(?:-preview\.\d+)?)`', readme, re.M)
    if not match:
        raise SystemExit(f'请在 {revision}:README.md 标明当前开发版本')
    return match[1]


def validate(subject, version):
    pattern = rf'\[{re.escape(version)}\] (?:{"|".join(TYPES)})(?:\([a-z0-9_-]+\))?: \S.*'
    if not re.fullmatch(pattern, subject):
        raise SystemExit(f'提交标题不符合规范。示例 [{version}] fix(campus): 修复课表重试失败\n'
                         f'可用类型 {" ".join(TYPES)}，详见 dev-tools/README.md')


def check_range(base, head):
    if not head.strip('0'):  # branch deletion
        return
    if not base.strip('0'):
        base = next((ref for ref in ('origin/dev', 'origin/main') if exists(ref)), '')
    exclude = ['^' + sha for sha in LEGACY_TIPS if exists(sha)]
    if base:
        exclude.append('^' + base)
    for sha in git('rev-list', '--no-merges', head, *exclude, '--').splitlines():
        try:
            validate(git('show', '-s', '--format=%s', sha), iteration(sha))
        except SystemExit as error:
            raise SystemExit(f'{sha[:12]} {error}') from error


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--message', type=Path)
    mode.add_argument('--range', nargs=2, metavar=('BASE', 'HEAD'))
    mode.add_argument('--push', action='store_true')
    args = parser.parse_args()
    if args.message:
        if not Path(git('rev-parse', '--git-path', 'MERGE_HEAD')).exists():
            validate(args.message.read_text(encoding='utf-8').partition('\n')[0], iteration())
    elif args.range:
        check_range(*args.range)
    else:
        for line in sys.stdin:
            _, head, ref, base = line.split()
            if ref.startswith('refs/heads/'):
                check_range(base, head)


if __name__ == '__main__':
    main()
