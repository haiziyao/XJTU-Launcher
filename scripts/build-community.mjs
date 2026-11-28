#!/usr/bin/env node
// Builds community/pack.json from the sources under community/.
//
// The rules here mirror the ones the Rust side re-checks at runtime
// (`src-tauri/src/features/community_pack.rs`): a pack that fails either side is
// never shipped. Keep the two in step when the format changes.
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
// `COMMUNITY_SOURCE` lets the smoke test build a throwaway tree.
const SOURCE = process.env.COMMUNITY_SOURCE
  ? resolve(process.env.COMMUNITY_SOURCE)
  : join(ROOT, 'community');
const OUTPUT = join(SOURCE, 'pack.json');

const SCHEMA_VERSION = 1;
const SECTION_IDS = ['clubs', 'courses', 'life', 'food', 'career', 'links'];
const SECTION_ICONS = ['users', 'book-open', 'map-pin', 'utensils-crossed', 'compass', 'link'];
const KINDS = new Set(['article', 'link']);
const PERMISSIONS = new Set(['original', 'authorized', 'official-public', 'link-only']);

const MAX_ITEMS = 500;
const MAX_NON_IMAGE_BYTES = 10 * 1024 * 1024;
const MAX_ITEM_BYTES = 2 * 1024 * 1024;
const MAX_BODY_CHARS = 40_000;
const MAX_COVER_BYTES = 300 * 1024;
const MAX_IMAGES_PER_ITEM = 8;

const IMAGE_MIME = new Map([
  ['.png', 'image/png'],
  ['.jpg', 'image/jpeg'],
  ['.jpeg', 'image/jpeg'],
  ['.webp', 'image/webp'],
  ['.avif', 'image/avif'],
  ['.gif', 'image/gif'],
]);

const errors = [];
const warnings = [];

function fail(message) {
  errors.push(message);
}

function warn(message) {
  warnings.push(message);
}

function chars(value) {
  return [...value].length;
}

function isText(value, min, max) {
  return typeof value === 'string' && chars(value) >= min && chars(value) <= max;
}

function isDate(value) {
  return (
    typeof value === 'string' &&
    /^\d{4}-\d{2}-\d{2}$/.test(value) &&
    !Number.isNaN(Date.parse(`${value}T00:00:00Z`))
  );
}

function isHttpUrl(value) {
  if (typeof value !== 'string') return false;
  let url;
  try {
    url = new URL(value);
  } catch {
    return false;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return false;
  if (!url.hostname) return false;
  return !url.username && !url.password;
}

/** Rejects paths that are absolute or climb out of the folder they belong to. */
function isSafeRelative(value) {
  if (typeof value !== 'string' || value.length === 0) return false;
  if (value.startsWith('/') || value.startsWith('\\') || /^[a-zA-Z]:/.test(value)) return false;
  return value.split(/[\\/]/).every((part) => part !== '..' && part !== '');
}

function readJson(path) {
  const text = readFileSync(path, 'utf8');
  try {
    return JSON.parse(text);
  } catch (error) {
    fail(`${path}: JSON 无效（${error.message}）`);
    return null;
  }
}

function imageMime(path) {
  return IMAGE_MIME.get(extname(path).toLowerCase());
}

/** Reads an image and turns it into a data URI; size limits apply per image. */
function inlineImage(path, label) {
  const mime = imageMime(path);
  if (!mime) return null;
  if (!existsSync(path)) {
    fail(`${label}: 图片不存在`);
    return null;
  }
  const bytes = statSync(path).size;
  if (bytes > MAX_COVER_BYTES) {
    warn(`${label}: 图片 ${Math.round(bytes / 1024)} KiB，建议压到 300 KiB 以内`);
  }
  return `data:${mime};base64,${readFileSync(path).toString('base64')}`;
}

/** Inlines relative Markdown images; remote or absolute sources are rejected. */
function rewriteBodyImages(body, assetsDir, label) {
  let count = 0;
  return body.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g, (whole, alt, target) => {
    if (/^(data|https?):/i.test(target)) {
      if (/^data:image\/(png|jpeg|webp|avif|gif);base64,/i.test(target)) {
        count += 1;
        return whole;
      }
      fail(`${label}: 正文图片只允许 data:image 内嵌或本条目图片（${alt || '无描述'}）`);
      return whole;
    }
    if (!isSafeRelative(target)) {
      fail(`${label}: 正文图片路径无效（${target}）`);
      return whole;
    }
    const inlined = inlineImage(join(assetsDir, target), `${label} 正文图片 ${target}`);
    if (!inlined) return whole;
    count += 1;
    return `![${alt}](${inlined})`;
  });
}

