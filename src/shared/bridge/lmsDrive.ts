import { invoke } from '@tauri-apps/api/core';
import type {
  LmsDriveDownload,
  LmsDriveFileInfo,
  LmsDriveListInput,
  LmsDrivePage,
  LmsDriveReferences,
  LmsDriveStorage,
  LmsDriveUpload,
  LmsDriveWebdavMount,
  LmsDriveWebdavStatus,
} from '../../types';

export const lmsDriveBridge = {
  // 思源网盘：列表、容量与文件操作都走当前账号的思源学堂会话。
  lmsDriveList: (input: LmsDriveListInput) =>
    invoke<LmsDrivePage>('lms_drive_list', { query: input }),
  lmsDriveStorage: () => invoke<LmsDriveStorage>('lms_drive_storage'),
  lmsDriveLimits: () => invoke<Record<string, unknown>>('lms_drive_limits'),
  /** Read name/size before uploading so the page can warn about chunking. */
  lmsDriveProbe: (path: string) => invoke<LmsDriveFileInfo>('lms_drive_probe', { path }),
  lmsDriveCreateFolder: (parentId: number | null, name: string) =>
    invoke<unknown>('lms_drive_create_folder', { parentId, name }),
  lmsDriveUpload: (parentId: number | null, path: string) =>
    invoke<LmsDriveUpload>('lms_drive_upload', { parentId, path }),
  lmsDriveUploadData: (parentId: number | null, name: string, dataBase64: string) =>
    invoke<LmsDriveUpload>('lms_drive_upload_data', { parentId, name, dataBase64 }),
  lmsDriveDownload: (
    uploadId: number,
    name: string,
    chunked = false,
    parentId: number | null = null,
  ) =>
    invoke<LmsDriveDownload>('lms_drive_download', {
      uploadId,
      name,
      chunked,
      parentId,
    }),
  lmsDriveRename: (uploadId: number, name: string, chunked = false) =>
    invoke<unknown>('lms_drive_rename', { uploadId, name, chunked }),
  lmsDriveDelete: (
    uploadId: number,
    chunked = false,
    parentId: number | null = null,
    name: string | null = null,
  ) =>
    invoke<unknown>('lms_drive_delete', {
      uploadId,
      chunked,
      parentId,
      name,
    }),
  lmsDriveReferences: (uploadId: number) =>
    invoke<LmsDriveReferences>('lms_drive_references', { uploadId }),
  lmsDriveWebdavStatus: () => invoke<LmsDriveWebdavStatus>('lms_drive_webdav_status'),
  lmsDriveWebdavStart: () => invoke<LmsDriveWebdavStatus>('lms_drive_webdav_start'),
  lmsDriveWebdavStop: () => invoke<LmsDriveWebdavStatus>('lms_drive_webdav_stop'),
  lmsDriveWebdavMount: () => invoke<LmsDriveWebdavMount>('lms_drive_webdav_mount'),
  lmsDriveWebdavRefresh: () =>
    invoke<{ added: number; removed: number }>('lms_drive_webdav_refresh'),
};
