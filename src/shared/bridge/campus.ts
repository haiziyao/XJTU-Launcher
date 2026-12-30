import { invoke } from '@tauri-apps/api/core';
import type {
  CampusNoticeBoard,
  EvaluationOutcome,
  EvaluationPrepare,
  EvaluationPreview,
  LmsReplayVideos,
  SchoolFeature,
  SchoolQuery,
  Timetable,
  TimetableEdit,
} from '../../types';
import { requireNative } from './core';

export const campusBridge = {
  schoolCatalog: () => invoke<SchoolFeature[]>('school_catalog'),
  // The backend stores the answer under the account that ran the query when a
  // cache name is given, so an answer that arrives after a switch stays put.
  // A stored answer younger than the query's TTL is returned without a request;
  // `force` is what a user-initiated refresh passes.
  schoolQuery: (query: SchoolQuery, cacheName?: string, force = false) =>
    invoke<unknown>('school_query', { query, cacheKey: cacheName ?? null, force }),
  /** Calendar image downloaded into the local cache, returned as a data URL. */
  calendarImage: (url: string) => invoke<string>('calendar_image', { url }),
  lmsOpenFile: (uploadId: number) => invoke<void>('lms_open_file', { uploadId }),
  /** Open a lesson replay with a freshly fetched player URL (never cached). */
  lmsOpenReplay: (activity: number) => invoke<void>('lms_open_replay', { activity }),
  /** Resolve direct replay videos; the result is presigned and not cached. */
  lmsReplayVideos: (activity: number) => invoke<LmsReplayVideos>('lms_replay_videos', { activity }),
  lmsSaveFile: (uploadId: number, path: string) =>
    invoke<number>('lms_save_file', { uploadId, path }),
  schoolPrepareEvaluations: (input: EvaluationPrepare) =>
    invoke<EvaluationPreview>('school_prepare_evaluations', { input }),
  schoolSubmitEvaluations: (previewId: string) =>
    invoke<EvaluationOutcome[]>('school_submit_evaluations', { previewId }),
  schoolCancelEvaluations: (previewId: string) =>
    invoke<void>('school_cancel_evaluations', { previewId }),
  async libraryBook(input: { seat: string; area: string; confirm: boolean }): Promise<unknown> {
    requireNative();
    return invoke('library_book', input);
  },
  async libraryChange(input: { seat: string; area: string; confirm: boolean }): Promise<unknown> {
    requireNative();
    return invoke('library_change', input);
  },
  async libraryAction(input: {
    kind: string;
    reserveId: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('library_action', input);
  },
  async leaveApply(request: Record<string, unknown>, confirm: boolean): Promise<unknown> {
    requireNative();
    return invoke('school_leave_apply', { request, confirm });
  },
  async leaveWithdraw(id: string, confirm: boolean): Promise<unknown> {
    requireNative();
    return invoke('school_leave_withdraw', { id, confirm });
  },
  async leaveCancel(id: string, confirm: boolean): Promise<unknown> {
    requireNative();
    return invoke('school_leave_cancel', { id, confirm });
  },
  async leaveUpload(path: string): Promise<unknown> {
    requireNative();
    return invoke('school_leave_upload', { path });
  },
  async venueCancel(input: { orderId: string; confirm: boolean }): Promise<unknown> {
    requireNative();
    return invoke('venue_cancel', input);
  },
  async venueCaptcha(): Promise<string> {
    requireNative();
    return invoke('venue_captcha');
  },
  async venueBook(input: {
    venue: number;
    stocks: number[];
    captcha: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('venue_book', input);
  },
  async fitnessAppoint(input: {
    classId: string;
    classTime: string;
    locationId: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('fitness_appoint', input);
  },
  async fitnessCancel(input: {
    classId: string;
    classTime: string;
    locationId: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('fitness_cancel', input);
  },
  async timetable(pluginId: string): Promise<Timetable> {
    requireNative();
    return invoke('query_timetable', { pluginId });
  },
  /** Applies one local edit and returns the merged timetable to show. */
  async editTimetable(request: TimetableEdit): Promise<Timetable> {
    requireNative();
    return invoke('edit_timetable', { request });
  },
  async notices(channel: string, limit: number): Promise<CampusNoticeBoard> {
    requireNative();
    return invoke('campus_notices', { channel, limit });
  },
};
