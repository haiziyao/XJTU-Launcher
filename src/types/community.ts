/** === Content-pack types (mirrors community_pack.rs) === */

export interface PackFact {
  label: string;
  value: string;
}

export interface PackItemLink {
  title: string;
  url: string;
  description?: string;
}

export interface PackCourse {
  code: string;
  name: string;
  credits?: number;
  semester?: string;
}

export interface PackSource {
  name: string;
  url: string;
  permission: string;
}

export interface PackItem {
  id: string;
  section: string;
  kind: string;
  title: string;
  summary: string;
  tags: string[];
  cover?: string;
  coverCredit?: string;
  facts: PackFact[];
  links: PackItemLink[];
  course?: PackCourse;
  source: PackSource;
  publishedAt?: string;
  updatedAt: string;
  validUntil?: string;
  pinned: boolean;
  body?: string;
}

export interface PackSection {
  id: string;
  name: string;
  description: string;
  icon: string;
}

export interface CommunityPack {
  schemaVersion: number;
  revision: number;
  contentVersion: string;
  updatedAt: string;
  sections: PackSection[];
  items: PackItem[];
}

export interface CommunityPackResponse {
  source: 'builtin' | 'user';
  pack: CommunityPack;
  warning?: string;
}

/** === Resource-site types (read from `resources/community/sites.json`) === */

/** One web resource read from `resources/community/sites.json`. */
export interface ResourceSite {
  id: string;
  title: string;
  url: string;
  description: string;
  categories: string[];
  tags: string[];
  featured: boolean;
  /** Local `data:image/...` icon, or null when the file is missing. */
  icon: string | null;
}

export interface ResourceCategory {
  id: string;
  title: string;
}

export interface ResourceCatalog {
  version: number;
  updatedAt: string;
  categories: ResourceCategory[];
  sites: ResourceSite[];
}
