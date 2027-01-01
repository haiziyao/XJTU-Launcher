import unittest
from scope import classify, scope


class ScopeTests(unittest.TestCase):
    def test_scopes(self):
        docs = ['README.md', 'docs/releases/v1.md', 'dev-docs/handoff.md']
        self.assertEqual(classify(docs), 'docs')
        self.assertEqual(classify(docs + ['dev-tools/build.sh']), 'tooling')
        for path in ('dev-tools/release.json', 'dev-tools/unknown.py', 'src/a.ts',
                     'website/index.html', 'package.json', 'resources/README.md'):
            self.assertEqual(classify(docs + ['dev-tools/build.sh', path]), 'app')

    def test_no_baseline(self):
        self.assertEqual(scope('0' * 40, 'HEAD'), 'app')
