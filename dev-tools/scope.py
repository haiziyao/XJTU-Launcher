"""Classify the complete change, including deleted paths and both ends of renames."""
import subprocess
import sys

DOCS = set("""README.md AGENTS.md CLAUDE.md dev.md todo_list.md acceptance_list.md
.github/pull_request_template.md dev-tools/README.md dev-tools/README.html""".split())
TOOLING = set(""".gitignore dev-tools/rules/preserve-main.json dev-tools/rules/require-ci.json .github/CODEOWNERS .github/workflows/check.yml
.github/workflows/main-guard.yml .github/workflows/desktop-build.yml .github/workflows/release.yml
dev-tools/hooks/commit-msg dev-tools/hooks/pre-push dev-tools/install-hooks.sh
dev-tools/merge.sh dev-tools/build.sh dev-tools/render.mjs""".split())
for module in ('commits', 'release', 'scope', 'approval'):
    TOOLING.update((f'dev-tools/{module}.py', f'dev-tools/test_{module}.py'))


def classify(paths):
    result = 'docs'
    for path in paths:
        if path in DOCS or (path.startswith(('docs/', 'dev-docs/', 'skills/'))
                            and path.endswith(('.md', '.html'))):
            continue
        if path not in TOOLING:
            return 'app'
        result = 'tooling'
    return result


def scope(base, tip):
    if not base.strip('0'):
        return 'app'
    base = subprocess.check_output(['git', 'rev-parse', '--verify', base + '^{commit}'], text=True).strip()
    raw = subprocess.check_output(['git', 'diff', '--no-renames', '--name-only',
                                   '-z', base, tip, '--'])
    paths = {p.decode(errors='replace') for p in raw.split(b'\0') if p}
    # Bootstrap only: register the existing 0.9.2 release without reissuing it.
    if base == '43b0342a6807cf4598c7b13e6b38c1e3fedb9b09' and 'dev-tools/release.json' in paths:
        import json
        if json.loads(subprocess.check_output(['git', 'show', tip + ':dev-tools/release.json'])) == {'version': '0.9.2'}:
            paths.remove('dev-tools/release.json')
            paths.add('dev-tools/release.py')
    return classify(paths)


if __name__ == '__main__':
    print(scope(*sys.argv[1:]))
