import { describe, expect, it } from 'vitest';
import { groupFor, standardScore, standardTotal } from './fitnessStandards';

const realItems = [
  { key: 'bmi', score: '175cm/57.1kg' },
  { key: 'vc', score: '5471' },
  { key: 'jump', score: '227.0' },
  { key: 'sit_and_reach', score: '13.5' },
  { key: 'pull_and_sit', score: '6' },
  { key: '50m', score: '6.6' },
  { key: 'run', score: "3'17''" },
];

describe('fitness standards', () => {
  it('scores the real male upper-class sample', () => {
    expect(standardScore('bmi', '175cm/57.1kg', '男', 'upper').score).toBe(100);
    expect(standardScore('vc', '5471', '男', 'upper').score).toBe(100);
    expect(standardScore('jump', '227.0', '男', 'upper').score).toBe(68);
    expect(standardScore('sit_and_reach', '13.5', '男', 'upper').score).toBe(72);
    expect(standardScore('pull_and_sit', '6', '男', 'upper').score).toBe(10);
    expect(standardScore('50m', '6.6', '男', 'upper').score).toBe(100);
    expect(standardScore('run', "3'17''", '男', 'upper').score).toBe(95);
    const total = standardTotal(realItems, '男', 'upper');
    expect(total.counted).toBe(7);
    expect(total.score).toBeCloseTo(84.0, 1);
    expect(total.grade).toBe('良好');
  });

  it('uses the female table and lower-is-better events', () => {
    expect(standardScore('vc', '3400', '女', 'lower').score).toBe(100);
    expect(standardScore('50m', '7.5', '女', 'lower').score).toBe(100);
    expect(standardScore('run', "3'18''", '女', 'lower').score).toBe(100);
    expect(standardScore('pull_and_sit', '56', '女', 'lower').score).toBe(100);
    expect(standardScore('run', "4'34''", '女', 'lower').score).toBe(60);
    expect(standardScore('run', "9'00''", '女', 'lower').score).toBe(0);
  });

  it('maps a 2024 cohort to the upper-class table', () => {
    expect(groupFor('2024', 2026)).toBe('upper');
    expect(groupFor('2025', 2026)).toBe('lower');
    expect(groupFor('2026', 2026)).toBe('lower');
  });
});
