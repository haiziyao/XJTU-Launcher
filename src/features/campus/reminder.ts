//! In-app class reminders while XJTU Launcher is running.
//!
//! There is no `@tauri-apps/plugin-notification` in this build. The only
//! notification channel is the desktop pet's notification bar
//! (`pet_push_notification`, source `class`), which the backend accepts but only
//! shows when the desktop pet plugin is enabled and the `class` source is on.
//!
//! The timetable also has no clock times: courses carry weekday + section
//! numbers, and the school period table is not part of the `Timetable` payload
//! yet. Reminders therefore stay unavailable until a caller passes real
//! `SectionPeriod[]` values. Nothing here guesses a start time.

import { bridge, native } from '../../shared/bridge';
import { academicWeek, sectionTime, type SectionPeriod } from '../../shared/domain';
import type { Course, Timetable } from '../../types';

export const DEFAULT_REMINDER_LEAD_MINUTES = 10;
export const DEFAULT_REMINDER_INTERVAL_MS = 30_000;
const MAX_TEXT = 160;

export interface ReminderAvailability {
  available: boolean;
  /** `pet-notification` is the built-in channel; `caller` is an injected notifier. */
  channel: 'pet-notification' | 'caller' | null;
  /** Why it is unavailable, or what the channel needs. */
  reason: string;
}

function defaultChannel(): { available: boolean; reason: string } {
  if (!native) {
    return { available: false, reason: '请在 XJTU Launcher 桌面应用中使用上课提醒。' };
  }
  if (typeof bridge.petPushNotification !== 'function') {
    return { available: false, reason: '当前版本没有可用的通知通道。' };
  }
  return {
    available: true,
    reason: '通过桌面宠物通知栏提醒；需要在桌面宠物设置中开启「上课提醒」来源。',
  };
}

/**
 * Whether reminders can run with the given period table. Missing periods are a
 * hard stop: without them there is no honest "N minutes before class".
 */
export function reminderAvailability(
  periods: SectionPeriod[] | null | undefined,
  options: { customNotifier?: boolean } = {},
): ReminderAvailability {
  const channel: ReminderAvailability['channel'] = options.customNotifier
    ? 'caller'
    : 'pet-notification';
  if (!periods?.length) {
    return {
      available: false,
      channel,
      reason: '课表接口没有返回作息时间，无法确定上课钟点，上课提醒暂不可用。',
    };
  }
  const status = options.customNotifier
    ? { available: true, reason: '使用调用方提供的通知函数。' }
    : defaultChannel();
  return { available: status.available, channel, reason: status.reason };
}

export interface ClassReminderOptions {
  /** Minutes before the section starts. Default 10; clamped to 1–120. */
  leadMinutes?: number;
  /** Default false: the user must opt in. */
  enabled?: boolean;
  /** Poll interval. Default 30 seconds. */
  intervalMs?: number;
  now?: () => Date;
  /** Overrides the desktop pet notifier, mainly for tests and previews. */
  notify?: (text: string, key: string) => void | Promise<void>;
  onError?: (error: unknown) => void;
}

interface DueReminder {
  course: Course;
  start: string;
  minutes: number;
  key: string;
}

function pad(value: number): string {
  return String(value).padStart(2, '0');
}

