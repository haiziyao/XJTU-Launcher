/** 资料库：多来源索引；预览与下载方式由每条结果自己声明。 */
export interface LibrarySource {
  id: string;
  name: string;
  home: string;
  /** How files are obtained, shown next to the list. */
  note: string;
  files: number;
  folders: number;
  bytes: number;
  /** Unix seconds; 0 means the index has never been downloaded. */
  fetchedAt: number;
  stale: boolean;
}

export interface LibraryOverview {
  sources: LibrarySource[];
  files: number;
  folders: number;
  bytes: number;
  /** Unix seconds; 0 means no source has synced yet. */
  fetchedAt: number;
  stale: boolean;
}

/** direct = 可下载；page = 打开网页；instructions = 只说明获取方式。 */
export type LibraryDownloadKind = 'direct' | 'page' | 'instructions';

export interface LibraryDownloadInfo {
  kind: LibraryDownloadKind;
  note: string;
  /** Present when the index already carries a link. */
  url: string | null;
}

export interface LibraryEntry {
  /** 全局唯一 `source:file`。 */
  id: string;
  sourceId: string;
  sourceName: string;
  fileId: number;
  folder: string;
  name: string;
  ext: string;
  size: number;
  description: string;
  /** 预留的来源内排序分；目前所有来源都返回 null。 */
  recommend: number | null;
  download: LibraryDownloadInfo;
}

export interface LibrarySearchPage {
  total: number;
  offset: number;
  items: LibraryEntry[];
}

export interface LibraryFacets {
  exts: [string, number][];
  folders: [string, number][];
  sources: [string, number][];
}

/** 点开某个文件时向来源站换取的一张地址。 */
export interface LibraryFileLink {
  url: string;
  name: string;
  ext: string;
  mimeType: string;
  size: number;
  forceDownload: boolean;
}

export interface LibraryDownload {
  path: string;
  name: string;
  size: number;
}
