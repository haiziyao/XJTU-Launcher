import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

import commits


class CommitTests(unittest.TestCase):
    def test_subject(self):
        for kind in commits.TYPES:
            commits.validate(f'[0.9.3] {kind}: 更新课表', '0.9.3')
        commits.validate('[0.9.3] fix(campus): 修复重试', '0.9.3')
        for subject in ('fix: 重试', '[0.9.2] fix: 重试', '[0.9.3] fix(UI): 重试',
                        '[0.9.3] bugfix: 重试', '[0.9.3] feat:  '):
            with self.subTest(subject=subject), self.assertRaises(SystemExit):
                commits.validate(subject, '0.9.3')

    def test_hooks_and_history(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            src = Path(__file__).resolve().parent
            shutil.copytree(src / 'hooks', repo / 'dev-tools/hooks')
            for name in ('commits.py', 'install-hooks.sh'):
                shutil.copy(src / name, repo / 'dev-tools')
            env = {k: v for k, v in os.environ.items() if not k.startswith('GIT_')}
            env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM='1')

            def run(*cmd, ok=True):
                result = subprocess.run(cmd, cwd=repo, env=env, text=True, capture_output=True)
                self.assertEqual(result.returncode == 0, ok, result.stderr)
                return result.stdout.strip()

            run('git', 'init', '-q')
            run('git', 'config', 'user.name', 'Fixture')
            run('git', 'config', 'user.email', 'fixture@example.invalid')
            run('sh', 'dev-tools/install-hooks.sh')
            readme = repo / 'README.md'
            readme.write_text('当前开发版本为 `0.9.3`。', encoding='utf-8')
            run('git', 'add', 'README.md')
            readme.write_text('当前开发版本为 `0.9.4`。', encoding='utf-8')
            run('git', 'commit', '-m', 'bad', ok=False)
            run('git', 'commit', '-m', '[0.9.3] docs: 初始版本')
            run('git', 'commit', '-am', '[0.9.4] docs: 更新版本')
            check = ('python3', 'dev-tools/commits.py', '--range', '0' * 40, 'HEAD')
            run(*check)
            run('git', 'commit', '--no-verify', '--allow-empty', '-m', 'bad')
            run('git', 'commit', '--allow-empty', '-m', '[0.9.4] docs: 更新说明')
            run(*check, ok=False)
            run('git', 'update-ref', 'refs/remotes/origin/dev', 'HEAD~1')
            run(*check)
