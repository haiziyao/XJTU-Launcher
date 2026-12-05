import type { LmsDriveKind } from '../../types';

/** 前端只做明显错误的即时拦截；服务端仍会按真实类型和大小再校验。 */
export const SMALL_UPLOAD_LIMIT = 400 * 1024 ** 2;
export const CHUNK_SIZE = 256 * 1024 ** 2;
export const MAX_UPLOAD = 2 * 1024 ** 3;
const DOCUMENT_LIMIT = 500 * 1024 ** 2;
const IMAGE_LIMIT = 50 * 1024 ** 2;
const MEDIA_LIMIT = 2 * 1024 ** 3;

const IMAGE = new Set(['png', 'jpg', 'jpeg', 'gif', 'bmp', 'webp', 'svg']);
const MEDIA = new Set([
  'mp4',
  'mov',
  'avi',
  'mkv',
  'webm',
  'flv',
  'mp3',
  'wav',
  'm4a',
  'flac',
  'aac',
  'ogg',
]);
const ARCHIVE = new Set(['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'tgz']);

/** 与思源实际支持的常见类型对齐；不在表里的扩展名先提示，避免白传一遍。 */
const UPLOAD_EXTENSIONS = new Set([
  'pdf',
  'doc',
  'docx',
  'ppt',
  'pptx',
  'xls',
  'xlsx',
  'csv',
  'txt',
  'md',
  'rtf',
  'odt',
  'ods',
  'odp',
  'json',
  'xml',
  'yaml',
  'yml',
  'html',
  'htm',
  'css',
  'js',
  'ts',
  'py',
  'java',
  'c',
  'cc',
  'cpp',
  'h',
  'hpp',
  'rs',
  'go',
  'sql',
  'tex',
  'bib',
  'ipynb',
  'zip',
  'rar',
  '7z',
  'tar',
  'gz',
  'bz2',
  'xz',
  'tgz',
  'png',
  'jpg',
  'jpeg',
  'gif',
  'bmp',
  'webp',
  'svg',
  'mp4',
  'mov',
  'avi',
  'mkv',
  'webm',
  'flv',
  'mp3',
  'wav',
  'm4a',
  'flac',
  'aac',
  'ogg',
]);

export function extensionOf(name: string): string {
  const dot = name.lastIndexOf('.');
  return dot <= 0 ? '' : name.slice(dot + 1).toLowerCase();
}

/**
 * 分片上传在思源里留下 `原名.partNNN.tar` 与 `原名.manifest.txt`。返回它们
 * 共同指向的原始文件名；普通文件返回 `null`。
 */
export function chunkBase(name: string): string | null {
  const manifest = '.manifest.txt';
  if (name.endsWith(manifest) && name.length > manifest.length) {
    return name.slice(0, -manifest.length);
  }
  if (!name.endsWith('.tar')) return null;
  const match = /^(.*)\.part(\d{3})$/.exec(name.slice(0, -'.tar'.length));
  return match?.[1] ? match[1] : null;
}

/** 重命名只让用户改主干名，服务端会自己追加原扩展名。 */
export function fileStem(name: string): string {
  const dot = name.lastIndexOf('.');
  return dot <= 0 ? name : name.slice(0, dot);
}

export function uploadExtensionAllowed(name: string): boolean {
  return UPLOAD_EXTENSIONS.has(extensionOf(name));
}

/** 按设计稿的类型上限给出即时提示；返回 `null` 表示类型暂不识别。 */
export function uploadLimitFor(name: string): number | null {
  const extension = extensionOf(name);
  if (!UPLOAD_EXTENSIONS.has(extension)) return null;
  if (IMAGE.has(extension)) return IMAGE_LIMIT;
  if (MEDIA.has(extension) || ARCHIVE.has(extension)) return MEDIA_LIMIT;
  return DOCUMENT_LIMIT;
}

/** 拖入的文件没有后端探测结果，这里按扩展名给出与后端一致的粗分类。 */
export function kindOf(name: string): LmsDriveKind {
  const extension = extensionOf(name);
  if (extension === 'pdf') return 'pdf';
  if (['doc', 'docx', 'rtf', 'odt'].includes(extension)) return 'word';
  if (['xls', 'xlsx', 'csv', 'ods'].includes(extension)) return 'sheet';
  if (['ppt', 'pptx', 'odp'].includes(extension)) return 'slides';
  if (IMAGE.has(extension)) return 'image';
  if (['mp4', 'mov', 'avi', 'mkv', 'webm', 'flv'].includes(extension)) return 'video';
  if (['mp3', 'wav', 'm4a', 'flac', 'aac', 'ogg'].includes(extension)) return 'audio';
  if (ARCHIVE.has(extension)) return 'archive';
  if (
    [
      'txt',
      'md',
      'json',
      'xml',
      'yaml',
      'yml',
      'html',
      'htm',
      'css',
      'js',
      'ts',
      'py',
      'java',
      'c',
      'cc',
      'cpp',
      'h',
      'hpp',
      'rs',
      'go',
      'sql',
      'tex',
      'bib',
      'ipynb',
    ].includes(extension)
  )
    return 'text';
  return 'other';
}

export function chunkCount(size: number): number {
  return size <= 0 ? 0 : Math.ceil(size / CHUNK_SIZE);
}

/** 1.0 KB 起用 KB，避免「960 B / 1.2 MB」在同一列里对不齐。 */
export function formatSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—';
  if (bytes === 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 ** 2) return `${Math.round(bytes / 1024)} KB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}

/**
 * 思源的时间通常是 `YYYY-MM-DDTHH:mm:ssZ`，也可能带空格；统一按本地时间
 * 显示到分钟。解析失败时退回原字符串的前 16 个字符，不显示 `Invalid Date`。
 */
export function formatDateTime(raw: string | null): string {
  if (!raw) return '—';
  const normalized = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}/.test(raw) ? raw.replace(' ', 'T') : raw;
  const date = new Date(normalized);
  if (Number.isNaN(date.getTime())) return raw.slice(0, 16);
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(
    date.getHours(),
  )}:${pad(date.getMinutes())}`;
}

const KIND_LABELS: Record<LmsDriveKind, string> = {
  folder: '文件夹',
  chunked: '分片文件',
  pdf: 'PDF',
  word: 'Word',
  sheet: '表格',
  slides: '幻灯片',
  image: '图片',
  video: '视频',
  audio: '音频',
  archive: '压缩包',
  text: '文本',
  other: '文件',
};

export function kindLabel(kind: LmsDriveKind): string {
  return KIND_LABELS[kind] ?? '文件';
}

/** invoke 抛出的值不一定是 Error，统一成可以直接展示的文案。 */
export function errorText(value: unknown): string {
  if (value instanceof Error) return value.message;
  return String(value);
}
