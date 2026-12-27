<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, toRef, watch } from 'vue';
import { AnimatePresence, Motion } from 'motion-v';
import {
  PhArrowsClockwise,
  PhBellRinging,
  PhBriefcase,
  PhCalendarDots,
  PhCaretLeft,
  PhCaretRight,
  PhChatsCircle,
  PhCircleNotch,
  PhCompass,
  PhGearSix,
  PhGraduationCap,
  PhHouse,
  PhSlidersHorizontal,
  PhSparkle,
  PhSquaresFour,
  PhUserCircle,
  PhX,
} from '@phosphor-icons/vue';
import SpatialCanvas, { type SpatialPalette } from '../../components/spatial/SpatialCanvas.vue';
import SpatialAppIcon from '../../components/spatial/SpatialAppIcon.vue';
import FloatingCard from '../../components/spatial/FloatingCard.vue';
import SegmentClock from '../../components/spatial/SegmentClock.vue';
import '../../components/spatial/spatial.css';
import UiAvatar from '../../components/ui/UiAvatar.vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiIconButton from '../../components/ui/UiIconButton.vue';
import UiSwitch from '../../components/ui/UiSwitch.vue';
import SegmentedTabs from '../../components/ui/SegmentedTabs.vue';
import { macNative } from '../../shared/bridge';
import { entryIcon } from '../../shared/icons';
import { campusLastSection } from '../campus/campusNav';
import type {
  AccountStatus,
  AppConfig,
  CampusNotice,
  CampusNoticeBoard,
  Course,
  Plugin,
  Timetable,
} from '../../types';
import {
  buildCalendarMonth,
  buildSpatialDock,
  classifyCalendarDay,
  computeSemesterProgress,
  localDateKey,
  resolveGreeting,
  selectUrgentDeadline,
  type CalendarMarkStyle,
  type SpatialDockItem,
} from './homeModel';
import { useHomeData } from './useHomeData';
import { placeSpatialWidget, spatialPositions } from './spatialLayout';
import HomeGuide from './HomeGuide.vue';
import {
  calendarMarkStyle,
  homeLayoutMode,
  moveSpatialWidget,
  resetSpatialLayout,
  spatialPalette,
  spatialWidgets,
  toggleSpatialWidget,
  type SpatialWidgetId,
} from './useHomeLayout';

const props = defineProps<{
  config: AppConfig;
  plugins: Plugin[];
  account: AccountStatus;
  connected: boolean;
  displayName: string;
  avatar: string | null | undefined;
  now: Date;
  timetable: Timetable | null;
  hasTimetable: boolean;
  timetableEnabled: boolean;
  courses: Course[];
  notices: CampusNoticeBoard | null;
  noticesLoading: boolean;
  noticesError: string;
  loading: boolean;
  error: string;
  saving: boolean;
}>();

const emit = defineEmits<{
  link: [url: string];
  refresh: [];
  refreshNotices: [];
  account: [];
  open: [id: string];
}>();

const accountRef = toRef(props, 'account');
const nowRef = toRef(props, 'now');
const { todos, todosLoading, todosError, exams, examsLoading, refreshAll } = useHomeData(
  accountRef,
  nowRef,
);

const editing = ref(false);
const menuTrigger = ref<HTMLButtonElement | null>(null);
const settingsTrigger = ref<HTMLButtonElement | null>(null);
const menuOffscreen = ref(false);
const needsSettings = computed(() => !widgetOf('actions').enabled || menuOffscreen.value);
const noticePopoverOpen = ref(false);
const noticeFilter = ref('all');
const hoveredDateKey = ref<string | null>(null);
const calCardRef = ref<HTMLElement | null>(null);
const deadlineRef = ref<HTMLElement | null>(null);
const dockRef = ref<HTMLElement | null>(null);
const stageRef = ref<HTMLElement | null>(null);
const boardWidth = ref(window.innerWidth);
const boardHeight = ref(window.innerHeight);
const calendarHeight = ref(0);
const deadlineHeight = ref(0);
const dockWidth = ref(0);
const stageScale = ref(1);
const bubblePos = ref({ left: 8, bottom: 180, arrowLeft: 136 });
const viewYear = ref(props.now.getFullYear());
const viewMonth = ref(props.now.getMonth() + 1);
const prefersReducedMotion = ref(false);
const osDark = ref(false);

let reducedMedia: MediaQueryList | undefined;
let darkMedia: MediaQueryList | undefined;
let calendarCloseTimer: ReturnType<typeof setTimeout> | undefined;

function syncMediaQueries() {
  if (reducedMedia) prefersReducedMotion.value = reducedMedia.matches;
  if (darkMedia) osDark.value = darkMedia.matches;
}

function cardHeight(content: HTMLElement | null) {
  // The computed border-box preserves fractional pixels and excludes hover/editor transforms.
  const card = content?.parentElement;
  return card ? parseFloat(getComputedStyle(card).height) || 0 : 0;
}

function measureBoard() {
  boardWidth.value = window.innerWidth;
  boardHeight.value = window.innerHeight;
  calendarHeight.value = cardHeight(calCardRef.value);
  deadlineHeight.value = cardHeight(deadlineRef.value);
  dockWidth.value = dockRef.value?.offsetWidth ?? 0;
  const available = stageRef.value?.clientWidth || boardWidth.value;
  stageScale.value = Math.min(1, available / boardWidth.value);
}

watch(
  [stageRef, calCardRef, dockRef, deadlineRef],
  (elements, _, onCleanup) => {
    measureBoard();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(measureBoard);
    for (const element of elements) {
      if (element) observer.observe(element);
    }
    onCleanup(() => observer.disconnect());
  },
  { flush: 'post' },
);

onMounted(() => {
  if (typeof window !== 'undefined' && window.matchMedia) {
    reducedMedia = window.matchMedia('(prefers-reduced-motion: reduce)');
    darkMedia = window.matchMedia('(prefers-color-scheme: dark)');
    syncMediaQueries();
    reducedMedia.addEventListener?.('change', syncMediaQueries);
    darkMedia.addEventListener?.('change', syncMediaQueries);
  }
  window.addEventListener('keydown', onKeyDown);
  window.addEventListener('resize', measureBoard);
});

onBeforeUnmount(() => {
  reducedMedia?.removeEventListener?.('change', syncMediaQueries);
  darkMedia?.removeEventListener?.('change', syncMediaQueries);
  window.removeEventListener('keydown', onKeyDown);
  window.removeEventListener('resize', measureBoard);
  if (calendarCloseTimer) clearTimeout(calendarCloseTimer);
});

function onKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    if (hoveredDateKey.value) hoveredDateKey.value = null;
    else if (noticePopoverOpen.value) noticePopoverOpen.value = false;
    else if (editing.value) editing.value = false;
  }
}

watch(editing, (isEditing) => {
  if (isEditing) {
    cancelCalendarClose();
    hoveredDateKey.value = null;
  }
});

// Dragging the actions card or shrinking the window can put the only exit out of reach.
watch(menuTrigger, (button, _, onCleanup) => {
  menuOffscreen.value = false;
  if (!button || typeof IntersectionObserver === 'undefined') return;
  const observer = new IntersectionObserver(
    (entries) => {
      const entry = entries.at(-1);
      if (entry && menuTrigger.value === button)
        menuOffscreen.value = entry.intersectionRatio < 0.5;
    },
    { threshold: 0.5 },
  );
  observer.observe(button);
  onCleanup(() => observer.disconnect());
});

const reducedMotion = computed(() => props.config.reduceMotion || prefersReducedMotion.value);
const isDarkCanvas = computed(() => spatialPalette.value === 'dark' || osDark.value);
const positions = computed(() =>
  spatialPositions(
    boardWidth.value,
    boardHeight.value,
    calendarHeight.value,
    dockWidth.value,
    deadlineHeight.value,
  ),
);
const widgetMap = computed(
  () =>
    new Map(
      spatialWidgets.value.map(
        (w) => [w.id, placeSpatialWidget(w, positions.value[w.id])] as const,
      ),
    ),
);
const widgetOf = (id: SpatialWidgetId) => widgetMap.value.get(id)!;
const agendaMaxHeight = computed(() => boardHeight.value / 2 - positions.value.todayAgenda.y - 18);

const sections = computed(() => new Set(props.config.homeSections));
const showGreeting = computed(() => sections.value.has('greeting'));
const showClock = computed(() => sections.value.has('clock'));
const showCourses = computed(() => sections.value.has('timetable') && props.timetableEnabled);
const showNotices = computed(() => sections.value.has('notices'));

const greeting = computed(() =>
  resolveGreeting(props.now, props.displayName, props.config.greeting),
);

const avatarInitial = computed(() => {
  const clean = props.displayName.trim();
  return clean ? clean.slice(0, 1).toUpperCase() : '';
});

const overdueTodoCount = computed(
  () =>
    todos.value.filter(
      (item) =>
        item.state === 'overdue' || (item.dueAt != null && item.dueAt < props.now.getTime()),
    ).length,
);

const dockItems = computed(() =>
  buildSpatialDock(props.plugins, props.config, {
    todayCourseCount: props.hasTimetable ? props.courses.length : 0,
    todoCount: todos.value.length,
    overdueTodoCount: overdueTodoCount.value,
  }),
);

const navEntries = computed(() => {
  const disabled = new Set(props.config.disabledPlugins);
  const items: { id: string; title: string; iconName: string; icon: typeof PhHouse }[] = [
    { id: 'home', title: '主页概览', iconName: 'nav.home', icon: PhHouse },
  ];
  if (!disabled.has('cn.xjtu.campus')) {
    items.push({
      id: 'cn.xjtu.campus',
      title: '畅行校园',
      iconName: 'plugin.cn.xjtu.campus',
      icon: PhCompass,
    });
  }
  if (!disabled.has('cn.xjtu.timetable')) {
    items.push({
      id: 'cn.xjtu.timetable',
      title: '课程表',
      iconName: 'plugin.cn.xjtu.timetable',
      icon: PhCalendarDots,
    });
  }
  items.push(
    { id: 'community', title: '社区广场', iconName: 'nav.community', icon: PhChatsCircle },
    { id: 'workbench', title: '工作台', iconName: 'nav.workbench', icon: PhBriefcase },
  );
  return items;
});

