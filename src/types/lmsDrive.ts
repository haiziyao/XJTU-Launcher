//! 思源网盘 domain types.

/** Coarse row kind computed by the backend from the file extension. */
export type LmsDriveKind =
  | 'folder'
  | 'chunked'
  | 'pdf'
  | 'word'
  | 'sheet'
  | 'slides'
  | 'image'
  | 'video'
  | 'audio'
  | 'archive'
  | 'text'
  | 'other';

export interface LmsDriveItem {
  id: number;
  name: string;
  isFolder: boolean;
  size: number;
  createdAt: string | null;
  updatedAt: string | null;
  parentId: number | null;
  /** `null` when the list response did not carry a reference count. */
  references: number | null;
  kind: LmsDriveKind;
  extension: string;
}

export interface LmsDrivePage {
  items: LmsDriveItem[];
  total: number;
  page: number;
  pageSize: number;
}

export interface LmsDriveStorage {
  used: number | null;
  assigned: number | null;
  available: number | null;
}

export interface LmsDriveFileInfo {
  path: string;
  name: string;
  size: number;
  extension: string;
  kind: LmsDriveKind;
  chunked: boolean;
  chunks: number;
}

export interface LmsDriveUpload {
  name: string;
  size: number;
  chunked: boolean;
  chunks: number;
  id: number | null;
}

export interface LmsDriveDownload {
  path: string;
  bytes: number;
}

export interface LmsDriveReference {
  id: string;
  kind: string;
  title: string;
  courseName: string | null;
  courseId: number | null;
  activityId: number | null;
  url: string | null;
}

export interface LmsDriveReferences {
  items: LmsDriveReference[];
}

export interface LmsDriveListInput {
  parentId: number | null;
  keyword: string | null;
  kind: string;
  page: number;
  pageSize: number;
  sort: string;
  reverse: boolean;
}

export interface LmsDriveWebdavStatus {
  running: boolean;
  enabled: boolean;
  port: number;
  address: string;
  username: string;
  error: string | null;
  nodeCount: number;
  lastRefresh: string | null;
}

export interface LmsDriveWebdavMount {
  url: string;
  address: string;
  username: string;
  /** 只用于「复制密码」，不直接渲染。 */
  password: string;
}