function checkBody(body, label) {
  if (!isText(body, 1, MAX_BODY_CHARS)) {
    fail(`${label}: 正文应为 1–${MAX_BODY_CHARS} 字`);
    return;
  }
  if (/<\/?[a-z][^>]*>/i.test(body)) {
    fail(`${label}: 正文不允许 HTML 标签`);
  }
  if (/javascript:/i.test(body)) {
    fail(`${label}: 正文不允许 javascript: 链接`);
  }
  if (/!\S*\[[^\]]*\]\(\s*https?:/i.test(body)) {
    fail(`${label}: 正文不允许远程图片`);
  }
}

function checkLinks(links, label) {
  if (links === undefined) return [];
  if (!Array.isArray(links)) {
    fail(`${label}: links 应为数组`);
    return [];
  }
  if (links.length > 12) {
    fail(`${label}: links 不能超过 12 条`);
  }
  const result = [];
  links.forEach((link, index) => {
    const where = `${label} links[${index}]`;
    if (!link || typeof link !== 'object') {
      fail(`${where}: 应为对象`);
      return;
    }
    if (!isText(link.title, 1, 60)) fail(`${where}: title 应为 1–60 字`);
    if (!isHttpUrl(link.url)) fail(`${where}: url 只允许不含账号密码的 HTTP / HTTPS 地址`);
    if (link.description !== undefined && !isText(link.description, 1, 200)) {
      fail(`${where}: description 不能超过 200 字`);
    }
    result.push({
      title: link.title,
      url: link.url,
      ...(link.description === undefined ? {} : { description: link.description }),
    });
  });
  return result;
}

function checkFacts(facts, label) {
  if (facts === undefined) return [];
  if (!Array.isArray(facts)) {
    fail(`${label}: facts 应为数组`);
    return [];
  }
  if (facts.length > 8) {
    fail(`${label}: facts 不能超过 8 组`);
  }
  const result = [];
  facts.forEach((fact, index) => {
    const where = `${label} facts[${index}]`;
    if (!fact || typeof fact !== 'object') {
      fail(`${where}: 应为对象`);
      return;
    }
    if (!isText(fact.label, 1, 12)) fail(`${where}: label 应为 1–12 字`);
    if (!isText(fact.value, 1, 60)) fail(`${where}: value 应为 1–60 字`);
    result.push({ label: fact.label, value: fact.value });
  });
  return result;
}

function checkSource(source, label) {
  if (!source || typeof source !== 'object') {
    fail(`${label}: 缺少 source（来源与授权方式）`);
    return null;
  }
  if (!isText(source.name, 1, 80)) fail(`${label}: source.name 应为 1–80 字`);
  if (!isHttpUrl(source.url)) fail(`${label}: source.url 只允许不含账号密码的 HTTP / HTTPS 地址`);
  if (!PERMISSIONS.has(source.permission)) {
    fail(`${label}: source.permission 只能是 ${[...PERMISSIONS].join(' / ')}`);
  }
  return { name: source.name, url: source.url, permission: source.permission };
}

function checkCourse(course, section, label) {
  if (course === undefined) return undefined;
  if (section !== 'courses') {
    fail(`${label}: 只有课程攻略板块可以写 course`);
    return undefined;
  }
  if (typeof course !== 'object' || course === null) {
    fail(`${label}: course 应为对象`);
    return undefined;
  }
  if (typeof course.code !== 'string' || !/^[A-Za-z0-9-]{4,24}$/.test(course.code)) {
    fail(`${label}: course.code 应为 4–24 位字母、数字或 -`);
  }
  if (!isText(course.name, 1, 80)) fail(`${label}: course.name 应为 1–80 字`);
  if (
    course.credits !== undefined &&
    !(typeof course.credits === 'number' && course.credits >= 0 && course.credits <= 20)
  ) {
    fail(`${label}: course.credits 应在 0–20 之间`);
  }
  if (course.semester !== undefined && !isText(course.semester, 1, 40)) {
    fail(`${label}: course.semester 不能超过 40 字`);
  }
  return {
    code: course.code,
    name: course.name,
    ...(course.credits === undefined ? {} : { credits: course.credits }),
    ...(course.semester === undefined ? {} : { semester: course.semester }),
  };
}

const DATA_URI = /data:[a-z/+.-]+;base64,[A-Za-z0-9+/=]+/g;