/** Recompute the month grid at minute resolution rather than every second tick. */
const calendarMinuteStamp = computed(() => Math.floor(props.now.getTime() / 60_000) * 60_000);

const calendarCells = computed(() =>
  buildCalendarMonth(viewYear.value, viewMonth.value, {
    now: new Date(calendarMinuteStamp.value),
    timetable: props.timetable,
    timetableEnabled: props.timetableEnabled,
    todos: todos.value,
    exams: exams.value,
  }),
);

const isViewingCurrentMonth = computed(
  () => viewYear.value === props.now.getFullYear() && viewMonth.value === props.now.getMonth() + 1,
);

const WEEKDAYS_SHORT = ['一', '二', '三', '四', '五', '六', '日'];
const WEEKDAYS_FULL = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];
const todayWeekdayMon = computed(() => (props.now.getDay() + 6) % 7);

const calendarHeading = computed(() => {
  if (isViewingCurrentMonth.value) {
    return `${props.now.getFullYear()}/${props.now.getMonth() + 1}/${props.now.getDate()} ${WEEKDAYS_FULL[props.now.getDay()]}`;
  }
  return `${viewYear.value} 年 ${viewMonth.value} 月`;
});

const hoveredCell = computed(
  () => calendarCells.value.find((cell) => cell.dateKey === hoveredDateKey.value) ?? null,
);

const hoveredWeekdayLabel = computed(() => {
  const cell = hoveredCell.value;
  if (!cell) return '';
  const d = new Date(cell.year, cell.month - 1, cell.day);
  return WEEKDAYS_FULL[d.getDay()];
});

/** Persistent Today Agenda independent of which month the calendar is currently browsing. */
const todayAgenda = computed(() => {
  const todayDate = new Date(calendarMinuteStamp.value);
  const todayKey = localDateKey(todayDate);
  const todayCourses = props.hasTimetable && props.timetableEnabled ? props.courses : [];
  const todayTodos = todos.value
    .filter((item) => item.dueDateKey === todayKey)
    .slice()
    .sort((a, b) => (a.dueAt ?? Infinity) - (b.dueAt ?? Infinity));
  const todayExams = exams.value
    .filter((exam) => {
      if (exam.start == null) return false;
      const d = new Date(exam.start);
      return localDateKey(d) === todayKey;
    })
    .slice()
    .sort((a, b) => (a.start ?? Infinity) - (b.start ?? Infinity));
  const marks = classifyCalendarDay({
    courses: todayCourses,
    todos: todayTodos,
    exams: todayExams,
    nowStamp: calendarMinuteStamp.value,
  });
  return {
    dateLabel: `${todayDate.getMonth() + 1}月${todayDate.getDate()}日 ${WEEKDAYS_FULL[todayDate.getDay()]}`,
    courses: todayCourses,
    todos: todayTodos,
    exams: todayExams,
    marks,
  };
});

function cancelCalendarClose() {
  if (calendarCloseTimer) {
    clearTimeout(calendarCloseTimer);
    calendarCloseTimer = undefined;
  }
}

function scheduleCalendarClose(delay = 170) {
  cancelCalendarClose();
  calendarCloseTimer = setTimeout(() => {
    hoveredDateKey.value = null;
    calendarCloseTimer = undefined;
  }, delay);
}

const BUBBLE_WIDTH = 272;

function updateBubblePosition(cellEl: HTMLElement | null) {
  const calEl = calCardRef.value;
  if (!calEl || !cellEl) return;
  const calRect = calEl.getBoundingClientRect();
  const cellRect = cellEl.getBoundingClientRect();
  if (!calRect.width || !calRect.height) return;
  const centerX = cellRect.left - calRect.left + cellRect.width / 2;
  const topY = cellRect.top - calRect.top;
  const left = Math.max(
    -18,
    Math.min(calRect.width - BUBBLE_WIDTH + 18, centerX - BUBBLE_WIDTH / 2),
  );
  const arrowLeft = Math.max(22, Math.min(BUBBLE_WIDTH - 22, centerX - left));
  const bottom = calRect.height - topY + 10;
  bubblePos.value = { left, bottom, arrowLeft };
}

function onCalendarDayEnter(dateKey: string, event: Event) {
  if (editing.value) return;
  cancelCalendarClose();
  hoveredDateKey.value = dateKey;
  updateBubblePosition(event.currentTarget as HTMLElement | null);
}

function stepMonth(delta: number) {
  if (delta === 0) {
    viewYear.value = props.now.getFullYear();
    viewMonth.value = props.now.getMonth() + 1;
  } else {
    const next = new Date(viewYear.value, viewMonth.value - 1 + delta, 1);
    viewYear.value = next.getFullYear();
    viewMonth.value = next.getMonth() + 1;
  }
  cancelCalendarClose();
  hoveredDateKey.value = null;
}

const nextCourse = computed<Course | null>(() => props.courses[0] ?? null);
const urgentDeadline = computed(() => selectUrgentDeadline(todos.value, exams.value, props.now));
const semesterInfo = computed(() => computeSemesterProgress(props.timetable, props.now));
const syncing = computed(() => props.loading || todosLoading.value || examsLoading.value);

const seasonCaption = computed(() => {
  const month = props.now.getMonth() + 1;
  const season =
    month >= 3 && month <= 5
      ? '春'
      : month >= 6 && month <= 8
        ? '夏'
        : month >= 9 && month <= 11
          ? '秋'
          : '冬';
  return props.timetable?.semester
    ? `${props.timetable.semester} · 交大${season}光`
    : `${props.now.getFullYear()} · 思源${season}日`;
});

