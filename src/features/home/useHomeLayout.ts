import { ref, watch } from 'vue';
import type { SpatialPalette } from '../../components/spatial/SpatialCanvas.vue';
import type { CalendarMarkStyle } from './homeModel';

export type HomeLayoutMode = 'spatial' | 'classic';

export type SpatialWidgetId =
  | 'nav'
  | 'art'
  | 'hero'
  | 'dock'
  | 'actions'
  | 'clock'
  | 'calendar'
  | 'todayAgenda'
  | 'nextCourse'
  | 'urgentDdl'
  | 'semesterBar'
  | 'noticeOrb';

export interface SpatialWidgetConfig {
  id: SpatialWidgetId;
  name: string;
  description: string;
  enabled: boolean;
  x: number;
  y: number;
  order: number;
}

export const DEFAULT_SPATIAL_WIDGETS: SpatialWidgetConfig[] = [
  {
    id: 'nav',
    name: '悬浮导航卡',
    description: '主页、畅行校园、课程表、社区与工作台',
    enabled: true,
    x: -446,
    y: -270,
    order: 1,
  },
  {
    id: 'art',
    name: '校园氛围画框',
    description: '展示壁纸或交大季节氛围卡',
    enabled: true,
    x: -155,
    y: -332,
    order: 0,
  },
  {
    id: 'hero',
    name: '头像与问候主角',
    description: '居中用户头像与时段问候语',
    enabled: true,
    x: -155,
    y: -172,
    order: 2,
  },
  {
    id: 'dock',
    name: '悬空功能图标排',
    description: '高频校园插件彩色快捷图标',
    enabled: true,
    x: -170,
    y: 98,
    order: 4,
  },
  {
    id: 'actions',
    name: 'Agent 与编辑入口',
    description: '快捷唤起 Agent 与白板排布',
    enabled: true,
    x: 186,
    y: -312,
    order: 1,
  },
  {
    id: 'clock',
    name: '数码管电子钟',
    description: 'SVG 7 段数码管实时时钟',
    enabled: true,
    x: 186,
    y: -258,
    order: 3,
  },
  {
    id: 'calendar',
    name: '极简待办月历',
    description: '区分课程、作业与考试，悬浮弹出当日气泡',
    enabled: true,
    x: 186,
    y: -136,
    order: 5,
  },
  {
    id: 'todayAgenda',
    name: '常驻今日日程卡',
    description: '紧贴月历下方，常驻展示今天的课表与待办',
    enabled: true,
    x: 186,
    y: 182,
    order: 6,
  },
  {
    id: 'nextCourse',
    name: '今日课程小卡',
    description: '展示下一节待上课程',
    enabled: true,
    x: -468,
    y: 122,
    order: 7,
  },
  {
    id: 'urgentDdl',
    name: '最近待办小卡',
    description: '思源学堂最紧急作业或考试倒计时',
    enabled: true,
    x: -214,
    y: 172,
    order: 8,
  },
  {
    id: 'semesterBar',
    name: '学期进度条',
    description: '当前教学周进度与一键刷新',
    enabled: true,
    x: -214,
    y: 290,
    order: 9,
  },
  {
    id: 'noticeOrb',
    name: '教务通知浮球',
    description: '教务处通知数量与点击速览',
    enabled: true,
    x: 68,
    y: 294,
    order: 10,
  },
];

const LEGACY_STORAGE_KEY = 'xjtu-launcher:home-spatial:v1';
const STORAGE_KEY = 'xjtu-launcher:home-spatial:v2';

interface StoredLayout {
  mode?: HomeLayoutMode;
  palette?: SpatialPalette;
  markStyle?: CalendarMarkStyle;
  widgets?: Record<string, { enabled: boolean; x: number; y: number }>;
}

function readStored(): { current: StoredLayout | null; legacy: StoredLayout | null } {
  if (typeof localStorage === 'undefined') return { current: null, legacy: null };
  let current: StoredLayout | null = null;
  let legacy: StoredLayout | null = null;
  try {
    current = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null') as StoredLayout | null;
  } catch {
    current = null;
  }
  if (!current) {
    try {
      legacy = JSON.parse(
        localStorage.getItem(LEGACY_STORAGE_KEY) ?? 'null',
      ) as StoredLayout | null;
    } catch {
      legacy = null;
    }
  }
  return { current, legacy };
}

const { current: initial, legacy: legacyInitial } = readStored();
const prefSource = initial ?? legacyInitial;

/** Shared module-level reactive mode so App.vue hides the fixed sidebar only on spatial Home. */
export const homeLayoutMode = ref<HomeLayoutMode>(
  prefSource?.mode === 'classic' ? 'classic' : 'spatial',
);

export const spatialPalette = ref<SpatialPalette>(
  prefSource?.palette && ['sky', 'mint', 'sakura', 'ginkgo', 'dark'].includes(prefSource.palette)
    ? prefSource.palette
    : 'sky',
);

export const calendarMarkStyle = ref<CalendarMarkStyle>(
  prefSource?.markStyle && ['dots', 'count', 'tint'].includes(prefSource.markStyle)
    ? prefSource.markStyle
    : 'dots',
);

export const spatialWidgets = ref<SpatialWidgetConfig[]>(
  DEFAULT_SPATIAL_WIDGETS.map((def) => {
    const saved = initial?.widgets?.[def.id];
    return saved ? { ...def, enabled: saved.enabled, x: saved.x, y: saved.y } : { ...def };
  }),
);

function persist() {
  if (typeof localStorage === 'undefined') return;
  const widgets: Record<string, { enabled: boolean; x: number; y: number }> = {};
  for (const w of spatialWidgets.value) {
    widgets[w.id] = { enabled: w.enabled, x: Math.round(w.x), y: Math.round(w.y) };
  }
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({
        mode: homeLayoutMode.value,
        palette: spatialPalette.value,
        markStyle: calendarMarkStyle.value,
        widgets,
      }),
    );
  } catch {
    // Storage quota/privacy errors leave the session working in memory.
  }
}

let persistTimer: ReturnType<typeof setTimeout> | undefined;

function schedulePersist() {
  if (persistTimer) clearTimeout(persistTimer);
  persistTimer = setTimeout(() => {
    persistTimer = undefined;
    persist();
  }, 120);
}

watch([homeLayoutMode, spatialPalette, calendarMarkStyle], persist);
watch(spatialWidgets, schedulePersist, { deep: true });

export function moveSpatialWidget(id: SpatialWidgetId, coords: { x: number; y: number }) {
  const target = spatialWidgets.value.find((w) => w.id === id);
  if (!target) return;
  target.x = coords.x;
  target.y = coords.y;
}

export function toggleSpatialWidget(id: SpatialWidgetId) {
  const target = spatialWidgets.value.find((w) => w.id === id);
  if (!target) return;
  target.enabled = !target.enabled;
}

export function resetSpatialLayout() {
  spatialPalette.value = 'sky';
  calendarMarkStyle.value = 'dots';
  spatialWidgets.value = DEFAULT_SPATIAL_WIDGETS.map((def) => ({ ...def }));
  if (typeof localStorage !== 'undefined') {
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch {
      // ignore
    }
  }
}
