import { invoke, isTauri } from '@tauri-apps/api/core';
import type {
  GsteAssessment,
  GsteOutcome,
  GsteParams,
  GstePreview,
  GsteSubmission,
} from '../../types/gste';

/**
 * GSTE page commands. These are deliberately local to the page until the
 * shared bridge and command list are wired; see the implementation report for
 * the matching `src/shared/bridge.ts` methods.
 */
function requireNative(): void {
  if (!isTauri()) throw new Error('请从 XJTU Launcher 桌面应用打开。');
}

export const gsteApi = {
  async list(): Promise<GsteAssessment[]> {
    requireNative();
    return invoke<GsteAssessment[]>('school_gste_list');
  },
  async preview(params: GsteParams): Promise<GstePreview> {
    requireNative();
    return invoke<GstePreview>('school_gste_preview', { params });
  },
  /** `confirm = false` only validates and echoes the preview; true submits. */
  async submit(submission: GsteSubmission, confirm = true): Promise<GsteOutcome> {
    requireNative();
    return invoke<GsteOutcome>('school_gste_submit', { preview: submission, confirm });
  },
  async cancel(previewId: string): Promise<void> {
    requireNative();
    return invoke<void>('school_gste_cancel', { previewId });
  },
  async login(): Promise<boolean> {
    requireNative();
    return invoke<boolean>('school_gste_login');
  },
};