const noticeCategories = computed(() => {
  const counts = new Map<string, number>();
  for (const item of props.notices?.items ?? []) {
    const name = item.category?.trim() || '其他';
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  return [
    { id: 'all', title: `全部 ${props.notices?.items.length ?? 0}` },
    ...[...counts].map(([name, count]) => ({ id: name, title: `${name} ${count}` })),
  ];
});

const filteredNotices = computed<CampusNotice[]>(() => {
  const items = props.notices?.items ?? [];
  if (noticeFilter.value === 'all') return items;
  return items.filter((item) => (item.category?.trim() || '其他') === noticeFilter.value);
});

watch(
  () => props.notices?.items,
  () => {
    if (!noticeCategories.value.some((c) => c.id === noticeFilter.value)) {
      noticeFilter.value = 'all';
    }
  },
);

function openCampusSection(section: string) {
  campusLastSection.all = section;
  emit('open', 'cn.xjtu.campus');
}

function openDockItem(item: SpatialDockItem) {
  if (item.campusSection) {
    openCampusSection(item.campusSection);
    return;
  }
  emit('open', item.routeId);
}

function syncAllData() {
  emit('refresh');
  emit('refreshNotices');
  void refreshAll(true);
}

function onStageClick(event: MouseEvent) {
  const target = event.target as HTMLElement | null;
  if (noticePopoverOpen.value && !target?.closest('[data-notice-card]')) {
    noticePopoverOpen.value = false;
  }
}

const PALETTE_OPTIONS: { id: SpatialPalette; label: string; color: string }[] = [
  { id: 'sky', label: '晴空', color: '#1f6fe5' },
  { id: 'mint', label: '薄荷', color: '#26b5a0' },
  { id: 'sakura', label: '樱花', color: '#dc5b86' },
  { id: 'ginkgo', label: '银杏', color: '#d4821a' },
  { id: 'dark', label: '暗夜', color: '#1e293b' },
];

const MARK_TABS: { id: CalendarMarkStyle; title: string }[] = [
  { id: 'dots', title: '灵动区分·推荐' },
  { id: 'count', title: '角标数字' },
  { id: 'tint', title: '柔光底纹' },
];

const MODE_TABS = [
  { id: 'spatial', title: '灵动白板' },
  { id: 'classic', title: '经典主页' },
];
</script>

<template>
  <div
    class="spatial-root spatial-viewport"
    :class="{ 'is-drawer-open': editing }"
    :data-spatial-palette="spatialPalette"
    :data-spatial-theme="spatialPalette === 'dark' ? 'dark' : 'auto'"
    @click="onStageClick"
  >
    <SpatialCanvas
      :palette="spatialPalette"
      :dark="isDarkCanvas"
      :reduced-motion="reducedMotion"
      :hidden="!!config.wallpaper"
    />

    <div ref="stageRef" class="spatial-stage" :style="{ '--sp-stage-scale': stageScale }">
      <!-- Keep the drag strip below movable controls, even at the 640px minimum height. -->
      <div v-if="macNative" class="titlebar-drag" data-tauri-drag-region aria-hidden="true"></div>

      <!-- 1. Floating Minimalist Navigation Card -->
      <FloatingCard
        v-if="widgetOf('nav').enabled"
        id="nav"
        label="悬浮导航卡"
        :x="widgetOf('nav').x"
        :y="widgetOf('nav').y"
        :order="widgetOf('nav').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        :hover-scale="1.02"
        :removable="false"
        @move="moveSpatialWidget('nav', $event)"
      >
        <nav class="sp-nav" aria-label="主导航">
          <div class="sp-nav-brand">
            <SpatialAppIcon kind="brand" :size="28" />
            <span class="sp-brand-name">XJTU Launcher</span>
          </div>
          <div class="sp-nav-kicker">Campus</div>
          <div class="sp-nav-list">
            <button
              v-for="entry in navEntries"
              :key="entry.id"
              type="button"
              class="sp-nav-item"
              :class="{ active: entry.id === 'home' }"
              :aria-current="entry.id === 'home' ? 'page' : undefined"
              @click="entry.id !== 'home' && emit('open', entry.id)"
            >
              <img
                v-if="entryIcon(entry.iconName)"
                :src="entryIcon(entry.iconName)!"
                class="sp-nav-custom-icon"
                alt=""
              />
              <component
                :is="entry.icon"
                v-else
                :size="18"
                :weight="entry.id === 'home' ? 'fill' : 'duotone'"
                class="sp-nav-glyph"
              />
              <span>{{ entry.title }}</span>
            </button>
          </div>
          <div class="sp-nav-foot">
            <UiIconButton
              size="sm"
              label="插件中心"
              title="插件中心"
              @click="emit('open', 'market')"
            >
              <PhSquaresFour :size="16" weight="duotone" />
            </UiIconButton>
            <UiIconButton
              size="sm"
              label="应用设置"
              title="应用设置"
              @click="emit('open', 'settings')"
            >
              <PhGearSix :size="16" weight="duotone" />
            </UiIconButton>
            <UiIconButton
              size="sm"
              label="个人与账号"
              title="个人与账号"
              @click="emit('open', 'personal')"
            >
              <PhUserCircle :size="16" weight="duotone" />
            </UiIconButton>
          </div>
        </nav>
      </FloatingCard>

      <!-- 2. Scenic Frame / Wallpaper Postcard -->
      <FloatingCard
        v-if="widgetOf('art').enabled"
        id="art"
        label="校园氛围画框"
        :x="widgetOf('art').x"
        :y="widgetOf('art').y"
        :order="widgetOf('art').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        @move="moveSpatialWidget('art', $event)"
        @remove="toggleSpatialWidget('art')"
      >
        <button
          type="button"
          class="sp-art"
          title="在个人资料中更换壁纸或封面"
          @click="emit('open', 'personal')"
        >
          <img v-if="config.wallpaper" :src="config.wallpaper" alt="" class="sp-art-photo" />
          <div v-else class="sp-art-ambient">
            <span class="sp-art-orb sp-art-orb-a" aria-hidden="true" />
            <span class="sp-art-orb sp-art-orb-b" aria-hidden="true" />
            <div class="sp-art-copy">
              <span class="sp-art-eyebrow">XI'AN JIAOTONG UNIVERSITY</span>
              <strong>饮水思源</strong>
            </div>
          </div>
          <span class="sp-art-caption">{{ seasonCaption }}</span>
        </button>
      </FloatingCard>

      <!-- 3. Center Protagonist: Avatar + Time-of-Day Greeting -->
      <FloatingCard
        v-if="showGreeting && widgetOf('hero').enabled"
        id="hero"
        label="头像与问候主角"
        :x="widgetOf('hero').x"
        :y="widgetOf('hero').y"
        :order="widgetOf('hero').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        :removable="false"
        @move="moveSpatialWidget('hero', $event)"
      >
        <div class="sp-hero">
          <button
            type="button"
            class="sp-hero-avatar-btn"
            :title="connected ? '个人资料' : '登录校园账号'"
            :aria-label="connected ? '查看个人资料' : '前往登录校园账号'"
            @click="emit('open', connected ? 'personal' : 'accounts')"
          >
            <UiAvatar
              v-if="avatar"
              :src="avatar"
              :size="boardHeight <= 735 ? 66 : 82"
              :alt="displayName || '头像'"
            />
            <span v-else class="sp-hero-monogram" aria-hidden="true">
              <span v-if="avatarInitial">{{ avatarInitial }}</span>
              <PhSparkle v-else :size="30" weight="duotone" />
            </span>
          </button>
          <p class="sp-hero-line">{{ greeting.salutation }}</p>
          <h1 class="sp-hero-line" :title="greeting.accentName">
            <template v-if="greeting.accentName">
              你好，<span class="sp-hero-name">{{ greeting.accentName }}</span>
            </template>
            <template v-else> 欢迎来到 <span class="sp-hero-name">XJTU</span> </template>
          </h1>
          <p class="sp-hero-sub" :title="connected ? greeting.subline : undefined">
            {{ connected ? greeting.subline : '点击头像连接校园账号' }}
          </p>
        </div>
      </FloatingCard>

      <!-- 4. Floating Unboxed Layered Squircle App Icons -->
      <FloatingCard
        v-if="widgetOf('dock').enabled && dockItems.length"
        id="dock"
        label="悬空功能图标排"
        :x="widgetOf('dock').x"
        :y="widgetOf('dock').y"
        :order="widgetOf('dock').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        :hover-scale="1.015"
        bare
        @move="moveSpatialWidget('dock', $event)"
        @remove="toggleSpatialWidget('dock')"
      >
        <div ref="dockRef" class="sp-dock" role="navigation" aria-label="快捷功能图标">
          <Motion
            v-for="item in dockItems"
            :key="item.id"
            as="button"
            type="button"
            class="sp-dock-tile"
            :aria-label="item.badge ? `${item.label}，${item.badge}` : item.label"
            :while-hover="reducedMotion ? undefined : { y: -6, scale: 1.1 }"
            :while-press="reducedMotion ? undefined : { scale: 0.92 }"
            :transition="{ type: 'spring', stiffness: 420, damping: 22 }"
            @click="openDockItem(item)"
          >
            <SpatialAppIcon :kind="item.iconKind" :entry-name="item.iconName" :size="46" />
            <span v-if="item.badge" class="sp-dock-badge" :class="`tone-${item.badgeTone}`">
              {{ item.badge }}
            </span>
            <span class="sp-dock-tip" aria-hidden="true">
              {{ item.label }}<template v-if="item.badge"> · {{ item.badge }}</template>
            </span>
          </Motion>
        </div>
      </FloatingCard>

      <!-- 5. Top-Right Actions: Agent Capsule + Layout Edit 3x3 Dots -->
      <FloatingCard
        v-if="widgetOf('actions').enabled"
        id="actions"
        class="sp-actions-slot"
        label="Agent 与编辑入口"
        :x="widgetOf('actions').x"
        :y="widgetOf('actions').y"
        :order="widgetOf('actions').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        :hover-scale="1.02"
        bare
        @move="moveSpatialWidget('actions', $event)"
        @remove="toggleSpatialWidget('actions')"
      >
        <div class="sp-actions-row">
          <Motion
            v-if="config.agentSidebarVisible"
            as="button"
            type="button"
            class="sp-agent-pill"
            :while-hover="reducedMotion ? undefined : { y: -2, scale: 1.04 }"
            :while-press="reducedMotion ? undefined : { scale: 0.95 }"
            :transition="{ type: 'spring', stiffness: 400, damping: 22 }"
            @click="emit('open', 'agent')"
          >
            <PhSparkle :size="15" weight="fill" />
            <span>问 Agent</span>
          </Motion>
          <button
            ref="menuTrigger"
            type="button"
            class="sp-dots-trigger"
            :class="{ active: editing }"
            title="白板排布与组件设置"
            aria-label="白板排布与组件设置"
            :aria-expanded="editing"
            @click.stop="editing = !editing"
          >
            <i /><i /><i /><i /><i /><i /><i /><i /><i />
          </button>
        </div>
      </FloatingCard>

      <!-- 6. 7-Segment Digital Clock -->
      <FloatingCard
        v-if="showClock && widgetOf('clock').enabled"
        id="clock"
        label="数码管电子钟"
        :x="widgetOf('clock').x"
        :y="widgetOf('clock').y"
        :order="widgetOf('clock').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        @move="moveSpatialWidget('clock', $event)"
        @remove="toggleSpatialWidget('clock')"
      >
        <div class="sp-clock-shell">
          <div class="sp-clock-screen">
            <SegmentClock :now="now" :show-seconds="config.showSeconds" />
          </div>
        </div>
      </FloatingCard>

      <!-- 7. Airy Month Calendar + Anchored Hover Speech-Bubble -->
      <FloatingCard
        v-if="widgetOf('calendar').enabled"
        id="calendar"
        label="极简待办月历"
        :x="widgetOf('calendar').x"
        :y="widgetOf('calendar').y"
        :order="widgetOf('calendar').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        :hover-scale="1.012"
        :elevated="!!hoveredCell"
        @move="moveSpatialWidget('calendar', $event)"
        @remove="toggleSpatialWidget('calendar')"
      >
        <div ref="calCardRef" class="sp-cal" data-cal-card @mouseleave="scheduleCalendarClose()">
          <div class="sp-cal-head">
            <span class="sp-cal-title">{{ calendarHeading }}</span>
            <div class="sp-cal-arrows">
              <button type="button" class="sp-cal-arrow" aria-label="上个月" @click="stepMonth(-1)">
                <PhCaretLeft :size="13" weight="bold" />
              </button>
              <button type="button" class="sp-cal-arrow" title="回到今天" @click="stepMonth(0)">
                今
              </button>
              <button type="button" class="sp-cal-arrow" aria-label="下个月" @click="stepMonth(1)">
                <PhCaretRight :size="13" weight="bold" />
              </button>
            </div>
          </div>

          <div class="sp-cal-wds" aria-hidden="true">
            <span
              v-for="(wd, idx) in WEEKDAYS_SHORT"
              :key="wd"
              class="sp-cal-wd"
              :class="{ today: isViewingCurrentMonth && idx === todayWeekdayMon }"
            >
              {{ wd }}
            </span>
          </div>

          <div class="sp-cal-grid">
            <button
              v-for="cell in calendarCells"
              :key="cell.dateKey"
              type="button"
              class="sp-cal-day"
              :class="[
                {
                  out: !cell.inMonth,
                  today: cell.isToday,
                  hovered: cell.dateKey === hoveredDateKey,
                  'has-exam':
                    calendarMarkStyle === 'dots' && cell.inMonth && cell.marks.examCount > 0,
                  'has-todo':
                    calendarMarkStyle === 'dots' &&
                    cell.inMonth &&
                    cell.marks.todoCount > 0 &&
                    cell.marks.overdueCount === 0,
                  'has-overdue':
                    calendarMarkStyle === 'dots' && cell.inMonth && cell.marks.overdueCount > 0,
                },
                calendarMarkStyle === 'tint' && cell.inMonth && cell.marks.tintLevel !== 'none'
                  ? `tint-${cell.marks.tintLevel}`
                  : '',
              ]"
              :aria-label="cell.ariaLabel"
              @mouseenter="onCalendarDayEnter(cell.dateKey, $event)"
              @focus="onCalendarDayEnter(cell.dateKey, $event)"
              @blur="scheduleCalendarClose(160)"
            >
              <span class="sp-cal-num">{{ cell.day }}</span>
              <!-- Homework corner diamond pip (distinct from bottom course dot & red exam wrap) -->
              <span
                v-if="calendarMarkStyle === 'dots' && cell.inMonth && cell.marks.todoCount > 0"
                class="sp-cal-todo-gem"
                :class="{ overdue: cell.marks.overdueCount > 0 }"
                aria-hidden="true"
              />
              <!-- Course indicator dot underneath numeral -->
              <span
                v-if="calendarMarkStyle === 'dots' && cell.inMonth"
                class="sp-cal-dots"
                aria-hidden="true"
              >
                <i v-if="cell.marks.courseCount > 0" class="sp-cal-dot course" />
              </span>
              <span
                v-else-if="
                  calendarMarkStyle === 'count' && cell.inMonth && cell.marks.badgeCount > 0
                "
                class="sp-cal-count"
                :class="{
                  overdue: cell.marks.overdueCount > 0,
                  todo:
                    cell.marks.overdueCount === 0 &&
                    (cell.marks.todoCount > 0 || cell.marks.examCount > 0),
                }"
                aria-hidden="true"
              >
                {{ cell.marks.badgeCount > 9 ? '9+' : cell.marks.badgeCount }}
              </span>
            </button>
          </div>

          <!-- Whisper Legend -->
          <div v-if="calendarMarkStyle === 'dots'" class="sp-cal-legend" aria-hidden="true">
            <span class="sp-leg-item"><i class="sp-leg-dot" />有课</span>
            <span class="sp-leg-item"><i class="sp-leg-gem" />作业</span>
            <span class="sp-leg-item"><i class="sp-leg-exam" />考试</span>
            <span class="sp-leg-hint">悬浮看日程</span>
          </div>

          <!-- Anchored Speech-Bubble Popover (glides above the hovered date cell) -->
          <AnimatePresence>
            <Motion
              v-if="hoveredCell"
              key="day-hover-bubble"
              as="div"
              class="sp-popover sp-cal-bubble"
              role="region"
              :aria-label="`${hoveredCell.month}月${hoveredCell.day}日日程`"
              :style="{ left: `${bubblePos.left}px`, bottom: `${bubblePos.bottom}px` }"
              :initial="reducedMotion ? { opacity: 1 } : { opacity: 0, scale: 0.92, y: 6 }"
              :animate="{ opacity: 1, scale: 1, y: 0 }"
              :exit="reducedMotion ? { opacity: 0 } : { opacity: 0, scale: 0.94, y: 4 }"
              :transition="{ type: 'spring', stiffness: 460, damping: 32 }"
              @mouseenter="cancelCalendarClose"
              @mouseleave="scheduleCalendarClose(150)"
              @focusin="cancelCalendarClose"
              @focusout="scheduleCalendarClose(160)"
            >
              <div class="sp-pop-head">
                <div class="sp-pop-title">
                  <strong>
                    {{ hoveredCell.month }}月{{ hoveredCell.day }}日 · {{ hoveredWeekdayLabel }}
                  </strong>
                  <span v-if="hoveredCell.isToday" class="sp-pop-today-pill">今天</span>
                </div>
                <span v-if="hoveredCell.marks.totalCount > 0" class="sp-pop-summary">
                  {{ hoveredCell.marks.summary }}
                </span>
              </div>

              <div v-if="hoveredCell.marks.totalCount > 0" class="sp-pop-list sp-bubble-list">
                <button
                  v-for="exam in hoveredCell.exams"
                  :key="`e-${exam.course}-${exam.range}`"
                  type="button"
                  class="sp-pop-row is-exam"
                  @click="openCampusSection('exams')"
                >
                  <i class="sp-kind-bar exam" title="考试" aria-hidden="true" />
                  <span class="sp-pop-name">{{ exam.course }}</span>
                  <span class="sp-pop-meta">{{ exam.range }}</span>
                </button>
                <button
                  v-for="todo in hoveredCell.todos"
                  :key="`t-${todo.id}`"
                  type="button"
                  class="sp-pop-row"
                  @click="openCampusSection('todo')"
                >
                  <i
                    class="sp-kind-bar"
                    :class="todo.state === 'overdue' ? 'overdue' : 'todo'"
                    :title="todo.state === 'overdue' ? '已逾期作业' : '作业截止'"
                    aria-hidden="true"
                  />
                  <span class="sp-pop-name">{{ todo.title }}</span>
                  <span class="sp-pop-meta">{{ todo.course }}</span>
                </button>
                <button
                  v-for="(course, idx) in hoveredCell.courses"
                  :key="`c-${course.name}-${idx}`"
                  type="button"
                  class="sp-pop-row"
                  @click="emit('open', 'cn.xjtu.timetable')"
                >
                  <i class="sp-kind-bar course" title="课程" aria-hidden="true" />
                  <span class="sp-pop-name">{{ course.name }}</span>
                  <span class="sp-pop-meta">
                    {{ course.start }}–{{ course.end }}节<template v-if="course.location">
                      · {{ course.location }}
                    </template>
                  </span>
                </button>
              </div>
              <p v-else class="sp-pop-empty">
                {{ connected ? '这一天暂无课程、作业与考试' : '连接校园账号后显示每日日程' }}
              </p>
              <span
                class="sp-bubble-arrow"
                :style="{ left: `${bubblePos.arrowLeft}px` }"
                aria-hidden="true"
              />
            </Motion>
          </AnimatePresence>
        </div>
      </FloatingCard>

      <!-- 7b. Persistent Today Agenda Card (always docked under the calendar) -->
      <FloatingCard
        v-if="widgetOf('todayAgenda').enabled"
        id="todayAgenda"
        label="常驻今日日程卡"
        shape="compact"
        :x="widgetOf('todayAgenda').x"
        :y="widgetOf('todayAgenda').y"
        :order="widgetOf('todayAgenda').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        :hover-scale="1.016"
        @move="moveSpatialWidget('todayAgenda', $event)"
        @remove="toggleSpatialWidget('todayAgenda')"
      >
        <div class="sp-today-card" :style="{ maxHeight: agendaMaxHeight + 'px' }">
          <div class="sp-pop-head">
            <div class="sp-pop-title">
              <strong>今日日程</strong>
              <span class="sp-pop-today-pill">{{ todayAgenda.dateLabel }}</span>
            </div>
            <span v-if="todayAgenda.marks.totalCount > 0" class="sp-pop-summary">
              {{ todayAgenda.marks.summary }}
            </span>
          </div>

          <div v-if="todayAgenda.marks.totalCount > 0" class="sp-pop-list sp-today-list">
            <button
              v-for="exam in todayAgenda.exams"
              :key="`te-${exam.course}-${exam.range}`"
              type="button"
              class="sp-pop-row is-exam"
              @click="openCampusSection('exams')"
            >
              <i class="sp-kind-bar exam" title="考试" aria-hidden="true" />
              <span class="sp-pop-name">{{ exam.course }}</span>
              <span class="sp-pop-meta">{{ exam.range }}</span>
            </button>
            <button
              v-for="todo in todayAgenda.todos"
              :key="`tt-${todo.id}`"
              type="button"
              class="sp-pop-row"
              @click="openCampusSection('todo')"
            >
              <i
                class="sp-kind-bar"
                :class="todo.state === 'overdue' ? 'overdue' : 'todo'"
                :title="todo.state === 'overdue' ? '已逾期作业' : '作业截止'"
                aria-hidden="true"
              />
              <span class="sp-pop-name">{{ todo.title }}</span>
              <span class="sp-pop-meta">{{ todo.course }}</span>
            </button>
            <button
              v-for="(course, idx) in todayAgenda.courses"
              :key="`tc-${course.name}-${idx}`"
              type="button"
              class="sp-pop-row"
              @click="emit('open', 'cn.xjtu.timetable')"
            >
              <i class="sp-kind-bar course" title="课程" aria-hidden="true" />
              <span class="sp-pop-name">{{ course.name }}</span>
              <span class="sp-pop-meta">
                {{ course.start }}–{{ course.end }}节<template v-if="course.location">
                  · {{ course.location }}
                </template>
              </span>
            </button>
          </div>
          <p v-else class="sp-pop-empty">
            {{
              !connected
                ? '连接校园账号后常驻展示今日课表与待办'
                : syncing
                  ? '正在同步今日日程…'
                  : '今天暂无排课与截止待办，自由安排节奏'
            }}
          </p>
        </div>
      </FloatingCard>

      <!-- 8. Next Course Mini Card -->
      <FloatingCard
        v-if="showCourses && widgetOf('nextCourse').enabled"
        id="nextCourse"
        label="今日课程小卡"
        shape="compact"
        :x="widgetOf('nextCourse').x"
        :y="widgetOf('nextCourse').y"
        :order="widgetOf('nextCourse').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        @move="moveSpatialWidget('nextCourse', $event)"
        @remove="toggleSpatialWidget('nextCourse')"
      >
        <div class="sp-mini">
          <div class="sp-mini-kicker">
            <span>今日课程</span>
            <span v-if="hasTimetable && courses.length">{{ courses.length }} 节</span>
          </div>
          <button
            type="button"
            class="sp-mini-btn"
            @click="connected ? emit('open', 'cn.xjtu.timetable') : emit('account')"
          >
            <span v-if="loading && !hasTimetable" class="sp-mini-loading">
              <PhCircleNotch :size="20" weight="bold" class="spinning" />
            </span>
            <SpatialAppIcon
              v-else
              kind="timetable"
              entry-name="plugin.cn.xjtu.timetable"
              :size="40"
            />
            <span class="sp-mini-copy">
              <strong v-if="!connected">未登录校园账号</strong>
              <strong v-else-if="loading && !hasTimetable">正在同步课表…</strong>
              <strong v-else-if="!hasTimetable">尚未同步课表</strong>
              <strong v-else-if="!nextCourse">今天没有课程</strong>
              <strong v-else>{{ nextCourse.name }}</strong>

              <small v-if="!connected">登录后自动同步今日课程</small>
              <small v-else-if="error">{{ error }}</small>
              <small v-else-if="!hasTimetable">点击打开课程表同步</small>
              <small v-else-if="!nextCourse">按自己的节奏安排今天</small>
              <small v-else>
                {{ nextCourse.location || '地点待定' }} · 第 {{ nextCourse.start }}–{{
                  nextCourse.end
                }}
                节
              </small>
            </span>
          </button>
        </div>
      </FloatingCard>

      <!-- 9. Most Urgent Homework / Exam Mini Card -->
      <FloatingCard
        v-if="widgetOf('urgentDdl').enabled"
        id="urgentDdl"
        label="最近待办小卡"
        shape="compact"
        :x="widgetOf('urgentDdl').x"
        :y="widgetOf('urgentDdl').y"
        :order="widgetOf('urgentDdl').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        @move="moveSpatialWidget('urgentDdl', $event)"
        @remove="toggleSpatialWidget('urgentDdl')"
      >
        <div ref="deadlineRef" class="sp-mini sp-mini-wide">
          <div class="sp-mini-kicker">
            <span>最近待办</span>
            <span v-if="todos.length">{{ todos.length }} 项未交</span>
          </div>
          <button
            type="button"
            class="sp-mini-btn"
            @click="
              connected
                ? openCampusSection(urgentDeadline?.campusSection ?? 'todo')
                : emit('account')
            "
          >
            <span v-if="todosLoading && !todos.length" class="sp-mini-loading">
              <PhCircleNotch :size="20" weight="bold" class="spinning" />
            </span>
            <SpatialAppIcon
              v-else
              :kind="urgentDeadline?.kind === 'exam' ? 'exam' : 'todo'"
              :size="40"
            />
            <span class="sp-mini-copy">
              <strong v-if="!connected">暂无待办数据</strong>
              <strong v-else-if="todosLoading && !urgentDeadline">正在读取思源待办…</strong>
              <strong v-else-if="urgentDeadline">{{ urgentDeadline.title }}</strong>
              <strong v-else-if="todosError">待办读取失败</strong>
              <strong v-else>当前没有未交作业</strong>

              <small v-if="!connected">连接校园账号后同步作业 DDL</small>
              <small v-else-if="urgentDeadline">
                {{ urgentDeadline.subtitle }} · {{ urgentDeadline.due.text }}
              </small>
              <small v-else-if="todosError">{{ todosError }}</small>
              <small v-else>思源学堂与考试安排已清空</small>

              <span
                v-if="urgentDeadline?.due.countdown"
                class="sp-mini-due"
                :class="`tone-${urgentDeadline.due.tone}`"
              >
                {{ urgentDeadline.due.countdown }}
              </span>
            </span>
          </button>
        </div>
      </FloatingCard>

      <!-- 10. Semester Progress Capsule -->
      <FloatingCard
        v-if="widgetOf('semesterBar').enabled"
        id="semesterBar"
        label="学期进度条"
        shape="pill"
        :x="widgetOf('semesterBar').x"
        :y="widgetOf('semesterBar').y"
        :order="widgetOf('semesterBar').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        @move="moveSpatialWidget('semesterBar', $event)"
        @remove="toggleSpatialWidget('semesterBar')"
      >
        <div class="sp-strip">
          <span class="sp-strip-icon" aria-hidden="true">
            <PhGraduationCap :size="20" weight="duotone" />
          </span>
          <div class="sp-strip-body">
            <span class="sp-strip-title">
              {{
                semesterInfo
                  ? semesterInfo.label
                  : connected
                    ? '等待同步校历周次'
                    : '未连接校园账号'
              }}
            </span>
            <div class="sp-strip-track">
              <div class="sp-strip-fill" :style="{ width: `${semesterInfo?.percent ?? 0}%` }" />
            </div>
          </div>
          <UiIconButton
            size="sm"
            label="刷新今日日程"
            title="刷新课表、待办与通知"
            :disabled="syncing"
            @click="syncAllData"
          >
            <PhArrowsClockwise :size="14" weight="bold" :class="{ spinning: syncing }" />
          </UiIconButton>
        </div>
      </FloatingCard>

      <!-- 11. Notices Floating Orb + Click Popover -->
      <FloatingCard
        v-if="showNotices && widgetOf('noticeOrb').enabled"
        id="noticeOrb"
        label="教务通知浮球"
        :x="widgetOf('noticeOrb').x"
        :y="widgetOf('noticeOrb').y"
        :order="widgetOf('noticeOrb').order"
        :editing="editing"
        :reduced-motion="reducedMotion"
        :elevated="noticePopoverOpen"
        bare
        @move="moveSpatialWidget('noticeOrb', $event)"
        @remove="toggleSpatialWidget('noticeOrb')"
      >
        <div class="sp-orb-wrap" data-notice-card>
          <button
            type="button"
            class="spatial-card sp-orb-btn"
            title="查看教务处通知"
            aria-label="教务处通知"
            :aria-expanded="noticePopoverOpen"
            @click.stop="noticePopoverOpen = !noticePopoverOpen"
          >
            <PhBellRinging :size="19" weight="fill" />
            <span v-if="notices?.items.length" class="sp-orb-count">
              {{ notices.items.length }}
            </span>
          </button>

          <AnimatePresence>
            <Motion
              v-if="noticePopoverOpen"
              key="notice-pop"
              as="div"
              class="sp-popover sp-notice-popover"
              :initial="reducedMotion ? { opacity: 1 } : { opacity: 0, scale: 0.9, y: 10 }"
              :animate="{ opacity: 1, scale: 1, y: 0 }"
              :exit="reducedMotion ? { opacity: 0 } : { opacity: 0, scale: 0.92, y: 8 }"
              :transition="{ type: 'spring', stiffness: 400, damping: 28 }"
              @click.stop
            >
              <div class="sp-pop-head">
                <strong>教务处通知</strong>
                <div class="sp-pop-actions">
                  <UiIconButton
                    size="xs"
                    label="刷新通知"
                    :disabled="noticesLoading"
                    @click="emit('refreshNotices')"
                  >
                    <PhArrowsClockwise
                      :size="12"
                      weight="bold"
                      :class="{ spinning: noticesLoading }"
                    />
                  </UiIconButton>
                  <button
                    type="button"
                    class="sp-pop-close"
                    aria-label="关闭通知列表"
                    @click="noticePopoverOpen = false"
                  >
                    <PhX :size="13" weight="bold" />
                  </button>
                </div>
              </div>
              <SegmentedTabs
                v-if="notices?.items.length"
                v-model="noticeFilter"
                :tabs="noticeCategories"
                label="通知分类"
                compact
                class="sp-notice-tabs"
              />
              <div v-if="filteredNotices.length" class="sp-notice-list">
                <button
                  v-for="item in filteredNotices.slice(0, 8)"
                  :key="item.url"
                  type="button"
                  class="sp-notice-row"
                  @click="emit('link', item.url)"
                >
                  <span class="sp-notice-date">{{
                    /^\d{4}-\d{2}-\d{2}$/.test(item.date) ? item.date.slice(5) : item.date
                  }}</span>
                  <span class="sp-notice-title">{{ item.title }}</span>
                </button>
              </div>
              <p v-else class="sp-pop-empty">
                {{ noticesLoading ? '正在读取通知…' : noticesError || '暂无教务处通知' }}
              </p>
            </Motion>
          </AnimatePresence>
        </div>
      </FloatingCard>
    </div>

    <!-- Keep the settings reachable even if the actions card is hidden or outside the window. -->
    <button
      v-if="needsSettings || editing"
      ref="settingsTrigger"
      type="button"
      class="sp-studio-fab"
      :class="{ active: editing }"
      @click.stop="editing = !editing"
    >
      <PhSlidersHorizontal :size="14" weight="bold" />
      <span>{{ editing ? '完成排布' : '白板设置' }}</span>
    </button>

    <!-- Slide-In Layout & Style Studio Drawer -->
    <AnimatePresence>
      <Motion
        v-if="editing"
        key="studio-drawer"
        as="aside"
        class="sp-drawer"
        aria-label="白板排布与外观"
        :initial="reducedMotion ? { opacity: 1 } : { x: 340, opacity: 0 }"
        :animate="{ x: 0, opacity: 1 }"
        :exit="reducedMotion ? { opacity: 0 } : { x: 340, opacity: 0 }"
        :transition="{ type: 'spring', stiffness: 360, damping: 32 }"
        @click.stop
      >
        <div class="sp-drawer-head">
          <div>
            <h2>白板排布</h2>
            <p>自由拖拽左侧卡片位置 · 点选增减摆件</p>
          </div>
          <UiIconButton size="sm" label="关闭白板排布" @click="editing = false">
            <PhX :size="15" weight="bold" />
          </UiIconButton>
        </div>

        <div class="sp-drawer-scroll">
          <div class="sp-drawer-label">主页风格</div>
          <SegmentedTabs v-model="homeLayoutMode" :tabs="MODE_TABS" label="主页风格" compact />

          <div class="sp-drawer-label">画布氛围</div>
          <div class="sp-palette-row">
            <button
              v-for="opt in PALETTE_OPTIONS"
              :key="opt.id"
              type="button"
              class="sp-palette-btn"
              :class="{ active: spatialPalette === opt.id }"
              :style="{ background: opt.color }"
              @click="spatialPalette = opt.id"
            >
              {{ opt.label }}
            </button>
          </div>

          <div class="sp-drawer-label">日历待办标注</div>
          <SegmentedTabs
            v-model="calendarMarkStyle"
            :tabs="MARK_TABS"
            label="日历标注方案"
            compact
          />

          <div class="sp-drawer-label">白板摆件</div>
          <div class="sp-widget-list">
            <div v-for="w in spatialWidgets" :key="w.id" class="sp-widget-row">
              <div class="sp-widget-copy">
                <strong>{{ w.name }}</strong>
                <small>{{ w.description }}</small>
              </div>
              <UiSwitch
                :checked="w.enabled"
                :label="w.name"
                :disabled="w.id === 'nav' || w.id === 'hero'"
                @toggle="toggleSpatialWidget(w.id)"
              />
            </div>
          </div>
        </div>

        <div class="sp-drawer-foot">
          <UiButton size="sm" @click="resetSpatialLayout">恢复默认排布</UiButton>
          <UiButton variant="primary" size="sm" @click="editing = false">完成</UiButton>
        </div>
      </Motion>
    </AnimatePresence>
    <HomeGuide
      v-if="!editing"
      mode="spatial"
      :target="needsSettings ? settingsTrigger : menuTrigger"
      :fallback="needsSettings"
    />
  </div>
