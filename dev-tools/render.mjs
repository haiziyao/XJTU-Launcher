import { readFileSync, writeFileSync } from 'node:fs'
import { marked } from 'marked'

const file = name => new URL(name, import.meta.url)
const html = marked.parse(readFileSync(file('README.md'), 'utf8'))
writeFileSync(file('README.html'), `<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>XJTU Launcher 桌面端开发者手册</title>
<style>
body{font:16px/1.8 system-ui,sans-serif;max-width:52rem;margin:auto;padding:2rem;color:#1f2937}
h1,h2{line-height:1.35}h2{margin-top:2em}a{color:#1454a2}pre,code,th{background:#f1f5f9}code{overflow-wrap:anywhere}
pre{padding:1rem;overflow:auto}table{border-collapse:collapse}td,th{border:1px solid #cbd5e1;padding:.6rem;text-align:left}
@media print{h2{break-after:avoid}pre,tr{break-inside:avoid}}
</style><body>${html}</body></html>\n`)