/** Bytes of an item with embedded images taken out. */
function nonImageBytes(item) {
  const json = JSON.stringify(item);
  const imageBytes = (json.match(DATA_URI) ?? []).reduce((sum, match) => sum + match.length, 0);
  return Buffer.byteLength(json, 'utf8') - imageBytes;
}

function buildItem(section, slug, metaPath) {
  const label = `${section}/${slug}`;
  const errorsBefore = errors.length;
  const meta = readJson(metaPath);
  if (!meta) return null;

  if (!isText(meta.title, 1, 60)) fail(`${label}: title 应为 1–60 字`);
  if (!isText(meta.summary, 1, 200)) fail(`${label}: summary 应为 1–200 字`);
  if (meta.tags !== undefined) {
    if (!Array.isArray(meta.tags) || meta.tags.length > 8) {
      fail(`${label}: tags 最多 8 个`);
    } else if (meta.tags.some((tag) => !isText(tag, 1, 16))) {
      fail(`${label}: 每个 tag 应为 1–16 字`);
    }
  }
  const kind = meta.kind ?? 'article';
  if (!KINDS.has(kind)) fail(`${label}: kind 只能是 article 或 link`);
  if (!isDate(meta.updatedAt)) fail(`${label}: updatedAt 应为 YYYY-MM-DD`);
  if (meta.publishedAt !== undefined && !isDate(meta.publishedAt)) {
    fail(`${label}: publishedAt 应为 YYYY-MM-DD`);
  }
  if (meta.validUntil !== undefined && !isDate(meta.validUntil)) {
    fail(`${label}: validUntil 应为 YYYY-MM-DD`);
  }
  if (meta.pinned !== undefined && typeof meta.pinned !== 'boolean') {
    fail(`${label}: pinned 应为布尔值`);
  }

  const assetsDir = join(SOURCE, 'assets', section, slug);
  let cover;
  if (meta.cover !== undefined) {
    if (!isSafeRelative(meta.cover)) {
      fail(`${label}: cover 路径无效`);
    } else {
      cover = inlineImage(join(assetsDir, meta.cover), `${label} cover`) ?? undefined;
      if (!cover) fail(`${label}: cover 只支持 PNG / JPEG / WebP / AVIF / GIF`);
    }
  }
  if (meta.coverCredit !== undefined && !isText(meta.coverCredit, 1, 120)) {
    fail(`${label}: coverCredit 不能超过 120 字`);
  }

  const links = checkLinks(meta.links, label);
  const facts = checkFacts(meta.facts, label);
  const source = checkSource(meta.source, label);
  const course = checkCourse(meta.course, section, label);

  const bodyPath = join(SOURCE, 'items', section, `${slug}.md`);
  let body;
  if (existsSync(bodyPath)) {
    body = readFileSync(bodyPath, 'utf8').trim();
    checkBody(body, `${label} 正文`);
    body = rewriteBodyImages(body, assetsDir, `${label} 正文`);
    const images = (body.match(/data:image\//g) ?? []).length;
    if (images > MAX_IMAGES_PER_ITEM) {
      warn(`${label}: 正文图片 ${images} 张，建议不超过 ${MAX_IMAGES_PER_ITEM} 张`);
    }
  }

  if (kind === 'article' && !body) {
    fail(`${label}: kind=article 必须有 ${slug}.md 正文`);
  }
  if (kind === 'link' && links.length === 0) {
    fail(`${label}: kind=link 至少要有 1 条 links`);
  }

  if (errors.length > errorsBefore) return null;

  return {
    id: label,
    section,
    kind,
    title: meta.title,
    summary: meta.summary,
    ...(meta.tags === undefined ? {} : { tags: meta.tags }),
    ...(cover === undefined ? {} : { cover }),
    ...(meta.coverCredit === undefined ? {} : { coverCredit: meta.coverCredit }),
    ...(facts.length === 0 ? {} : { facts }),
    ...(links.length === 0 ? {} : { links }),
    ...(course === undefined ? {} : { course }),
    source,
    ...(meta.publishedAt === undefined ? {} : { publishedAt: meta.publishedAt }),
    updatedAt: meta.updatedAt,
    ...(meta.validUntil === undefined ? {} : { validUntil: meta.validUntil }),
    pinned: meta.pinned ?? false,
    ...(body === undefined ? {} : { body }),
  };
}

function build() {
  const sectionsPath = join(SOURCE, 'sections.json');
  const head = readJson(sectionsPath);
  if (!head) return null;

  if (head.schemaVersion !== SCHEMA_VERSION) {
    fail(`sections.json: schemaVersion 应为 ${SCHEMA_VERSION}`);
  }
  if (!Number.isInteger(head.revision) || head.revision < 1) {
    fail('sections.json: revision 应为不小于 1 的整数');
  }
  if (!isText(head.contentVersion, 1, 32)) {
    fail('sections.json: contentVersion 应为 1–32 字');
  }
  if (!isDate(head.updatedAt)) {
    fail('sections.json: updatedAt 应为 YYYY-MM-DD');
  }
  if (!Array.isArray(head.sections) || head.sections.length !== SECTION_IDS.length) {
    fail(`sections.json: sections 必须正好是 ${SECTION_IDS.length} 个板块`);
    return null;
  }
  head.sections.forEach((section, index) => {
    const expected = SECTION_IDS[index];
    const where = `sections.json: sections[${index}]`;
    if (!section || typeof section !== 'object') {
      fail(`${where} 应为对象`);
      return;
    }
    if (section.id !== expected) {
      fail(`${where}: id 应为 ${expected}，顺序固定`);
    }
    if (!isText(section.name, 1, 20)) fail(`${where}: name 应为 1–20 字`);
    if (!isText(section.description, 1, 40)) fail(`${where}: description 应为 1–40 字`);
    if (!SECTION_ICONS.includes(section.icon)) {
      fail(`${where}: icon 只能是 ${SECTION_ICONS.join(' / ')}`);
    }
  });
  if (errors.length > 0) return null;

  const items = [];
  for (const section of SECTION_IDS) {
    const dir = join(SOURCE, 'items', section);
    if (!existsSync(dir)) continue;
    const files = readdirSync(dir)
      .filter((name) => name.endsWith('.json'))
      .sort();
    for (const file of files) {
      const slug = file.slice(0, -'.json'.length);
      if (!/^[a-z0-9][a-z0-9-]{0,63}$/.test(slug)) {
        fail(`items/${section}/${file}: 文件名应是小写字母、数字和 -，最长 64 字符`);
        continue;
      }
      const item = buildItem(section, slug, join(dir, file));
      if (!item) continue;
      const bytes = nonImageBytes(item);
      if (bytes > MAX_ITEM_BYTES) {
        fail(`${item.id}: 非图片内容 ${Math.round(bytes / 1024)} KiB，超过 2 MB`);
      }
      items.push(item);
    }
  }

  if (items.length > MAX_ITEMS) {
    fail(`内容条目 ${items.length} 条，超过 ${MAX_ITEMS} 条`);
  }
  const ids = new Set();
  for (const item of items) {
    if (ids.has(item.id)) fail(`${item.id}: id 重复`);
    ids.add(item.id);
  }
  const total = items.reduce((sum, item) => sum + nonImageBytes(item), 0);
  if (total > MAX_NON_IMAGE_BYTES) {
    fail(`非图片内容合计 ${(total / 1024 / 1024).toFixed(1)} MB，超过 10 MB`);
  }

  if (errors.length > 0) return null;

  const pack = {
    schemaVersion: SCHEMA_VERSION,
    revision: head.revision,
    contentVersion: head.contentVersion,
    updatedAt: head.updatedAt,
    sections: head.sections.map(({ id, name, description, icon }) => ({
      id,
      name,
      description,
      icon,
    })),
    items,
  };

  const text = `${JSON.stringify(pack, null, 2)}\n`;
  const jsonBytes = Buffer.byteLength(text, 'utf8');
  console.log(
    `社区内容：${items.length} 条，非图片内容 ${(total / 1024).toFixed(1)} KiB，` +
      `含图片 ${(jsonBytes / 1024).toFixed(1)} KiB`,
  );
  return text;
}

if (!existsSync(join(SOURCE, 'sections.json'))) {
  console.error('缺少 community/sections.json');
  process.exit(1);
}

const checkOnly = process.argv.includes('--check');
const generated = build();
if (generated !== null && errors.length === 0) {
  if (checkOnly) {
    const current = existsSync(OUTPUT) ? readFileSync(OUTPUT, 'utf8') : null;
    if (current !== generated) {
      fail('community/pack.json 与源文件不一致，请运行 node scripts/build-community.mjs');
    }
  } else {
    writeFileSync(OUTPUT, generated);
  }
}

for (const warning of warnings) console.warn(`警告: ${warning}`);
for (const error of errors) console.error(`错误: ${error}`);
if (errors.length > 0) {
  console.error(`社区内容校验失败，共 ${errors.length} 个问题`);
  process.exit(1);
}
console.log('社区内容校验通过');