</template>

<style scoped>
.spatial-viewport {
  position: relative;
  width: 100%;
  min-height: 100dvh;
  background: var(--sp-bg);
  overflow: hidden;
  transition: padding-right 280ms var(--ease-out);
}
.spatial-viewport.is-drawer-open {
  padding-right: 316px;
}

.spatial-stage {
  position: relative;
  z-index: 2;
  width: 100%;
  min-height: 100dvh;
}

/* The drawer narrows the stage, but the empty strip above it still drags the window. */
.spatial-stage > .titlebar-drag {
  width: 100vw;
}

/* Users can stack cards. Keep the way back to classic above the other cards
   without disabling the normal hover and press animations. */
.sp-actions-slot:not(.is-editing) {
  z-index: 61;
}

/* 1. Floating Nav */
.sp-nav {
  width: 244px;
  padding: 20px 16px 16px;
}
.sp-nav-brand {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 2px 6px 14px;
}
.sp-brand-name {
  font-size: 14.5px;
  font-weight: 700;
  letter-spacing: -0.015em;
  white-space: nowrap;
}
.sp-nav-kicker {
  padding: 0 10px 7px;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.09em;
  color: var(--sp-ink-3);
  text-transform: uppercase;
}
.sp-nav-list {
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.sp-nav-item {
  display: flex;
  align-items: center;
  gap: 11px;
  width: 100%;
  height: 38px;
  padding: 0 13px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--sp-ink-2);
  font-size: 13px;
  font-weight: 500;
  text-align: left;
  cursor: pointer;
  transition:
    background var(--duration-fast) ease,
    color var(--duration-fast) ease,
    transform var(--duration-fast) var(--ease-out);
}
.sp-nav-item:hover:not(.active) {
  background: var(--sp-divider);
  color: var(--sp-ink);
  transform: translateX(2px);
}
.sp-nav-item.active {
  background: var(--sp-card-strong);
  color: var(--sp-ink);
  font-weight: 650;
  box-shadow: 0 5px 14px rgba(15, 23, 42, 0.06);
}
.sp-nav-glyph {
  flex-shrink: 0;
  color: var(--sp-ink-3);
  transition: color var(--duration-fast) ease;
}
.sp-nav-item:hover .sp-nav-glyph {
  color: var(--sp-ink-2);
}
.sp-nav-item.active .sp-nav-glyph {
  color: var(--sp-brand);
}
.sp-nav-custom-icon {
  width: 18px;
  height: 18px;
  border-radius: 24%;
  object-fit: cover;
  flex-shrink: 0;
}
.sp-nav-foot {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-top: 12px;
  padding: 10px 4px 0;
  border-top: 1px solid var(--sp-divider);
}

