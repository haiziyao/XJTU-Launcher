/**
 * 《国家学生体质健康标准（2014 年修订）》大学组单项评分。
 *
 * 体育平台只返回原始测量值和等级，没有返回换算分；这里按国家标准表计算
 * 0–100 分，用于页面进度条。表格来自高校公开的 2014 修订版评分表。
 *
 * 注意：这是“按国家标准估算”，最终成绩以学校系统为准。加分项未计入。
 */

export type FitnessSex = '男' | '女';
export type FitnessGroup = 'lower' | 'upper';

interface Band {
  score: number;
  value: number;
}

const SCORES = [100, 95, 90, 85, 80, 78, 76, 74, 72, 70, 68, 66, 64, 62, 60, 50, 40, 30, 20, 10];

function bands(values: number[]): Band[] {
  return values.map((value, index) => ({ score: SCORES[index] ?? 0, value }));
}

/** Pull-up / sit-up rows only exist at these scores in the standard. */
const PULL_SCORES = [100, 95, 90, 85, 80, 76, 72, 68, 64, 60, 50, 40, 30, 20, 10];
function pullBands(values: number[]): Band[] {
  return values.map((value, index) => ({ score: PULL_SCORES[index] ?? 0, value }));
}

/** `m'ss''` → seconds. */
function runSeconds(text: string): number | null {
  const match = /(\d+)\s*['′’]\s*(\d+)/.exec(text) ?? /(\d+)\s*:\s*(\d+)/.exec(text);
  if (!match) return null;
  const minutes = Number(match[1]);
  const seconds = Number(match[2]);
  if (!Number.isFinite(minutes) || !Number.isFinite(seconds)) return null;
  return minutes * 60 + seconds;
}

const MALE_LOWER = {
  vc: bands([
    5040, 4920, 4800, 4550, 4300, 4180, 4060, 3940, 3820, 3700, 3580, 3460, 3340, 3220, 3100, 2940,
    2780, 2620, 2460, 2300,
  ]),
  '50m': bands([
    6.7, 6.8, 6.9, 7.0, 7.1, 7.3, 7.5, 7.7, 7.9, 8.1, 8.3, 8.5, 8.7, 8.9, 9.1, 9.3, 9.5, 9.7, 9.9,
    10.1,
  ]),
  sit_and_reach: bands([
    24.9, 23.1, 21.3, 19.5, 17.7, 16.3, 14.9, 13.5, 12.1, 10.7, 9.3, 7.9, 6.5, 5.1, 3.7, 2.7, 1.7,
    0.7, -0.3, -1.3,
  ]),
  jump: bands([
    273, 268, 263, 256, 248, 244, 240, 236, 232, 228, 224, 220, 216, 212, 208, 203, 198, 193, 188,
    183,
  ]),
  pull_and_sit: pullBands([19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5]),
  run: bands([
    197, 202, 207, 214, 222, 227, 232, 237, 242, 247, 252, 257, 262, 267, 272, 292, 312, 332, 352,
    372,
  ]),
};

const MALE_UPPER = {
  vc: bands([
    5140, 5020, 4900, 4650, 4400, 4280, 4160, 4040, 3920, 3800, 3680, 3560, 3440, 3320, 3200, 3030,
    2860, 2690, 2520, 2350,
  ]),
  '50m': bands([
    6.6, 6.7, 6.8, 6.9, 7.0, 7.2, 7.4, 7.6, 7.8, 8.0, 8.2, 8.4, 8.6, 8.8, 9.0, 9.2, 9.4, 9.6, 9.8,
    10.0,
  ]),
  sit_and_reach: bands([
    25.1, 23.3, 21.5, 19.9, 18.2, 16.8, 15.4, 14.0, 12.6, 11.2, 9.8, 8.4, 7.0, 5.6, 4.2, 3.2, 2.2,
    1.2, 0.2, -0.8,
  ]),
  jump: bands([
    275, 270, 265, 258, 250, 246, 242, 238, 234, 230, 226, 222, 218, 214, 210, 205, 200, 195, 190,
    185,
  ]),
  pull_and_sit: pullBands([20, 19, 18, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6]),
  run: bands([
    195, 200, 205, 212, 220, 225, 230, 235, 240, 245, 250, 255, 260, 265, 270, 290, 310, 330, 350,
    370,
  ]),
};

const FEMALE_LOWER = {
  vc: bands([
    3400, 3350, 3300, 3150, 3000, 2900, 2800, 2700, 2600, 2500, 2400, 2300, 2200, 2100, 2000, 1960,
    1920, 1880, 1840, 1800,
  ]),
  '50m': bands([
    7.5, 7.6, 7.7, 8.0, 8.3, 8.5, 8.7, 8.9, 9.1, 9.3, 9.5, 9.7, 9.9, 10.1, 10.3, 10.5, 10.7, 10.9,
    11.1, 11.3,
  ]),
  sit_and_reach: bands([
    25.8, 24.0, 22.2, 20.6, 19.0, 17.7, 16.4, 15.1, 13.8, 12.5, 11.2, 9.9, 8.6, 7.3, 6.0, 5.2, 4.4,
    3.6, 2.8, 2.0,
  ]),
  jump: bands([
    207, 201, 195, 188, 181, 178, 175, 172, 169, 166, 163, 160, 157, 154, 151, 146, 141, 136, 131,
    126,
  ]),
  pull_and_sit: bands([
    56, 54, 52, 49, 46, 44, 42, 40, 38, 36, 34, 32, 30, 28, 26, 24, 22, 20, 18, 16,
  ]),
  run: bands([
    198, 204, 210, 217, 224, 229, 234, 239, 244, 249, 254, 259, 264, 269, 274, 284, 294, 304, 314,
    324,
  ]),
};

const FEMALE_UPPER = {
  vc: bands([
    3450, 3400, 3350, 3200, 3050, 2950, 2850, 2750, 2650, 2550, 2450, 2350, 2250, 2150, 2050, 2010,
    1970, 1930, 1890, 1850,
  ]),
  '50m': bands([
    7.4, 7.5, 7.6, 7.9, 8.2, 8.4, 8.6, 8.8, 9.0, 9.2, 9.4, 9.6, 9.8, 10.0, 10.2, 10.4, 10.6, 10.8,
    11.0, 11.2,
  ]),
  sit_and_reach: bands([
    26.3, 24.4, 22.4, 21.0, 19.5, 18.2, 16.9, 15.6, 14.3, 13.0, 11.7, 10.4, 9.1, 7.8, 6.5, 5.7, 4.9,
    4.1, 3.3, 2.5,
  ]),
  jump: bands([
    208, 202, 196, 189, 182, 179, 176, 173, 170, 167, 164, 161, 158, 155, 152, 147, 142, 137, 132,
    127,
  ]),
  pull_and_sit: bands([
    57, 55, 53, 50, 47, 45, 43, 41, 39, 37, 35, 33, 31, 29, 27, 25, 23, 21, 19, 17,
  ]),
  run: bands([
    196, 202, 208, 215, 222, 227, 232, 237, 242, 247, 252, 257, 262, 267, 272, 282, 292, 302, 312,
    322,
  ]),
};

const TABLES: Record<FitnessSex, Record<FitnessGroup, typeof MALE_LOWER>> = {
  男: { lower: MALE_LOWER, upper: MALE_UPPER },
  女: { lower: FEMALE_LOWER, upper: FEMALE_UPPER },
};

const WEIGHTS: Record<string, number> = {
  bmi: 15,
  vc: 15,
  '50m': 20,
  sit_and_reach: 10,
  jump: 10,
  pull_and_sit: 10,
  run: 20,
};

/** Higher-is-better items; `50m` and `run` are lower-is-better. */
const LOWER_IS_BETTER = new Set(['50m', 'run']);

function lookup(list: Band[], value: number, lowerIsBetter: boolean): number {
  for (const band of list) {
    if (lowerIsBetter ? value <= band.value : value >= band.value) {
      return band.score;
    }
  }
  return 0;
}

function bmiScore(sex: FitnessSex, bmi: number): number {
  const low = sex === '男' ? 17.8 : 17.1;
  const normalLow = sex === '男' ? 17.9 : 17.2;
  if (bmi <= low) return 80;
  if (bmi < normalLow) return 80;
  if (bmi <= 23.9) return 100;
  if (bmi <= 27.9) return 80;
  return 60;
}

export interface StandardScore {
  /** 0–100, or null when the raw value cannot be parsed. */
  score: number | null;
  /** Parsed value used for the lookup (BMI is computed). */
  value: number | null;
  label: string;
}

/** Parse the platform's raw text into the number the standard uses. */
export function parseRaw(key: string, text: string): number | null {
  const raw = text.trim();
  if (!raw) return null;
  if (key === 'bmi') {
    const match = /(\d+(?:\.\d+)?)\s*cm\s*\/\s*(\d+(?:\.\d+)?)\s*kg/i.exec(raw);
    if (!match) return null;
    const height = Number(match[1]);
    const weight = Number(match[2]);
    if (!height || !weight) return null;
    return weight / (height / 100) ** 2;
  }
  if (key === 'run') return runSeconds(raw);
  const value = Number.parseFloat(raw);
  return Number.isFinite(value) ? value : null;
}

export function standardScore(
  key: string,
  raw: string,
  sex: FitnessSex,
  group: FitnessGroup,
): StandardScore {
  const value = parseRaw(key, raw);
  if (value == null) return { score: null, value: null, label: '未识别' };
  if (key === 'bmi') {
    const score = bmiScore(sex, value);
    return { score, value, label: `BMI ${value.toFixed(1)}` };
  }
  const table = TABLES[sex][group] as Record<string, Band[]>;
  const list = table[key];
  if (!list) return { score: null, value, label: '无标准' };
  return {
    score: lookup(list, value, LOWER_IS_BETTER.has(key)),
    value,
    label: raw,
  };
}

export function gradeOf(score: number): string {
  if (score >= 90) return '优秀';
  if (score >= 80) return '良好';
  if (score >= 60) return '及格';
  return '不及格';
}

/** Weighted total over the items that could be parsed. */
export function standardTotal(
  items: { key: string; score: string }[],
  sex: FitnessSex,
  group: FitnessGroup,
): { score: number; grade: string; counted: number } {
  let total = 0;
  let weight = 0;
  let counted = 0;
  for (const item of items) {
    const parsed = standardScore(item.key, item.score, sex, group);
    if (parsed.score == null) continue;
    const itemWeight = WEIGHTS[item.key] ?? 0;
    total += parsed.score * itemWeight;
    weight += itemWeight;
    counted += 1;
  }
  if (!weight) return { score: 0, grade: '未识别', counted: 0 };
  const score = Math.round((total / weight) * 10) / 10;
  return { score, grade: gradeOf(score), counted };
}

/** 2024 级在 2026–2027 学年为三年级，使用大三/大四标准。 */
export function groupFor(cohort: string | null | undefined, academicStart: number): FitnessGroup {
  const year = Number((cohort ?? '').match(/\d{4}/)?.[0]);
  if (!Number.isFinite(year)) return 'lower';
  return academicStart - year + 1 >= 3 ? 'upper' : 'lower';
}
