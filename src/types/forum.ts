/** 社区帖子中心：ApiHub 的公开外链索引。 */

export interface ForumPostCategory {
  id: number;
  slug: string;
  name: string;
}

export interface ForumPostSource {
  site: string;
  topicId: number;
  permission: string;
}

export interface ForumPost {
  id: number;
  slug: string;
  title: string;
  url: string;
  author: string | null;
  category: ForumPostCategory;
  tags: string[];
  /** 原帖开头的引用，最多 160 字；excerptKind 为 0 时为空。 */
  excerpt: string;
  excerptKind: number;
  /** 离线生成的 AI 摘要；没有时为 null。 */
  summary: string | null;
  summaryKind: number;
  summaryAt: string | null;
  views: number;
  likeCount: number;
  replyCount: number;
  lastActivityAt: string | null;
  lastPostedAt: string | null;
  fetchedAt: string;
  /** 来源枚举码：xjtu_app / unknown。 */
  sourceCode?: string;
  source: ForumPostSource;
}

export interface ForumPostPage {
  total: number;
  limit: number;
  offset: number;
  sort: string;
  /** 仅在请求 `mode=semantic` 时出现：`semantic` 正常，`keyword` 表示回退。 */
  mode?: 'semantic' | 'keyword';
  items: ForumPost[];
}

export interface ForumMetaCategory {
  slug: string;
  name: string;
  count: number;
}

export interface ForumMetaTag {
  tag: string;
  count: number;
}

export interface ForumMeta {
  source: { name?: string; site: string; url: string; permission: string };
  total: number;
  categories: ForumMetaCategory[];
  tags: ForumMetaTag[];
  syncedAt: string | null;
}

export interface ForumPostQuery {
  category?: string;
  tag?: string;
  q?: string;
  sort?: 'active' | 'latest' | 'hot';
  /** `semantic` 走服务端向量检索；不传时保持原来的关键词搜索。 */
  mode?: 'semantic';
  limit?: number;
  offset?: number;
}