/* 2. Scenic Frame */
.sp-art {
  position: relative;
  display: block;
  width: 310px;
  height: 138px;
  padding: 7px;
  border: 0;
  border-radius: 34px;
  background: transparent;
  overflow: hidden;
  cursor: pointer;
  text-align: left;
}
.sp-art-photo,
.sp-art-ambient {
  /* WebKit may composite the blurred orbs outside overflow:hidden. Clip the
     image layer itself, inset by the frame border and padding (38 - 1 - 7). */
  --art-radius: 30px;
  width: 100%;
  height: 100%;
  border-radius: var(--art-radius);
  clip-path: inset(0 round var(--art-radius));
  object-fit: cover;
  display: block;
}
.sp-art-ambient {
  position: relative;
  overflow: hidden;
  background: linear-gradient(135deg, var(--sp-brand-soft) 0%, var(--sp-card-strong) 100%);
  display: flex;
  align-items: center;
  justify-content: center;
}
.sp-art-orb {
  position: absolute;
  border-radius: 50%;
  filter: blur(22px);
  opacity: 0.55;
}
.sp-art-orb-a {
  width: 140px;
  height: 140px;
  top: -40px;
  left: -20px;
  background: var(--sp-brand);
}
.sp-art-orb-b {
  width: 120px;
  height: 120px;
  bottom: -40px;
  right: -10px;
  background: #38bdf8;
}
.sp-art-copy {
  position: relative;
  text-align: center;
}
.sp-art-eyebrow {
  display: block;
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.16em;
  color: var(--sp-ink-2);
  opacity: 0.8;
}
.sp-art-copy strong {
  display: block;
  margin-top: 4px;
  font-size: 20px;
  font-weight: 700;
  letter-spacing: 0.14em;
  color: var(--sp-ink);
}
.sp-art-caption {
  position: absolute;
  left: 16px;
  bottom: 14px;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--sp-card-strong);
  color: var(--sp-ink-2);
  font-size: 10.5px;
  font-weight: 600;
}

