import { describe, expect, it } from 'vitest';
import { fileKind, fileLabel, formatSize, levelText } from './format';
import type { TeamFile } from '../../types';

const file = (name: string, contentType = 'application/octet-stream'): TeamFile => ({
  id: name,
  name,
  size: 1024,
  contentType,
  modifiedAt: '2026-11-18 21:12',
  uploader: '林清',
});

describe('fileKind', () => {
  it('prefers the extension over the MIME type', () => {
    expect(fileKind(file('SEM_B3-02_5000x.JPG', 'application/octet-stream'))).toBe('image');
    expect(fileKind(file('配方计算表_2026.xlsx'))).toBe('sheet');
    expect(fileKind(file('实验安全须知.docx'))).toBe('word');
  });

  it('falls back to the MIME type when there is no usable extension', () => {
    expect(fileKind(file('no-extension', 'application/pdf'))).toBe('pdf');
    expect(
      fileKind(file('upload', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet')),
    ).toBe('sheet');
    expect(fileKind(file('blob'))).toBe('other');
  });
});

describe('fileLabel', () => {
  it('shortens the extension to at most four characters', () => {
    expect(fileLabel(file('方案.pdf'))).toBe('PDF');
    expect(fileLabel(file('archive.tar.gz'))).toBe('GZ');
    expect(fileLabel(file('扫描件.jpeg'))).toBe('JPEG');
  });

  it('labels files without an extension by kind', () => {
    expect(fileLabel(file('upload', 'image/png'))).toBe('IMG');
    expect(fileLabel(file('blob'))).toBe('FILE');
  });
});

describe('formatSize', () => {
  it('switches unit at 1 KB and 1 MB', () => {
    expect(formatSize(512)).toBe('512 B');
    expect(formatSize(1024)).toBe('1 KB');
    expect(formatSize(2.4 * 1024 * 1024)).toBe('2.4 MB');
  });
});

describe('levelText', () => {
  it('maps every level to its Chinese label', () => {
    expect(levelText('critical')).toBe('紧急');
    expect(levelText('low')).toBe('较低');
  });
});
