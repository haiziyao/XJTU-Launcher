import { describe, expect, it } from 'vitest';
import {
  canDownload,
  canWrite,
  dissolveConfirmText,
  errorText,
  fileKind,
  fileLabel,
  formatSize,
  isLeader,
  levelText,
  localToday,
  pickStartOrg,
  removeMemberConfirmText,
  roleText,
  uploadExtensionAllowed,
} from './format';
import type { TeamFile } from '../../types';

const file = (name: string, contentType = 'application/octet-stream'): TeamFile => ({
  id: name,
  name,
  size: 1024,
  contentType,
  modifiedAt: '2026-11-18 21:12',
  uploader: '林清',
  uploadId: '42',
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

describe('canWrite', () => {
  it('only lets leaders and editors write', () => {
    expect(canWrite('leader')).toBe(true);
    expect(canWrite('editor')).toBe(true);
    expect(canWrite('viewer')).toBe(false);
    expect(canWrite(null)).toBe(false);
    expect(canWrite(undefined)).toBe(false);
  });
});

describe('uploadExtensionAllowed', () => {
  it('matches the backend allow-list case-insensitively', () => {
    expect(uploadExtensionAllowed('实验报告.pdf')).toBe(true);
    expect(uploadExtensionAllowed('SEM_B3-02_5000x.JPG')).toBe(true);
    expect(uploadExtensionAllowed('记录.md')).toBe(true);
    expect(uploadExtensionAllowed('archive.tar.gz')).toBe(true);
  });

  it('rejects executables, credential files and extension-less names', () => {
    expect(uploadExtensionAllowed('setup.exe')).toBe(false);
    expect(uploadExtensionAllowed('id_ed25519')).toBe(false);
    expect(uploadExtensionAllowed('.env')).toBe(false);
    expect(uploadExtensionAllowed('private.pem')).toBe(false);
  });
});

describe('canDownload', () => {
  it('only enables download when the row carries an 思源 upload id', () => {
    expect(canDownload({ uploadId: '7678010' })).toBe(true);
    expect(canDownload({ uploadId: null })).toBe(false);
    expect(canDownload({ uploadId: '   ' })).toBe(false);
  });
});

describe('errorText', () => {
  it('unwraps Error and stringifies anything else', () => {
    expect(errorText(new Error('登录已失效，请重新登录社区'))).toBe('登录已失效，请重新登录社区');
    expect(errorText('请先在社区中心登录')).toBe('请先在社区中心登录');
    expect(errorText(404)).toBe('404');
  });
});

describe('localToday', () => {
  it('uses the local calendar date and pads month and day', () => {
    expect(localToday(new Date(2026, 0, 5, 0, 30))).toBe('2026-01-05');
    expect(localToday(new Date(2026, 10, 29, 23, 59))).toBe('2026-11-29');
  });
});

describe('roleText', () => {
  it('maps every role to its label and tolerates a missing role', () => {
    expect(roleText('leader')).toBe('组长');
    expect(roleText('editor')).toBe('成员');
    expect(roleText('viewer')).toBe('只读成员');
    expect(roleText(null)).toBe('');
    expect(roleText(undefined)).toBe('');
  });
});

describe('isLeader', () => {
  it('only the leader may manage members or dissolve the team', () => {
    expect(isLeader('leader')).toBe(true);
    expect(isLeader('editor')).toBe(false);
    expect(isLeader('viewer')).toBe(false);
    expect(isLeader(null)).toBe(false);
  });
});

describe('pickStartOrg', () => {
  const teams = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];

  it('resumes the remembered team when it still exists', () => {
    expect(pickStartOrg(teams, 'b')).toEqual({ id: 'b' });
  });

  it('falls back to the list when the remembered team is gone', () => {
    expect(pickStartOrg(teams, 'gone')).toBeNull();
    expect(pickStartOrg(teams, null)).toBeNull();
  });

  it('enters the only team even without a usable memory', () => {
    expect(pickStartOrg([{ id: 'only' }], null)).toEqual({ id: 'only' });
    expect(pickStartOrg([{ id: 'only' }], 'gone')).toEqual({ id: 'only' });
    expect(pickStartOrg([{ id: 'only' }], 'only')).toEqual({ id: 'only' });
  });

  it('returns null when the user has no team', () => {
    expect(pickStartOrg([], 'a')).toBeNull();
  });
});

describe('confirmation copy', () => {
  it('says dissolving cannot be undone', () => {
    const text = dissolveConfirmText('燃料电池课题组');
    expect(text).toContain('燃料电池课题组');
    expect(text).toContain('无法恢复');
  });

  it('names the member being removed', () => {
    expect(removeMemberConfirmText('林清')).toContain('林清');
  });
});