/* 3. Center Protagonist Hero */
.sp-hero {
  width: 310px;
  padding: 26px 24px 28px;
  text-align: center;
  display: flex;
  flex-direction: column;
  align-items: center;
}
.sp-hero-avatar-btn {
  padding: 3px;
  margin-bottom: 16px;
  border: 2px solid var(--sp-card-border);
  border-radius: 50%;
  background: var(--sp-card-strong);
  box-shadow: 0 12px 28px var(--sp-brand-glow);
  cursor: pointer;
  transition: transform 240ms var(--ease-out);
}
.sp-hero-avatar-btn:hover {
  transform: scale(1.04);
}
.sp-hero-line,
.sp-hero-sub {
  max-width: 100%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.sp-hero-monogram {
  display: grid;
  place-items: center;
  width: 82px;
  height: 82px;
  border-radius: 50%;
  background: radial-gradient(
    circle at 30% 25%,
    var(--sp-brand-soft) 0%,
    var(--sp-card-strong) 72%
  );
  color: var(--sp-brand-text);
  font-size: 28px;
  font-weight: 700;
  letter-spacing: -0.02em;
}
.sp-hero-line {
  font-size: 21px;
  font-weight: 700;
  line-height: 1.4;
  letter-spacing: -0.015em;
  color: var(--sp-ink);
}
.sp-hero-name {
  color: var(--sp-brand-text);
}
.sp-hero-sub {
  margin-top: 4px;
  font-size: 14px;
  font-weight: 500;
  color: var(--sp-ink-2);
}

/* 4. Unboxed Floating Dock */
.sp-dock {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 4px;
}
.sp-dock-tile {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 0;
  border-radius: 14px;
  background: transparent;
  cursor: pointer;
}
.sp-dock-tile:focus-visible {
  outline: 2px solid var(--sp-brand);
  outline-offset: 3px;
}
.sp-dock-badge {
  position: absolute;
  top: -5px;
  right: -5px;
  z-index: 2;
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  border: 2px solid var(--sp-bg);
  border-radius: 999px;
  background: var(--sp-brand);
  color: #ffffff;
  font-size: 9.5px;
  font-weight: 700;
  line-height: 14px;
  text-align: center;
  font-variant-numeric: tabular-nums;
  box-shadow: 0 2px 6px rgba(15, 23, 42, 0.16);
}
.sp-dock-badge.tone-danger {
  background: var(--danger);
}
.sp-dock-badge.tone-warning {
  background: #e07b10;
}
.sp-dock-tip {
  position: absolute;
  bottom: calc(100% + 9px);
  left: 50%;
  transform: translateX(-50%) translateY(4px);
  padding: 4px 10px;
  border-radius: 9px;
  background: var(--sp-ink);
  color: var(--sp-bg);
  font-size: 11px;
  font-weight: 600;
  white-space: nowrap;
  opacity: 0;
  pointer-events: none;
  box-shadow: 0 6px 16px rgba(15, 23, 42, 0.16);
  transition:
    opacity 150ms ease,
    transform 180ms var(--ease-out);
}
.sp-dock-tile:hover .sp-dock-tip,
.sp-dock-tile:focus-visible .sp-dock-tip {
  opacity: 1;
  transform: translateX(-50%) translateY(0);
}

/* 5. Top-Right Actions */
.sp-actions-row {
  display: flex;
  align-items: center;
  gap: 12px;
}
.sp-agent-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 36px;
  padding: 0 17px;
  border: 1.5px solid rgba(255, 255, 255, 0.35);
  border-radius: 14px;
  background: var(--sp-brand);
  color: #ffffff;
  font-size: 13px;
  font-weight: 600;
  box-shadow: 0 8px 20px var(--sp-brand-glow);
  cursor: pointer;
}
.sp-dots-trigger {
  display: grid;
  grid-template-columns: repeat(3, 3.5px);
  gap: 3px;
  padding: 8px;
  border: 0;
  border-radius: 10px;
  background: transparent;
  color: var(--sp-ink-3);
  cursor: pointer;
  transition:
    background var(--duration-fast) ease,
    color var(--duration-fast) ease,
    transform 220ms var(--ease-out);
}
.sp-dots-trigger i {
  display: block;
  width: 3.5px;
  height: 3.5px;
  border-radius: 50%;
  background: currentColor;
}
.sp-dots-trigger:hover,
.sp-dots-trigger.active {
  background: var(--sp-card-strong);
  color: var(--sp-brand);
  transform: rotate(90deg);
}

