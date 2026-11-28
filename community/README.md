# 社区广场内容源

这里是社区广场内容包的**源文件**，构建后生成 `community/pack.json` 编进应用。格式、字段约束与内容治理规则见 [社区广场 v1 规划](../docs/design/community-v1/README.md) 第 4、5、8 节。

## 现状

**当前没有任何条目。** 首批社团、课程攻略、校园生活、生涯分享内容必须由用户提供来源与授权方式后再写入，不生成示例条目、不拿示例数据发版。资源站点使用独立目录 [`resources/community/sites.json`](../resources/community/sites.json)，不在本内容包里。

## 目录

```text
community/
├─ sections.json              # 内容包头 + 五个固定板块
├─ items/<板块>/<slug>.json    # 单条内容的元数据
├─ items/<板块>/<slug>.md      # 正文（Markdown）；kind=article 必填
├─ assets/<板块>/<slug>/       # 这条内容自己的图片
└─ pack.json                  # 构建产物，提交到仓库
```

板块固定为 `clubs` / `courses` / `life` / `food` / `career` / `links`，顺序与 `sections.json` 一致，不能自行新增（`food` 是 2026-11-29 按产品决定随版本加入的）。`slug` 只允许小写字母、数字和 `-`，首字符是字母或数字，最长 64 字符；同一条内容的 id 是 `<板块>/<slug>`，一旦发布就不能复用给别的内容。

## 写一条内容

`items/courses/comp45010502.json`：

```json
{
  "title": "计算机网络原理",
  "summary": "课程号、先修关系、考核形式与学习建议。",
  "tags": ["专业必修", "网络"],
  "kind": "article",
  "course": { "code": "COMP45010502", "name": "计算机网络原理", "credits": 3 },
  "source": {
    "name": "课程攻略作者",
    "url": "https://example.xjtu.edu.cn/",
    "permission": "authorized"
  },
  "updatedAt": "2026-10-20",
  "pinned": false
}
```

`items/courses/comp45010502.md`：

```markdown
## 怎么学

正文使用 Markdown。
```

图片放在 `assets/courses/comp45010502/`，元数据里写相对文件名：`"cover": "cover.webp"`。正文里的相对图片 `![](diagram.webp)` 也会在构建时内嵌；正文**只能**用本条目图片目录里的图片，不能引用远程图片。

`source.permission` 四选一：`original`（本项目自己写）、`authorized`（已获作者或社团明确授权）、`official-public`（官方公开页面，已注明出处）、`link-only`（只引用外部链接，不复述正文）。

阶段说明：板块页、详情页尚未实现，内容包当前只由构建脚本和 Rust 校验使用；在界面接入前，这里的内容不会出现在应用里。

## 构建

```bash
node scripts/build-community.mjs          # 校验并生成 community/pack.json
node scripts/build-community.mjs --check  # 只校验，不写文件
```

校验失败会列出全部问题并以非零状态退出。`npm run build` 已接入，坏内容会让构建失败，不会带着坏包发版。

每次改内容时：

1. 先核对来源与授权方式；
2. 限量：整个包的非图片内容 ≤ 10 MB，单条 ≤ 2 MB，单张图片 ≤ 300 KiB、单条 ≤ 8 张；
3. 改完把 `sections.json` 的 `revision` 加一，并更新 `updatedAt`；
4. 生成 `pack.json` 后和源文件一起提交，生成包的变化单独 review。
