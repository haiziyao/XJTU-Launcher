import type { Component } from 'vue';
import {
  BookOpen,
  Compass,
  Link2,
  MapPin,
  MessageSquareText,
  Users,
  UtensilsCrossed,
} from 'lucide-vue-next';
import type {
  AgentSearchReason,
  CommunityAuthStatus,
  PackItem,
  ResourceCatalog,
  ResourceSite,
} from '../../types';

export type CommunitySectionId =
  | 'clubs'
  | 'courses'
  | 'life'
  | 'food'
  | 'career'
  | 'links'
  | 'posts';

export interface CommunitySection {
  id: CommunitySectionId;
  title: string;
  description: string;
  keywords: string[];
  icon: Component;
  /** Decorative accent used by the card media block. */
  accent: string;
  /** Soft tint layered under the accent. */
  accentSoft: string;
}

export const COMMUNITY_SECTIONS: CommunitySection[] = [
  {
    id: 'posts',
    title: '帖子中心',
    description: '西交论坛的经验帖与讨论，摘要与全文链接',
    keywords: ['帖子', '论坛', '讨论', '经验', 'xjtu.app', '社区', '学长学姐'],
    icon: MessageSquareText,
    accent: '#0f766e',
    accentSoft: '#d5f1ee',
  },
  {
    id: 'links',
    title: '资源站点',
    description: '校园服务与常用网站入口',
    keywords: [
      '资源',
      '站点',
      '网站',
      '网址',
      '导航',
      '官网',
      '图书馆',
      '教务处',
      '教务系统',
      '思源学堂',
      '一卡通',
      'WebVPN',
      '外部链接',
    ],
    icon: Link2,
    accent: '#566176',
    accentSoft: '#e4e8ef',
  },
  {
    id: 'clubs',
    title: '社团',
    description: '社团介绍、活动与招新信息',
    keywords: ['社团', '招新', '活动', '兴趣', '学生组织', '公众号'],
    icon: Users,
    accent: '#3b6fd8',
    accentSoft: '#dfe9fb',
  },
  {
    id: 'courses',
    title: '课程攻略',
    description: '课程号、学习建议与选课经验',
    keywords: ['课程', '课程号', '选课', '学习建议', '先修', '考核'],
    icon: BookOpen,
    accent: '#6a5ac9',
    accentSoft: '#e8e3fb',
  },
  {
    id: 'life',
    title: '校园生活',
    description: '吃住行、校园设施与办事指南',
    keywords: ['校园生活', '食堂', '宿舍', '校医院', '快递', '场馆', '办事', '吃住行'],
    icon: MapPin,
    accent: '#2c8653',
    accentSoft: '#ddf1e6',
  },
  {
    id: 'food',
    title: '吃货天堂',
    description: '食堂档口、周边美食与探店推荐',
    keywords: ['吃货', '美食', '食堂', '餐厅', '档口', '外卖', '探店', '夜宵', '小吃', '吃'],
    icon: UtensilsCrossed,
    accent: '#c2410c',
    accentSoft: '#fbe4d5',
  },
  {
    id: 'career',
    title: '生涯分享',
    description: '升学、就业、竞赛与成长经验',
    keywords: ['生涯', '升学', '就业', '保研', '考研', '出国', '实习', '竞赛', '科研'],
    icon: Compass,
    accent: '#a8641c',
    accentSoft: '#f8e8d5',
  },
];

/** 尚未接入真实内容的板块：卡片置灰，不可进入。 */
const UNAVAILABLE_SECTION_IDS = new Set<string>(['clubs', 'courses', 'life', 'food', 'career']);

export function sectionAvailable(id: string): boolean {
  return !UNAVAILABLE_SECTION_IDS.has(id);
}

/** Local-only order of the sections the user starred. */
export const COMMUNITY_FAVORITES_KEY = 'community.favorites:local';

/** Local-only preference: whether the post center uses semantic search. */
export const COMMUNITY_POST_SEMANTIC_KEY = 'community.post-semantic:local';

const SECTION_IDS = new Set<string>(COMMUNITY_SECTIONS.map((section) => section.id));

/** Drops unknown, repeated or non-string ids from a stored favorites value. */
export function parseFavoriteIds(value: string | null): CommunitySectionId[] {
  if (!value) return [];
  let parsed: unknown;
  try {
    parsed = JSON.parse(value);
  } catch {
    return [];
  }
  if (!Array.isArray(parsed)) return [];
  const ids: CommunitySectionId[] = [];
  for (const item of parsed) {
    if (typeof item !== 'string' || !SECTION_IDS.has(item)) continue;
    if (!ids.includes(item as CommunitySectionId)) ids.push(item as CommunitySectionId);
  }
  return ids;
}

