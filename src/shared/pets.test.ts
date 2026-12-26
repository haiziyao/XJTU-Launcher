import { describe, expect, it } from 'vitest';
import { DEFAULT_PET, normalizePet, petDisplayName, resolveAmbientPetState } from './pets';
import type { Course } from '../types';

const sampleCourse = (overrides: Partial<Course> = {}): Course => ({
  name: '高等数学',
  teacher: '王老师',
  location: '中二1200',
  day: 1,
  start: 1,
  end: 2,
  weeks: [1, 2, 3],
  ...overrides,
});

describe('pets helpers', () => {
  it('normalizes known and unknown pet ids', () => {
    expect(normalizePet('anan')).toBe('anan');
    expect(normalizePet('unknown')).toBe(DEFAULT_PET);
    expect(normalizePet(null)).toBe(DEFAULT_PET);
    expect(petDisplayName('tongtong')).toBe('彤彤');
  });

  it('prioritizes updateReady over all other ambient states', () => {
    expect(
      resolveAmbientPetState({
        hour: 23,
        updateReady: true,
        todayCourses: [sampleCourse()],
        lastNetworkTone: 'vpn',
      }),
    ).toEqual({ state: 'update', message: '发现新版本可更新' });
  });

  it('enters sleepy state late at night and early morning', () => {
    expect(
      resolveAmbientPetState({
        hour: 23,
        updateReady: false,
        todayCourses: [sampleCourse()],
        lastNetworkTone: 'vpn',
      }),
    ).toEqual({ state: 'sleepy', message: '夜深了，打盹中' });

    expect(
      resolveAmbientPetState({
        hour: 5,
        updateReady: false,
        todayCourses: [],
        lastNetworkTone: null,
      }).state,
    ).toBe('sleepy');
  });

  it('shows honest course info during daytime when courses exist today', () => {
    expect(
      resolveAmbientPetState({
        hour: 10,
        updateReady: false,
        todayCourses: [sampleCourse({ name: '线性代数', start: 3, end: 4 })],
        lastNetworkTone: 'campus',
      }),
    ).toEqual({ state: 'classSoon', message: '今日有课 · 线性代数（第3-4节）' });

    expect(
      resolveAmbientPetState({
        hour: 14,
        updateReady: false,
        todayCourses: [
          sampleCourse({ name: '高等数学', start: 1, end: 2 }),
          sampleCourse({ name: '大学物理', start: 5, end: 6 }),
        ],
        lastNetworkTone: 'campus',
      }),
    ).toEqual({ state: 'classSoon', message: '今日 2 节课 · 高等数学等' });
  });

  it('shows vpn ambient state when on WebVPN without higher-priority signals', () => {
    expect(
      resolveAmbientPetState({
        hour: 15,
        updateReady: false,
        todayCourses: [],
        lastNetworkTone: 'vpn',
      }),
    ).toEqual({ state: 'vpn', message: '已通过 WebVPN 连通' });
  });

  it('falls back to idle with empty message when no ambient signal applies', () => {
    expect(
      resolveAmbientPetState({
        hour: 15,
        updateReady: false,
        todayCourses: [],
        lastNetworkTone: 'campus',
      }),
    ).toEqual({ state: 'idle', message: '' });
  });
});
