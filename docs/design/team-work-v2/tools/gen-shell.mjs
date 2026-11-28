// Renders the app's real sidebar into shell.js so the reference images use the
// same markup and glyphs as the product instead of a redrawn approximation.
//
//   node docs/design/team-work-v2/tools/gen-shell.mjs
//
// PetArt.vue is compiled with @vue/compiler-sfc and rendered through
// vue/server-renderer, so the pet keeps its exact shapes and colours. Icons come
// from lucide-vue-next, the same set App.vue imports.
import { readFileSync, writeFileSync, mkdirSync, rmSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { renderToString } from 'vue/server-renderer';
import { createSSRApp, h } from 'vue';
import { parse, compileTemplate } from '@vue/compiler-sfc';
import * as Lucide from 'lucide-vue-next';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../../..');
const outDir = resolve(here, '..');
const tmp = resolve(here, '.tmp');
mkdirSync(tmp, { recursive: true });

// --- PetArt.vue -> SSR render ---
// The template alone is compiled (no script), so Node never has to parse the
// component's TypeScript. `shapes` is pulled out of the script block as a plain
// object literal and handed to the component through setup().
const sfcPath = resolve(root, 'src/components/PetArt.vue');
const source = readFileSync(sfcPath, 'utf8');
const { descriptor } = parse(source, { filename: 'PetArt.vue' });
const shapesMatch = source.match(/const shapes[^=]*=\s*(\{[\s\S]*?\n\};)/);
if (!shapesMatch) throw new Error('PetArt.vue: shapes literal not found');
const template = compileTemplate({
  id: 'petart',
  filename: 'PetArt.vue',
  source: descriptor.template.content,
  ssr: true,
  bindingMetadata: { variant: 'props', shapes: 'setup-const' },
});
if (template.errors.length) throw new Error(String(template.errors[0]));
const modulePath = resolve(tmp, 'PetArt.generated.mjs');
writeFileSync(
  modulePath,
  `${template.code}\nconst shapes = ${shapesMatch[1]}\n` +
    'export const PetArt = { props: [\'variant\'], setup() { return { shapes }; }, ssrRender };\n',
);
const petModule = await import(pathToFileURL(modulePath).href);
const PetArt = petModule.PetArt;
const petHtml = await renderToString(createSSRApp({ render: () => h(PetArt, { variant: 'xixi' }) }));

// --- lucide icons -> SVG strings ---
const icon = async (name, size = 20) =>
  (
    await renderToString(
      createSSRApp({
        render: () => h(Lucide[name], { size, 'stroke-width': 1.8, 'aria-hidden': 'true' }),
      }),
    )
  ).trim();

// Sidebar entries as App.vue builds them for a default profile: campus plugins
// first, then 工作台, then the remaining plugins with a sidebar entry.
const MAIN = [
  { id: 'home', title: '主页', icon: 'Home' },
  { id: 'agent', title: 'Agent', icon: 'Bot' },
  { id: 'community', title: '社区广场', icon: 'MessagesSquare' },
  { id: 'cn.xjtu.campus', title: '畅行校园', icon: 'Route' },
  { id: 'cn.xjtu.campus-reservations', title: '预约中心', icon: 'CalendarCheck' },
  { id: 'cn.xjtu.campus-profile', title: '个人画像', icon: 'UserRound' },
  { id: 'workbench', title: '工作台', icon: 'Briefcase' },
  { id: 'cn.xjtu.timetable', title: '课程表', icon: 'CalendarDays' },
  { id: 'cn.xjtu.team-work', title: 'Team Work', icon: 'FlaskConical' },
  { id: 'cn.xjtu.home-theme', title: '主页主题', icon: 'Palette' },
  { id: 'cn.xjtu.agent-settings', title: 'Agent 设置', icon: 'Settings2' },
  { id: 'cn.xjtu.library', title: '资料库', icon: 'Library' },
  { id: 'cn.xjtu.http-panel', title: '接口调试', icon: 'Terminal' },
];
const FOOTER = [
  { id: 'market', title: '插件中心', icon: 'LayoutGrid' },
  { id: 'settings', title: '应用设置', icon: 'Settings' },
];

const item = async (entry) => `
          <button class="desktop-nav-item" data-nav-id="${entry.id}" title="${entry.title}" aria-label="${entry.title}">
            ${await icon(entry.icon)}<span>${entry.title}</span>
          </button>`;
// Divider after the last primary entry (工作台); plugin pages sit below it.
const DIVIDER_AFTER = 'workbench';
const mainParts = [];
for (const entry of MAIN) {
  mainParts.push(await item(entry));
  if (entry.id === DIVIDER_AFTER) {
    mainParts.push('\n          <div class="nav-divider" role="separator" aria-hidden="true"></div>');
  }
}
const mainHtml = mainParts.join('');
const footerHtml = (await Promise.all(FOOTER.map((entry) => item(entry)))).join('');

// Glyphs used inside the page body; <i data-icon="Plus" data-size="14"> is swapped
// for the rendered SVG at load time.
const CONTENT_ICONS = [
  'Plus', 'Download', 'Upload', 'Search', 'Pencil', 'ChevronUp', 'ChevronDown', 'ChevronRight',
  'Image', 'FileDown', 'MoreHorizontal', 'Check', 'RotateCcw', 'Trash2', 'Bold', 'Italic',
  'Underline', 'Heading2', 'List', 'ListOrdered', 'Quote', 'Table', 'Sigma', 'Code', 'ArrowUpDown',
  'FolderOpen', 'Users',
];
const contentIcons = {};
for (const name of CONTENT_ICONS) {
  if (!Lucide[name]) throw new Error(`lucide icon missing: ${name}`);
  contentIcons[name] = await icon(name, 24);
}

const shell = `/* Generated by tools/gen-shell.mjs — do not edit by hand.
   Sidebar markup, icons and the pet illustration are rendered from
   src/components/PetArt.vue and lucide-vue-next, the same sources the app uses. */
const TW_PET = ${JSON.stringify(petHtml)};
const TW_ICONS = ${JSON.stringify(contentIcons)};

function twIcons() {
  for (const slot of document.querySelectorAll('i[data-icon]')) {
    const svg = TW_ICONS[slot.dataset.icon];
    if (!svg) continue;
    const size = slot.dataset.size || '14';
    const holder = document.createElement('span');
    holder.innerHTML = svg;
    const el = holder.firstElementChild;
    el.setAttribute('width', size);
    el.setAttribute('height', size);
    slot.replaceWith(el);
  }
}

function twShell(activeId) {
  return \`<aside class="desktop-sidebar" aria-label="侧栏">
      <div class="sidebar-top-space" aria-hidden="true"></div>
      <button class="sidebar-pet is-idle" type="button" title="点一下，检查校园网络" aria-label="校园网络，点击检查">
        <span class="pet-slot">\${TW_PET}<span class="pet-think" aria-hidden="true"><i></i><i></i><i></i></span></span>
      </button>
      <nav class="desktop-navigation" aria-label="主导航">
        <span class="nav-indicator" aria-hidden="true"></span>
        <div class="nav-section">${mainHtml}
        </div>
        <div class="nav-spacer"></div>
        <div class="nav-section">${footerHtml}
        </div>
      </nav>
      <div class="sidebar-footer">
        <button class="desktop-identity" title="林清 2022111234" aria-label="林清，个人页面">
          <span class="ui-avatar" style="--avatar-size:32px">林</span>
          <span class="desktop-identity-text"><strong>林清</strong><small>2022111234</small></span>
        </button>
      </div>
    </aside>\`;
}

// Swap the placeholder for the real sidebar, then place the highlight over the
// selected row the way App.vue positions it.
function twMount(activeId = 'cn.xjtu.team-work') {
  const host = document.querySelector('[data-shell]');
  if (!host) return;
  host.outerHTML = twShell(activeId);
  const current = document.querySelector(\`.desktop-nav-item[data-nav-id="\${activeId}"]\`);
  current?.classList.add('selected');
  current?.setAttribute('aria-current', 'page');
  const nav = document.querySelector('.desktop-navigation');
  const indicator = nav?.querySelector('.nav-indicator');
  const selected = nav?.querySelector('.desktop-nav-item.selected');
  if (!nav || !indicator || !selected) return;
  const navBox = nav.getBoundingClientRect();
  const box = selected.getBoundingClientRect();
  indicator.style.transform = \`translateY(\${box.top - navBox.top + nav.scrollTop}px)\`;
  indicator.style.height = \`\${box.height}px\`;
  indicator.style.opacity = '1';
}
window.twMount = twMount;
document.addEventListener('DOMContentLoaded', () => {
  twIcons();
  twMount(document.body.dataset.nav);
});
`;

writeFileSync(resolve(outDir, 'shell.js'), shell);
rmSync(tmp, { recursive: true, force: true });
console.log('wrote shell.js');