export function toggleFavoriteId(
  ids: readonly CommunitySectionId[],
  id: CommunitySectionId,
): CommunitySectionId[] {
  return ids.includes(id) ? ids.filter((value) => value !== id) : [...ids, id];
}

/** Tabs shown on the resource page: 推荐 first, then the catalog's categories. */
export function resourceTabs(catalog: ResourceCatalog | null): { id: string; title: string }[] {
  const recommended = { id: 'recommended', title: '推荐' };
  if (!catalog) return [recommended];
  return [recommended, ...catalog.categories.map(({ id, title }) => ({ id, title }))];
}

export function sitesForTab(catalog: ResourceCatalog | null, tab: string): ResourceSite[] {
  if (!catalog) return [];
  return catalog.sites.filter((site) =>
    tab === 'recommended' ? site.featured : site.categories.includes(tab),
  );
}

/**
 * Local navigation search: every whitespace-separated token must occur in the
 * section title, description or keywords. Matching ignores case, and the
 * compacted text also lets "课程 号" find "课程号".
 */
export function searchSections(query: string): CommunitySection[] {
  const trimmed = query.trim();
  if (!trimmed) return [];
  const tokens = trimmed.toLowerCase().split(/\s+/).filter(Boolean);
  return COMMUNITY_SECTIONS.filter((section) => {
    const text = [section.title, section.description, ...section.keywords].join(' ').toLowerCase();
    const compact = text.replace(/\s+/g, '');
    return tokens.every((token) => text.includes(token) || compact.includes(token));
  });
}

/**
 * Item search across one section, case-insensitive and whitespace-tolerant.
 * Course-code matches rank first (exact, then prefix), then everything else.
 * `validUntil` / `updatedAt` are assumed to be already validated strings.
 */
export function searchItems(items: readonly PackItem[], query: string): PackItem[] {
  const trimmed = query.trim().toLowerCase();
  if (!trimmed) return [...items];
  const tokens = trimmed.split(/\s+/).filter(Boolean);
  const matched = items.filter((item) => {
    const course = item.course ? `${item.course.code} ${item.course.name}` : '';
    const text =
      `${item.title} ${item.summary} ${item.tags.join(' ')} ${course} ${item.body ?? ''}`.toLowerCase();
    const compact = text.replace(/\s+/g, '');
    return tokens.every((token) => text.includes(token) || compact.includes(token));
  });
  if (!matched.length) return [];
  return matched.sort((a, b) => {
    const codeA = a.course?.code ?? '';
    const codeB = b.course?.code ?? '';
    let rankA = 0;
    let rankB = 0;
    if (codeA && codeA.toLowerCase() === trimmed) rankA = 3;
    else if (codeA && codeA.toLowerCase().startsWith(trimmed)) rankA = 2;
    if (codeB && codeB.toLowerCase() === trimmed) rankB = 3;
    else if (codeB && codeB.toLowerCase().startsWith(trimmed)) rankB = 2;
    if (rankA !== rankB) return rankB - rankA;
    return 0;
  });
}

/** Sort key for the default listing: pinned first, then updatedAt descending. */
export function sortItems(items: readonly PackItem[]): PackItem[] {
  return [...items].sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
    return b.updatedAt.localeCompare(a.updatedAt);
  });
}

/**
 * An `updatedAt` older than 12 months is "may be stale"; a `validUntil` in the
 * past is "expired". Both are hints only and never hide the item.
 */
export function staleness(item: PackItem, today = new Date()): 'fresh' | 'stale' | 'expired' {
  if (item.validUntil) {
    const until = parseDate(item.validUntil);
    if (until && until < today) return 'expired';
  }
  const updated = parseDate(item.updatedAt);
  const yearAgo = new Date(today);
  yearAgo.setFullYear(yearAgo.getFullYear() - 1);
  if (updated && updated < yearAgo) return 'stale';
  return 'fresh';
}

function parseDate(value: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const date = new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]));
  return Number.isNaN(date.getTime()) ? null : date;
}

/**
 * Which notice the signed-out gate shows. A pending privacy consent outranks
 * the prebuilt-account hint because it is the action the user must take next.
 */
export function loginGateNotice(
  auth: Pick<CommunityAuthStatus, 'loggedIn' | 'seeded' | 'needsPrivacyConsent'> | null | undefined,
): 'privacy' | 'seeded' | null {
  if (!auth || auth.loggedIn) return null;
  if (auth.needsPrivacyConsent) return 'privacy';
  if (auth.seeded) return 'seeded';
  return null;
}

export const AGENT_REASON_TEXT: Record<AgentSearchReason, string> = {
  ready: '',
  'plugin-disabled': 'Agent 未启用',
  disabled: '未开启搜索服务 Agent',
  'no-model': '未配置模型服务',
  unreachable: 'Agent 服务不可用',
};