function dateKey(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** Local wall-clock time today, or `null` for a malformed period string. */
function clockToday(date: Date, value: string): Date | null {
  const match = /^(\d{1,2}):(\d{1,2})$/.exec(value.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return new Date(date.getFullYear(), date.getMonth(), date.getDate(), hour, minute, 0, 0);
}

function truncate(text: string, limit = MAX_TEXT): string {
  const chars = Array.from(text);
  return chars.length > limit ? `${chars.slice(0, limit - 1).join('')}…` : text;
}

function reminderText(course: Course, start: string, minutes: number): string {
  const when = minutes <= 0 ? '即将开始' : `${minutes} 分钟后开始`;
  return truncate(
    ['上课提醒', course.name, course.location, `${start} ${when}`].filter(Boolean).join(' · '),
  );
}

function reminderKey(course: Course, day: string, start: string): string {
  const identity = course.id || `${course.name}|${course.day}|${course.start}|${course.end}`;
  return `class:${day}:${identity}:${start}`.slice(0, 240);
}

/**
 * Ticks while the app runs, reminds once per course occurrence, and never
 * recalls a reminder after the section has started (`delta < 0`). A failed
 * send is not retried automatically: the occurrence stays deduplicated so a
 * broken channel cannot spam the user.
 */
export class ClassReminder {
  readonly leadMinutes: number;
  private readonly intervalMs: number;
  private readonly now: () => Date;
  private readonly injectedNotify?: ClassReminderOptions['notify'];
  private readonly onError?: (error: unknown) => void;
  private timer: ReturnType<typeof setInterval> | undefined;
  private enabled: boolean;
  private ticking = false;
  private timetable: Timetable | null = null;
  private periods: SectionPeriod[] | null = null;
  private handled = new Set<string>();
  private handledDay = '';
  private sent: { key: string; at: Date } | null = null;
  private error: string | null = null;

  constructor(options: ClassReminderOptions = {}) {
    const lead = Math.round(options.leadMinutes ?? DEFAULT_REMINDER_LEAD_MINUTES);
    this.leadMinutes = Math.min(120, Math.max(1, Number.isFinite(lead) ? lead : 10));
    this.intervalMs = Math.max(5_000, options.intervalMs ?? DEFAULT_REMINDER_INTERVAL_MS);
    this.now = options.now ?? (() => new Date());
    this.injectedNotify = options.notify;
    this.onError = options.onError;
    this.enabled = options.enabled ?? false;
  }

  get availability(): ReminderAvailability {
    return reminderAvailability(this.periods, { customNotifier: !!this.injectedNotify });
  }

  get isEnabled(): boolean {
    return this.enabled;
  }

  /** Most recent delivery failure, cleared only when a later send succeeds. */
  get lastError(): string | null {
    return this.error;
  }

  get lastSent(): { key: string; at: Date } | null {
    return this.sent;
  }

  /** Replaces the data used by the next tick. Safe to call on every refresh. */
  update(timetable: Timetable | null, periods: SectionPeriod[] | null): void {
    this.timetable = timetable;
    this.periods = periods;
    if (this.enabled) this.start();
  }

  setEnabled(enabled: boolean): void {
    if (enabled) this.start();
    else this.stop();
  }

  start(): void {
    this.enabled = true;
    this.stopTimer();
    if (!this.availability.available) return;
    void this.tick();
    this.timer = setInterval(() => void this.tick(), this.intervalMs);
  }

  stop(): void {
    this.enabled = false;
    this.stopTimer();
  }

  dispose(): void {
    this.stop();
    this.handled.clear();
  }

  /** One pass; exposed so a caller can check immediately after enabling. */
  async tick(at: Date = this.now()): Promise<void> {
    if (!this.enabled || this.ticking) return;
    if (!this.availability.available) return;
    const timetable = this.timetable;
    const periods = this.periods;
    if (!timetable || !periods?.length) return;

    this.ticking = true;
    try {
      const day = dateKey(at);
      if (day !== this.handledDay) {
        this.handledDay = day;
        this.handled.clear();
      }
      const week = academicWeek(timetable.startDate, at);
      const weekday = at.getDay() || 7;
      const due: DueReminder[] = [];
      for (const course of timetable.courses) {
        if (course.day !== weekday || !course.weeks.includes(week)) continue;
        const time = sectionTime(periods, course);
        if (!time) continue;
        const start = clockToday(at, time.start);
        if (!start) continue;
        const delta = start.getTime() - at.getTime();
        // Negative means today's section already began; do not remind late.
        if (delta < 0 || delta > this.leadMinutes * 60_000) continue;
        const key = reminderKey(course, day, time.start);
        if (this.handled.has(key)) continue;
        due.push({
          course,
          start: time.start,
          minutes: Math.max(0, Math.round(delta / 60_000)),
          key,
        });
      }
      due.sort((a, b) => a.start.localeCompare(b.start));
      for (const item of due) {
        // Mark first: one attempt per occurrence, even when delivery fails.
        this.handled.add(item.key);
        try {
          await this.send(reminderText(item.course, item.start, item.minutes), item.key);
          this.sent = { key: item.key, at: new Date() };
          this.error = null;
        } catch (error) {
          this.error = error instanceof Error ? error.message : String(error);
          this.onError?.(error);
        }
      }
    } finally {
      this.ticking = false;
    }
  }

  private async send(text: string, key: string): Promise<void> {
    if (this.injectedNotify) {
      await this.injectedNotify(text, key);
      return;
    }
    await bridge.petPushNotification('class', text, key);
  }

  private stopTimer(): void {
    if (this.timer) {
      clearInterval(this.timer);
      this.timer = undefined;
    }
  }
}
