import type { TeamFile, TeamRole, TeamTodoLevel } from '../../types';

/** 文件角标与类型筛选用一种口径：先看扩展名，再看 MIME。 */
export type FileKind = 'image' | 'pdf' | 'word' | 'sheet' | 'other';

const EXTENSION: Record<string, FileKind> = {
  jpg: 'image',
  jpeg: 'image',
  png: 'image',
  webp: 'image',
  gif: 'image',
  pdf: 'pdf',
  doc: 'word',
  docx: 'word',
  xls: 'sheet',
  xlsx: 'sheet',
  csv: 'sheet',
};

function extension(name: string): string {
  const dot = name.lastIndexOf('.');
  return dot < 0 ? '' : name.slice(dot + 1).toLowerCase();
}

/**
 * 与后端 `features/teamwork.rs` 的上传白名单一致，用于选完文件后的即时提示；
 * 真正的拒绝仍以后端校验为准。
 */
const UPLOAD_EXTENSIONS = new Set([
  'pdf',
  'doc',
  'docx',
  'ppt',
  'pptx',
  'xls',
  'xlsx',
  'txt',
  'md',
  'csv',
  'rtf',
  'odt',
  'ods',
  'odp',
  'zip',
  'rar',
  '7z',
  'tar',
  'gz',
  'bz2',
  'xz',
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
  'mp3',
  'wav',
  'm4a',
  'flac',
  'c',
  'cc',
  'cpp',
  'h',
  'hpp',
  'py',
  'java',
  'js',
  'ts',
  'm',
  'mm',
  'rs',
  'go',
  'sql',
  'tex',
  'bib',
  'ipynb',
  'html',
  'css',
  'xml',
  'yaml',
  'yml',
]);

/** 选中的文件是否在可上传类型内。 */
export function uploadExtensionAllowed(name: string): boolean {
  return UPLOAD_EXTENSIONS.has(extension(name));
}

/** `uploadId` 为 null / 空串表示旧记录没有托管在思源网盘，不能下载。 */
export function canDownload(file: Pick<TeamFile, 'uploadId'>): boolean {
  return typeof file.uploadId === 'string' && file.uploadId.trim().length > 0;
}

export function fileKind(file: TeamFile): FileKind {
  const fromName = EXTENSION[extension(file.name)];
  if (fromName) return fromName;
  if (file.contentType.startsWith('image/')) return 'image';
  if (file.contentType === 'application/pdf') return 'pdf';
  if (file.contentType.includes('word')) return 'word';
  if (file.contentType.includes('spreadsheet') || file.contentType.includes('excel'))
    return 'sheet';
  return 'other';
}

/** 角标上的短标签，取扩展名；没有扩展名时按类型给一个词。 */
export function fileLabel(file: TeamFile): string {
  const ext = extension(file.name);
  if (ext) return ext.slice(0, 4).toUpperCase();
  return { image: 'IMG', pdf: 'PDF', word: 'DOC', sheet: 'XLS', other: 'FILE' }[fileKind(file)];
}

/** 1.0 KB 起用 KB，避免「960 B / 1.2 MB」在同一列里对不齐。 */
export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

const LEVEL_TEXT: Record<TeamTodoLevel, string> = {
  critical: '紧急',
  high: '较高',
  medium: '一般',
  low: '较低',
};

export function levelText(level: TeamTodoLevel): string {
  return LEVEL_TEXT[level];
}

/** 只读成员看不到任何写操作入口。 */
export function canWrite(role: TeamRole | null | undefined): boolean {
  return role === 'leader' || role === 'editor';
}

const ROLE_TEXT: Record<TeamRole, string> = {
  leader: '组长',
  editor: '成员',
  viewer: '只读成员',
};

export function roleText(role: TeamRole | null | undefined): string {
  return role ? ROLE_TEXT[role] : '';
}

/** 成员管理、解散团队只对组长开放。 */
export function isLeader(role: TeamRole | null | undefined): boolean {
  return role === 'leader';
}

/**
 * 启动时进入哪个团队：上次打开且仍存在的优先；只剩一个团队时直接进入；
 * 多个团队且没有可用的上次选择就回到列表（返回 null）。
 */
export function pickStartOrg<T extends { id: string }>(
  organizations: T[],
  lastId: string | null | undefined,
): T | null {
  if (!organizations.length) return null;
  if (lastId) {
    const remembered = organizations.find((org) => org.id === lastId);
    if (remembered) return remembered;
  }
  return organizations.length === 1 ? organizations[0] : null;
}

/** 解散团队不可恢复，确认文案要把影响说全。 */
export function dissolveConfirmText(name: string): string {
  return `解散「${name}」后，团队的实验记录、待办与文件索引都会被删除，且无法恢复。`;
}

export function removeMemberConfirmText(name: string): string {
  return `将「${name}」移出团队？移除后对方将无法查看团队内容。`;
}

/** invoke 抛出的值不一定是 Error，统一成可以直接展示的文案。 */
export function errorText(value: unknown): string {
  if (value instanceof Error) return value.message;
  return String(value);
}

/** 本地日历日期 `YYYY-MM-DD`；`toISOString` 按 UTC 取日期，凌晨会差一天。 */
export function localToday(now = new Date()): string {
  const year = now.getFullYear();
  const month = String(now.getMonth() + 1).padStart(2, '0');
  const day = String(now.getDate()).padStart(2, '0');
  return `${year}-${month}-${day}`;
}
