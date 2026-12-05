import { describe, expect, it } from 'vitest';
import {
  chunkBase,
  chunkCount,
  errorText,
  extensionOf,
  fileStem,
  formatDateTime,
  formatSize,
  kindLabel,
  uploadExtensionAllowed,
  uploadLimitFor,
} from './format';

describe('file names', () => {
  it('keeps the stem for rename requests', () => {
    expect(fileStem('实验报告.docx')).toBe('实验报告');
    expect(fileStem('archive.tar.gz')).toBe('archive.tar');
    expect(fileStem('README')).toBe('README');
    expect(fileStem('.env')).toBe('.env');
  });

  it('reads extensions case-insensitively', () => {
    expect(extensionOf('SEM.JPG')).toBe('jpg');
    expect(extensionOf('no-extension')).toBe('');
  });
});

describe('upload pre-check', () => {
  it('accepts common study and media types', () => {
    expect(uploadExtensionAllowed('实验报告.docx')).toBe(true);
    expect(uploadExtensionAllowed('视频.MP4')).toBe(true);
    expect(uploadExtensionAllowed('src.zip')).toBe(true);
  });

  it('rejects executables and credential files', () => {
    expect(uploadExtensionAllowed('setup.exe')).toBe(false);
    expect(uploadExtensionAllowed('id_ed25519')).toBe(false);
    expect(uploadExtensionAllowed('.env')).toBe(false);
    expect(uploadLimitFor('setup.exe')).toBeNull();
  });

  it('uses the same ceilings as the design note', () => {
    expect(uploadLimitFor('报告.docx')).toBe(500 * 1024 ** 2);
    expect(uploadLimitFor('照片.png')).toBe(50 * 1024 ** 2);
    expect(uploadLimitFor('课程录像.mp4')).toBe(2 * 1024 ** 3);
    expect(uploadLimitFor('资料.zip')).toBe(2 * 1024 ** 3);
  });
});

describe('chunkBase', () => {
  it('recognises the manifest and three-digit parts only', () => {
    expect(chunkBase('报告.zip.manifest.txt')).toBe('报告.zip');
    expect(chunkBase('报告.zip.part001.tar')).toBe('报告.zip');
    expect(chunkBase('报告.zip.part01.tar')).toBeNull();
    expect(chunkBase('报告.zip.partabc.tar')).toBeNull();
    expect(chunkBase('报告.zip')).toBeNull();
    expect(chunkBase('.manifest.txt')).toBeNull();
  });
});

describe('chunkCount', () => {
  it('rounds up and treats empty files as zero chunks', () => {
    expect(chunkCount(0)).toBe(0);
    expect(chunkCount(1)).toBe(1);
    expect(chunkCount(256 * 1024 ** 2)).toBe(1);
    expect(chunkCount(256 * 1024 ** 2 + 1)).toBe(2);
  });
});

describe('formatSize', () => {
  it('switches units at 1 KB, 1 MB and 1 GB', () => {
    expect(formatSize(512)).toBe('512 B');
    expect(formatSize(1024)).toBe('1 KB');
    expect(formatSize(2.4 * 1024 ** 2)).toBe('2.4 MB');
    expect(formatSize(1.5 * 1024 ** 3)).toBe('1.50 GB');
    expect(formatSize(0)).toBe('0 B');
    expect(formatSize(-1)).toBe('—');
  });
});

describe('formatDateTime', () => {
  it('accepts ISO and space-separated timestamps', () => {
    expect(formatDateTime(null)).toBe('—');
    expect(formatDateTime('2026-11-30T09:05:00Z')).toMatch(/^2026-11-30 \d{2}:05$/);
    expect(formatDateTime('2026-11-30 09:05:00')).toBe('2026-11-30 09:05');
  });

  it('does not print Invalid Date', () => {
    expect(formatDateTime('not-a-date')).toBe('not-a-date');
  });
});

describe('kindLabel and errorText', () => {
  it('labels folder and file kinds', () => {
    expect(kindLabel('folder')).toBe('文件夹');
    expect(kindLabel('word')).toBe('Word');
  });

  it('unwraps Error and stringifies anything else', () => {
    expect(errorText(new Error('思源学堂会话已失效'))).toBe('思源学堂会话已失效');
    expect(errorText('请先启用思源网盘插件')).toBe('请先启用思源网盘插件');
    expect(errorText(401)).toBe('401');
  });
});
