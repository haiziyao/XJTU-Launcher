import { describe, expect, it } from 'vitest';
import {
  AGENT_REASON_TEXT,
  loginGateNotice,
  parseFavoriteIds,
  resourceTabs,
  searchItems,
  searchSections,
  sitesForTab,
  sortItems,
  staleness,
  toggleFavoriteId,
} from './community';
import type { PackItem, ResourceCatalog } from '../../types';

function item(partial: Partial<PackItem> & { id: string }): PackItem {
  return {
    section: 'courses',
    kind: 'article',
    title: '标题',
    summary: '摘要',
    tags: [],
    facts: [],
    links: [],
    source: { name: '来源', url: 'https://example.xjtu.edu.cn/', permission: 'original' },
    updatedAt: '2026-11-01',
    pinned: false,
    ...partial,
  };
}

describe('community section search', () => {
  it('returns the matching section for an exact name', () => {
    expect(searchSections('课程攻略').map((section) => section.id)).toEqual(['courses']);
    expect(searchSections('资源站点').map((section) => section.id)).toEqual(['links']);
  });

  it('matches keywords inside a section', () => {
    expect(searchSections('食堂').map((section) => section.id)).toEqual(['life', 'food']);
    expect(searchSections('课程号').map((section) => section.id)).toEqual(['courses']);
    expect(searchSections('保研').map((section) => section.id)).toEqual(['career']);
  });

  it('matches multiple tokens with AND semantics and ignores whitespace', () => {
    expect(searchSections('课程 选课').map((section) => section.id)).toEqual(['courses']);
    expect(searchSections('课程 食堂')).toEqual([]);
  });

  it('returns no sections for an unknown query', () => {
    expect(searchSections('不存在的内容')).toEqual([]);
  });

  it('returns no sections for an empty or whitespace query', () => {
    expect(searchSections('')).toEqual([]);
    expect(searchSections('   ')).toEqual([]);
  });
});

describe('community favorites', () => {
  it('drops malformed, unknown and repeated ids from storage', () => {
    expect(parseFavoriteIds(null)).toEqual([]);
    expect(parseFavoriteIds('not json')).toEqual([]);
    expect(parseFavoriteIds('{"clubs":true}')).toEqual([]);
    expect(parseFavoriteIds('["clubs","clubs","nope",3]')).toEqual(['clubs']);
    expect(parseFavoriteIds('["links","clubs"]')).toEqual(['links', 'clubs']);
  });

  it('adds a favorite at the end and removes it without touching the rest', () => {
    expect(toggleFavoriteId(['clubs'], 'links')).toEqual(['clubs', 'links']);
    expect(toggleFavoriteId(['clubs', 'links'], 'clubs')).toEqual(['links']);
  });
});

describe('resource site tabs', () => {
  const catalog: ResourceCatalog = {
    version: 1,
    updatedAt: '2026-11-11',
    categories: [
      { id: 'study', title: '学习' },
      { id: 'life', title: '生活' },
    ],
    sites: [
      {
        id: 'a',
        title: 'A',
        url: 'https://a.xjtu.edu.cn/',
        description: '',
        categories: ['study'],
        tags: [],
        featured: true,
        icon: null,
      },
      {
        id: 'b',
        title: 'B',
        url: 'https://b.xjtu.edu.cn/',
        description: '',
        categories: ['life'],
        tags: [],
        featured: false,
        icon: null,
      },
      {
        id: 'c',
        title: 'C',
        url: 'https://c.xjtu.edu.cn/',
        description: '',
        categories: ['study', 'life'],
        tags: [],
        featured: true,
        icon: null,
      },
    ],
  };

  it('puts 推荐 before the catalog categories', () => {
    expect(resourceTabs(catalog)).toEqual([
      { id: 'recommended', title: '推荐' },
      { id: 'study', title: '学习' },
      { id: 'life', title: '生活' },
    ]);
    expect(resourceTabs(null)).toEqual([{ id: 'recommended', title: '推荐' }]);
  });

  it('shows featured sites on 推荐 and category members elsewhere', () => {
    expect(sitesForTab(catalog, 'recommended').map((site) => site.id)).toEqual(['a', 'c']);
    expect(sitesForTab(catalog, 'study').map((site) => site.id)).toEqual(['a', 'c']);
    expect(sitesForTab(catalog, 'life').map((site) => site.id)).toEqual(['b', 'c']);
    expect(sitesForTab(catalog, 'missing')).toEqual([]);
    expect(sitesForTab(null, 'recommended')).toEqual([]);
  });
});

