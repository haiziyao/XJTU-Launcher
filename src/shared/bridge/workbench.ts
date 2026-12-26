import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  LmsSubmitPreview,
  LmsSubmitResult,
  WorkbenchBindingInput,
  WorkbenchFile,
  WorkbenchFolder,
  WorkbenchImportOutcome,
  WorkbenchOverview,
  WorkbenchSyncResult,
} from '../../types';
import { requireNative } from './core';

export const workbenchBridge = {
  // 工作台 is a view of the user's own folders: the backend copies picked files
  // in and keeps only the per-file extras, so Finder stays the source of truth.
  async workbenchOverview(): Promise<WorkbenchOverview> {
    requireNative();
    return invoke('workbench_overview');
  },
  async workbenchFolder(folder: string): Promise<WorkbenchFile[]> {
    requireNative();
    return invoke('workbench_folder', { folder });
  },
  async workbenchCreateFolder(parent: string, name: string): Promise<WorkbenchFolder> {
    requireNative();
    return invoke('workbench_create_folder', { parent, name });
  },
  async workbenchAdd(folder: string): Promise<WorkbenchImportOutcome[]> {
    requireNative();
    const paths = await open({
      multiple: true,
      directory: false,
      title: '添加到工作台',
    });
    if (!paths) return [];
    return invoke('workbench_import', { folder, paths });
  },
  async workbenchUpdate(path: string, input: WorkbenchBindingInput): Promise<WorkbenchFile> {
    requireNative();
    return invoke('workbench_update', { path, input });
  },
  async workbenchDelete(path: string): Promise<void> {
    requireNative();
    return invoke('workbench_delete', { path });
  },
  async workbenchOpen(path: string): Promise<void> {
    requireNative();
    return invoke('workbench_open', { path });
  },
  async workbenchReveal(path: string): Promise<void> {
    requireNative();
    return invoke('workbench_reveal', { path });
  },
  async workbenchSync(): Promise<WorkbenchSyncResult> {
    requireNative();
    return invoke('workbench_sync');
  },
  /** Preview only: the backend reads the activity and local files, no upload. */
  async workbenchSubmitPreview(
    activity: number,
    comment: string,
    paths: string[],
  ): Promise<LmsSubmitPreview> {
    requireNative();
    return invoke('workbench_submit_preview', { activity, comment, paths });
  },
  /** Only after the user saw the preview and explicitly confirmed. */
  async workbenchSubmit(
    activity: number,
    comment: string,
    paths: string[],
  ): Promise<LmsSubmitResult> {
    requireNative();
    return invoke('workbench_submit', { activity, comment, paths });
  },
};