/* 6. Digital Clock */
.sp-clock-shell {
  width: 210px;
  padding: 10px;
  border-radius: 32px;
  background: var(--sp-clock-shell);
}
.sp-clock-screen {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 82px;
  padding: 0 14px;
  border-radius: 23px;
  background: var(--sp-clock-screen);
  box-shadow:
    inset 0 2px 6px rgba(15, 23, 42, 0.08),
    inset 0 -1px 0 rgba(255, 255, 255, 0.65);
}

/* 7. Airy Month Calendar */
.sp-cal {
  position: relative;
  width: 288px;
  padding: 18px 18px 14px;
}
.sp-cal-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}
.sp-cal-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--sp-ink-2);
  font-variant-numeric: tabular-nums;
}
.sp-cal-arrows {
  display: inline-flex;
  gap: 2px;
  opacity: 0.5;
  transition: opacity var(--duration-fast) ease;
}
.sp-cal:hover .sp-cal-arrows,
.sp-cal:focus-within .sp-cal-arrows {
  opacity: 1;
}
.sp-cal-arrow {
  display: grid;
  place-items: center;
  min-width: 22px;
  height: 22px;
  padding: 0 4px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--sp-ink-2);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.sp-cal-arrow:hover {
  background: var(--sp-divider);
  color: var(--sp-ink);
}
.sp-cal-wds {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  margin-bottom: 6px;
  text-align: center;
}
.sp-cal-wd {
  font-size: 12px;
  font-weight: 600;
  color: var(--sp-ink-3);
}
.sp-cal-wd.today {
  color: var(--sp-brand-text);
}
.sp-cal-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 3px 2px;
}
.sp-cal-day {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 33px;
  padding: 0;
  border: 0;
  border-radius: 10px;
  background: transparent;
  color: var(--sp-ink-2);
  font-size: 12.5px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
  cursor: default;
  transition:
    background var(--duration-fast) ease,
    color var(--duration-fast) ease,
    box-shadow var(--duration-fast) ease,
    transform var(--duration-fast) var(--ease-out);
}
.sp-cal-num {
  position: relative;
  z-index: 1;
  line-height: 1.1;
}
/* Homework DDL: warm amber folded-corner sheen */
.sp-cal-day.has-todo:not(.today):not(.has-exam) {
  background: linear-gradient(225deg, var(--sp-todo-fold) 0%, transparent 56%);
}
.sp-cal-day.has-overdue:not(.today):not(.has-exam) {
  background: linear-gradient(225deg, var(--sp-overdue-fold) 0%, transparent 58%);
}
/* Exam day: upward-rising burning crimson-ember glow from the bottom (no box border) */
.sp-cal-day.has-exam:not(.today) {
  overflow: hidden;
  background: var(--sp-exam-flame);
  color: var(--sp-exam-ink);
  font-weight: 700;
}
.sp-cal-day.has-exam:not(.today)::before {
  content: '';
  position: absolute;
  left: 3px;
  right: 3px;
  bottom: 0;
  height: 2.5px;
  border-radius: 999px;
  background: var(--sp-exam-ember);
  box-shadow: 0 -2px 8px rgba(239, 68, 68, 0.5);
  pointer-events: none;
}
.sp-cal-day:hover,
.sp-cal-day.hovered:not(.today) {
  background: var(--sp-brand-soft);
  color: var(--sp-brand-text);
  font-weight: 650;
}
.sp-cal-day.has-exam:hover,
.sp-cal-day.has-exam.hovered:not(.today) {
  background: var(--sp-exam-flame);
  color: var(--sp-exam-ink);
  box-shadow: 0 5px 14px -4px rgba(239, 68, 68, 0.34);
}
.sp-cal-day.out {
  opacity: 0.34;
}
.sp-cal-day.today {
  background: var(--sp-brand);
  color: #ffffff;
  font-weight: 700;
  box-shadow: 0 5px 14px var(--sp-brand-glow);
}
.sp-cal-day.today.has-exam {
  background: linear-gradient(to top, #dc2626 0%, #ef4444 52%, #f97316 100%);
  box-shadow: 0 6px 18px rgba(239, 68, 68, 0.44);
}
/* Top-right homework diamond pip */
.sp-cal-todo-gem {
  position: absolute;
  top: 3.5px;
  right: 3.5px;
  z-index: 2;
  width: 4.5px;
  height: 4.5px;
  border-radius: 1.2px;
  background: var(--sp-todo-gem);
  box-shadow: 0 0 6px var(--sp-todo-gem-glow);
  transform: rotate(45deg);
}
.sp-cal-todo-gem.overdue {
  background: var(--sp-overdue-gem);
  box-shadow: 0 0 0 2px rgba(239, 68, 68, 0.24);
  animation: sp-gem-pulse 2.2s ease-in-out infinite;
}
.sp-cal-day.today .sp-cal-todo-gem {
  background: #fde68a;
  box-shadow: 0 0 6px rgba(253, 230, 138, 0.7);
}
@keyframes sp-gem-pulse {
  0%,
  100% {
    box-shadow: 0 0 0 1.5px rgba(239, 68, 68, 0.28);
  }
  50% {
    box-shadow: 0 0 0 3.5px rgba(239, 68, 68, 0.1);
  }
}
@media (prefers-reduced-motion: reduce) {
  .sp-cal-todo-gem.overdue {
    animation: none;
  }
}
.sp-cal-dots {
  display: flex;
  gap: 2.5px;
  height: 5px;
  margin-top: 1px;
}
.sp-cal-dot {
  width: 3.8px;
  height: 3.8px;
  border-radius: 50%;
}
.sp-cal-dot.course {
  background: var(--sp-dot-course);
}
.sp-cal-day.today .sp-cal-dot {
  background: rgba(255, 255, 255, 0.92);
}
.sp-cal-day.has-exam:not(.today) .sp-cal-dot.course {
  background: var(--sp-exam-ink);
  opacity: 0.7;
}
.sp-cal-legend {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 10px;
  padding-top: 8px;
  border-top: 1px solid var(--sp-divider);
  font-size: 10.5px;
  color: var(--sp-ink-3);
}
.sp-leg-item {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.sp-leg-dot {
  width: 4.5px;
  height: 4.5px;
  border-radius: 50%;
  background: var(--sp-dot-course);
}
.sp-leg-gem {
  width: 5px;
  height: 5px;
  border-radius: 1.2px;
  background: var(--sp-todo-gem);
  transform: rotate(45deg);
}
.sp-leg-exam {
  width: 9px;
  height: 9px;
  border-radius: 3px;
  background: var(--sp-exam-flame);
}
.sp-leg-hint {
  margin-left: auto;
  font-size: 10px;
  opacity: 0.72;
}
.sp-cal-count {
  position: absolute;
  top: 1px;
  right: 2px;
  font-size: 8.5px;
  font-weight: 700;
  line-height: 1;
  color: var(--sp-brand-text);
}
.sp-cal-count.todo {
  color: var(--sp-dot-todo);
}
.sp-cal-count.overdue {
  color: var(--sp-dot-overdue);
}
.sp-cal-day.today .sp-cal-count {
  color: rgba(255, 255, 255, 0.92);
}
.sp-cal-day.tint-course:not(.today):not(.hovered) {
  background: var(--sp-tint-course);
}
.sp-cal-day.tint-deadline:not(.today):not(.hovered) {
  background: var(--sp-tint-todo);
}
.sp-cal-day.tint-overdue:not(.today):not(.hovered) {
  background: var(--sp-tint-overdue);
}

/* Floating Popovers (Anchored Speech-Bubble & Notice Feed) */
.sp-popover {
  position: absolute;
  padding: 13px 15px;
  border: 1px solid var(--sp-popover-border);
  border-radius: 22px;
  background: var(--sp-popover-bg);
  color: var(--sp-ink);
  box-shadow: var(--sp-popover-shadow);
  backdrop-filter: blur(22px);
  -webkit-backdrop-filter: blur(22px);
}
.sp-cal-bubble {
  width: 272px;
  z-index: 40;
  transition:
    left 160ms var(--ease-out),
    bottom 160ms var(--ease-out);
}
/* Invisible hover bridge below the bubble so moving up from date cell never drops hover */
.sp-cal-bubble::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: -14px;
  height: 14px;
}
.sp-bubble-arrow {
  position: absolute;
  bottom: -6px;
  width: 12px;
  height: 12px;
  margin-left: -6px;
  border-right: 1px solid var(--sp-popover-border);
  border-bottom: 1px solid var(--sp-popover-border);
  border-bottom-right-radius: 3px;
  background: var(--sp-popover-bg);
  transform: rotate(45deg);
  pointer-events: none;
  transition: left 160ms var(--ease-out);
}
.sp-bubble-list {
  max-height: 210px;
  overflow-y: auto;
  scrollbar-width: thin;
}
.sp-notice-popover {
  top: auto;
  bottom: calc(100% + 12px);
  right: auto;
  left: 0;
  width: 320px;
}

/* 7b. Persistent Today Agenda Card */
.sp-today-card {
  display: flex;
  flex-direction: column;
  width: 288px;
  padding: 14px 16px 15px;
}
.sp-today-list {
  min-height: 0;
  max-height: 126px;
  overflow-y: auto;
  scrollbar-width: thin;
}
.sp-today-list .sp-pop-row {
  flex-shrink: 0;
}

/* Minimal macOS-Calendar-style vertical accent bars shared by Hover Bubble & Today Card */
.sp-kind-bar {
  display: block;
  width: 3px;
  height: 14px;
  border-radius: 999px;
  flex-shrink: 0;
}
.sp-kind-bar.course {
  background: var(--sp-dot-course);
}
.sp-kind-bar.todo {
  background: var(--sp-todo-gem);
  box-shadow: 0 0 6px var(--sp-todo-gem-glow);
}
.sp-kind-bar.overdue {
  background: var(--sp-overdue-gem);
  box-shadow: 0 0 6px rgba(239, 68, 68, 0.45);
}
.sp-kind-bar.exam {
  background: linear-gradient(to top, #dc2626, #f97316);
  box-shadow: 0 0 7px rgba(239, 68, 68, 0.48);
}
.sp-pop-row.is-exam {
  background: var(--sp-exam-flame);
}
.sp-pop-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 10px;
  font-size: 13px;
}
.sp-pop-title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
.sp-pop-today-pill {
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--sp-brand-soft);
  color: var(--sp-brand-text);
  font-size: 10.5px;
  font-weight: 650;
}
.sp-pop-summary {
  font-size: 11px;
  font-weight: 500;
  color: var(--sp-ink-3);
  white-space: nowrap;
}
.sp-pop-actions {
  display: flex;
  align-items: center;
  gap: 4px;
}
.sp-pop-close {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--sp-divider);
  color: var(--sp-ink-2);
  cursor: pointer;
}
.sp-pop-list {
  display: flex;
  flex-direction: column;
  gap: 5px;
}
.sp-pop-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 9px;
  border: 0;
  border-radius: 11px;
  background: var(--sp-divider);
  color: var(--sp-ink);
  font-size: 12px;
  text-align: left;
  cursor: pointer;
  transition: background var(--duration-fast) ease;
}
.sp-pop-row:hover {
  background: var(--sp-brand-soft);
}
.sp-pop-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}
.sp-pop-dot.course {
  background: var(--sp-dot-course);
}
.sp-pop-dot.todo {
  background: var(--sp-dot-todo);
}
.sp-pop-dot.overdue {
  background: var(--sp-dot-overdue);
}
.sp-pop-dot.exam {
  background: var(--sp-dot-exam);
}
.sp-pop-name {
  flex: 1;
  min-width: 0;
  font-weight: 550;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sp-pop-meta {
  max-width: 116px;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 11px;
  color: var(--sp-ink-3);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.sp-pop-empty {
  padding: 6px 2px 4px;
  text-align: center;
  font-size: 12px;
  color: var(--sp-ink-3);
}

/* 8 & 9. Staggered Mini Cards */
.sp-mini {
  width: 228px;
  padding: 15px 16px 16px;
}
.sp-mini-wide {
  width: 242px;
}
.sp-mini-kicker {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 11px;
  font-weight: 600;
  color: var(--sp-ink-3);
  margin-bottom: 9px;
}
.sp-mini-btn {
  display: flex;
  align-items: center;
  gap: 11px;
  width: 100%;
  padding: 0;
  border: 0;
  background: transparent;
  text-align: left;
  cursor: pointer;
}
.sp-mini-loading {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  border-radius: 12px;
  background: var(--sp-divider);
  color: var(--sp-brand);
  flex-shrink: 0;
}
.sp-mini-copy {
  min-width: 0;
  flex: 1;
}
.sp-mini-copy strong {
  display: block;
  font-size: 13px;
  font-weight: 650;
  color: var(--sp-ink);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sp-mini-copy small {
  display: block;
  margin-top: 3px;
  font-size: 11.5px;
  color: var(--sp-ink-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sp-mini-due {
  display: inline-block;
  margin-top: 4px;
  font-size: 11px;
  font-weight: 650;
  color: var(--sp-ink-3);
}
.sp-mini-due.tone-danger {
  color: var(--danger);
}
.sp-mini-due.tone-warning {
  color: var(--warning);
}

/* 10. Semester Progress Capsule */
.sp-strip {
  display: flex;
  align-items: center;
  gap: 11px;
  width: 262px;
  height: 54px;
  padding: 0 10px 0 14px;
}
.sp-strip-icon {
  color: var(--sp-brand);
  display: grid;
  place-items: center;
}
.sp-strip-body {
  flex: 1;
  min-width: 0;
}
.sp-strip-title {
  display: block;
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.sp-strip-track {
  margin-top: 6px;
  height: 5px;
  border-radius: 999px;
  background: var(--sp-divider);
  overflow: hidden;
}
.sp-strip-fill {
  height: 100%;
  border-radius: 999px;
  background: linear-gradient(90deg, var(--sp-brand), #38bdf8);
  transition: width 320ms var(--ease-out);
}

/* 11. Notice Orb */
.sp-orb-wrap {
  position: relative;
}
.sp-orb-btn {
  position: relative;
  display: grid;
  place-items: center;
  width: 46px;
  height: 46px;
  padding: 0;
  border-radius: 50%;
  color: #f46e82;
  cursor: pointer;
}
.sp-orb-count {
  position: absolute;
  top: -5px;
  right: -11px;
  padding: 2px 7px;
  border-radius: 999px;
  background: rgba(100, 116, 139, 0.22);
  backdrop-filter: blur(8px);
  color: var(--sp-ink-2);
  font-size: 10.5px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.sp-notice-tabs {
  margin-bottom: 8px;
}
.sp-notice-list {
  display: flex;
  flex-direction: column;
  max-height: 240px;
  overflow-y: auto;
  scrollbar-width: thin;
}
.sp-notice-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  width: 100%;
  padding: 8px 6px;
  border: 0;
  border-bottom: 1px solid var(--sp-divider);
  border-radius: 8px;
  background: transparent;
  color: var(--sp-ink);
  text-align: left;
  cursor: pointer;
}
.sp-notice-row:last-child {
  border-bottom: 0;
}
.sp-notice-row:hover {
  background: var(--sp-divider);
}
.sp-notice-date {
  flex-shrink: 0;
  font-size: 11px;
  color: var(--sp-ink-3);
  font-variant-numeric: tabular-nums;
  line-height: 1.5;
}
.sp-notice-title {
  font-size: 12px;
  line-height: 1.5;
}

/* Studio Trigger & Slide-In Drawer */
.sp-studio-fab {
  position: fixed;
  top: 22px;
  right: 22px;
  z-index: 70;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 34px;
  padding: 0 13px;
  border: 1px solid var(--sp-card-border);
  border-radius: 999px;
  background: var(--sp-card-strong);
  color: var(--sp-ink);
  font-size: 12px;
  font-weight: 600;
  box-shadow: var(--shadow-sm);
  cursor: pointer;
  transition: right 280ms var(--ease-out);
}
.sp-studio-fab.active {
  right: 334px;
  background: var(--sp-brand);
  border-color: transparent;
  color: #ffffff;
}

.sp-drawer {
  position: fixed;
  top: 14px;
  right: 14px;
  bottom: 14px;
  z-index: 75;
  width: 306px;
  display: flex;
  flex-direction: column;
  border: 1px solid var(--sp-popover-border);
  border-radius: 26px;
  background: var(--sp-popover-bg);
  color: var(--sp-ink);
  box-shadow: var(--sp-popover-shadow);
  backdrop-filter: blur(22px);
  -webkit-backdrop-filter: blur(22px);
}
.sp-drawer-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
  padding: 16px 16px 12px;
  border-bottom: 1px solid var(--sp-divider);
}
.sp-drawer-head h2 {
  font-size: 14px;
  font-weight: 700;
}
.sp-drawer-head p {
  margin-top: 2px;
  font-size: 11.5px;
  color: var(--sp-ink-3);
}
.sp-drawer-scroll {
  flex: 1;
  overflow-y: auto;
  padding: 12px 16px 16px;
  scrollbar-width: thin;
}
.sp-drawer-label {
  margin: 14px 2px 7px;
  font-size: 11px;
  font-weight: 650;
  color: var(--sp-ink-3);
}
.sp-drawer-label:first-child {
  margin-top: 0;
}
.sp-palette-row {
  display: flex;
  gap: 6px;
}
.sp-palette-btn {
  flex: 1;
  height: 28px;
  border: 2px solid transparent;
  border-radius: 9px;
  color: #ffffff;
  font-size: 11px;
  font-weight: 650;
  cursor: pointer;
}
.sp-palette-btn.active {
  border-color: var(--sp-ink);
}
.sp-widget-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.sp-widget-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px;
  border-radius: 12px;
  background: var(--sp-divider);
}
.sp-widget-copy {
  min-width: 0;
}
.sp-widget-copy strong {
  display: block;
  font-size: 12.5px;
  font-weight: 600;
}
.sp-widget-copy small {
  display: block;
  margin-top: 1px;
  font-size: 10.5px;
  color: var(--sp-ink-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sp-drawer-foot {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  padding: 12px 16px;
  border-top: 1px solid var(--sp-divider);
}
@media (max-width: 1000px) {
  .sp-nav,
  .sp-mini:not(.sp-mini-wide) {
    width: 222px;
  }
  .sp-cal,
  .sp-today-card {
    width: 268px;
  }
  .sp-dock {
    gap: var(--space-8);
  }
}
@media (max-height: 735px) {
  .sp-art {
    height: 110px;
  }
  .sp-art-copy {
    transform: translateY(-9px);
  }
  .sp-art-caption {
    bottom: var(--space-8);
  }
  .sp-hero {
    padding: var(--space-16) 22px;
  }
  .sp-hero-avatar-btn {
    margin-bottom: var(--space-8);
  }
  .sp-hero-monogram {
    width: 66px;
    height: 66px;
  }
  .sp-clock-screen {
    height: 70px;
  }
  .sp-cal {
    padding: 14px var(--space-16) var(--space-12);
  }
  .sp-cal-head {
    margin-bottom: var(--space-8);
  }
  .sp-cal-day {
    height: 28px;
  }
  .sp-today-card {
    padding: var(--space-12) 14px;
  }
  .sp-today-list {
    max-height: 82px;
  }
}
</style>