describe('agent availability copy', () => {
  it('uses the exact unreachable message', () => {
    expect(AGENT_REASON_TEXT.unreachable).toBe('Agent 服务不可用');
  });

  it('leaves ready without a message', () => {
    expect(AGENT_REASON_TEXT.ready).toBe('');
  });
});

describe('searchItems', () => {
  const items = [
    item({
      id: 'a',
      title: '计算机网络原理',
      summary: '学习建议',
      course: { code: 'COMP45010502', name: '计算机网络原理' },
    }),
    item({ id: 'b', title: '操作系统', summary: '考核形式', tags: ['必修', '专业课'] }),
    item({ id: 'c', title: '数据库原理', summary: '先修关系与选课', tags: ['专业课'] }),
  ];

  it('returns all items for an empty query', () => {
    expect(searchItems(items, '').map((i) => i.id)).toEqual(['a', 'b', 'c']);
  });

  it('filters by title keyword', () => {
    expect(searchItems(items, '操作系统').map((i) => i.id)).toEqual(['b']);
  });

  it('filters by tag', () => {
    const result = searchItems(items, '专业课').map((i) => i.id);
    expect(result).toContain('b');
    expect(result).toContain('c');
    expect(result).not.toContain('a');
  });

  it('exact course code ranks first', () => {
    const result = searchItems(items, 'COMP45010502');
    expect(result[0].id).toBe('a');
  });

  it('course code prefix ranks above title match', () => {
    const result = searchItems(items, 'COMP450');
    expect(result[0].id).toBe('a');
  });

  it('returns empty for no match', () => {
    expect(searchItems(items, '量子力学')).toEqual([]);
  });

  it('is case-insensitive', () => {
    expect(searchItems(items, 'comp45010502').map((i) => i.id)).toContain('a');
  });
});

describe('sortItems', () => {
  it('puts pinned items first', () => {
    const list = [
      item({ id: 'a', updatedAt: '2026-11-01', pinned: false }),
      item({ id: 'b', updatedAt: '2026-10-01', pinned: true }),
    ];
    expect(sortItems(list)[0].id).toBe('b');
  });

  it('sorts non-pinned by updatedAt descending', () => {
    const list = [
      item({ id: 'a', updatedAt: '2026-09-01', pinned: false }),
      item({ id: 'b', updatedAt: '2026-11-01', pinned: false }),
    ];
    expect(sortItems(list).map((i) => i.id)).toEqual(['b', 'a']);
  });
});

describe('staleness', () => {
  const today = new Date('2026-11-18');

  it('returns fresh for a recently updated item', () => {
    expect(staleness(item({ id: 'a', updatedAt: '2026-11-01' }), today)).toBe('fresh');
  });

  it('returns stale for an item updated over a year ago', () => {
    expect(staleness(item({ id: 'a', updatedAt: '2025-11-01' }), today)).toBe('stale');
  });

  it('returns expired when validUntil is in the past', () => {
    expect(
      staleness(item({ id: 'a', updatedAt: '2026-11-01', validUntil: '2026-10-01' }), today),
    ).toBe('expired');
  });

  it('validUntil in future is not expired', () => {
    expect(
      staleness(item({ id: 'a', updatedAt: '2026-11-01', validUntil: '2027-06-30' }), today),
    ).toBe('fresh');
  });
});

describe('community login gate notices', () => {
  const gate = (seeded: boolean, needsPrivacyConsent: boolean) => ({
    loggedIn: false,
    seeded,
    needsPrivacyConsent,
  });

  it('shows the prebuilt-account hint before the first login', () => {
    expect(loginGateNotice(gate(true, false))).toBe('seeded');
  });

  it('asks for privacy consent after a 428, which outranks the hint', () => {
    expect(loginGateNotice(gate(false, true))).toBe('privacy');
    expect(loginGateNotice(gate(true, true))).toBe('privacy');
  });

  it('shows no notice for an ordinary signed-out account or once signed in', () => {
    expect(loginGateNotice(gate(false, false))).toBeNull();
    expect(loginGateNotice({ loggedIn: true, seeded: true, needsPrivacyConsent: true })).toBeNull();
    expect(loginGateNotice(null)).toBeNull();
  });
});
