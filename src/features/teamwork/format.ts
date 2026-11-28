import type { TeamFile, TeamTodoLevel } from '../../types';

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
