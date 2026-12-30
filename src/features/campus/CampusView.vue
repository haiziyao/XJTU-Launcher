<script setup lang="ts">
import { computed, ref, type Component } from 'vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import CampusOverview from './pages/profile/CampusOverview.vue';
import CampusTodos from './pages/study/CampusTodos.vue';
import CampusNotices from './pages/info/CampusNotices.vue';
import CampusLms from './pages/study/CampusLms.vue';
import CampusCourseFiles from './pages/study/CampusCourseFiles.vue';
import CampusGrades from './pages/academic/CampusGrades.vue';
import CampusExams from './pages/academic/CampusExams.vue';
import CampusEvaluations from './pages/academic/CampusEvaluations.vue';
import CampusRooms from './pages/academic/CampusRooms.vue';
import CampusCourses from './pages/academic/CampusCourses.vue';
import CampusCard from './pages/profile/CampusCard.vue';
import CampusVenue from './pages/reservations/CampusVenue.vue';
import CampusAttendance from './pages/academic/CampusAttendance.vue';
import CampusFitness from './pages/profile/CampusFitness.vue';
import CampusProfile from './pages/profile/CampusProfile.vue';
import CampusCalendar from './pages/academic/CampusCalendar.vue';
import CampusFaculty from './pages/academic/CampusFaculty.vue';
import CampusYellowPage from './pages/info/CampusYellowPage.vue';
import CampusBus from './pages/reservations/CampusBus.vue';
import CampusFitnessBooking from './pages/profile/CampusFitnessBooking.vue';
import CampusRun from './pages/profile/CampusRun.vue';
import CampusLeave from './pages/academic/CampusLeave.vue';
import CampusInbox from './pages/info/CampusInbox.vue';
import CampusLibraryBooking from './pages/reservations/CampusLibraryBooking.vue';
import CampusTextbook from './pages/academic/CampusTextbook.vue';
import CampusCoupons from './pages/profile/CampusCoupons.vue';
import CampusGste from './pages/academic/CampusGste.vue';
import CampusSportsCourse from './pages/profile/CampusSportsCourse.vue';
import { ensureDirectSession } from './campusSession';
import { campusLastSection, campusNoticeCount, campusTodoCount } from './campusNav';
import { provideCampusHeader } from './campusHeader';

/**
 * 畅行校园 workspace (layout v2, direction B): one header row with the primary
 * partitions, one row with the section tabs, then a three-column master–detail
 * body. Sections the backend cannot serve stay in the tabs, disabled with their
 * reason, instead of disappearing.
 */
const props = withDefaults(
  defineProps<{
    name: string;
    /** `all` is 畅行校园; the other two are the focused campus plugins. */
    preset?: 'all' | 'reservations' | 'profile';
    accessMode: 'direct' | 'webvpn' | null;
    directSession?: boolean;
    /** The avatar the user configured, for pages that show the student. */
    avatar?: string | null;
    /** Graduate accounts see GSTE on the 评教 tab instead of the本科 page. */
    degree?: 'undergraduate' | 'postgraduate' | null;
  }>(),
  { preset: 'all', directSession: false, avatar: null, degree: null },
);
const emit = defineEmits<{
  'direct-session': [];
  capture: [target: { activity: number; course: number | null; title: string }];
}>();

const tool = ref('');
const error = ref('');
const directReady = ref(false);
const hasDirect = computed(() => props.directSession || directReady.value);
const onWebVpn = computed(() => props.accessMode === 'webvpn');
// These services reject the WebVPN session itself; a direct login unlocks them.
// The venue and library systems use their own logins and are always attempted.
const DIRECT_ONLY = ['card', 'fitness', 'sportsCourse'];
const vpnBlocked = (id: string) => onWebVpn.value && !hasDirect.value && DIRECT_ONLY.includes(id);

// Tools and meta for the section row are rendered by the page but belong to
// the shell's row; pages teleport into these two elements.
const metaTarget = ref<HTMLElement | null>(null);
const toolsTarget = ref<HTMLElement | null>(null);
const actionsTarget = ref<HTMLElement | null>(null);
provideCampusHeader({ meta: metaTarget, tools: toolsTarget, actions: actionsTarget });

const views: Record<string, Component> = {
  overview: CampusOverview,
  notices: CampusNotices,
  todo: CampusTodos,
  lms: CampusLms,
  courseFiles: CampusCourseFiles,
  grades: CampusGrades,
  exams: CampusExams,
  evaluations: CampusEvaluations,
  rooms: CampusRooms,
  courses: CampusCourses,
  calendar: CampusCalendar,
  faculty: CampusFaculty,
  yellowPage: CampusYellowPage,
  bus: CampusBus,
  fitnessBooking: CampusFitnessBooking,
  run: CampusRun,
  leave: CampusLeave,
  inbox: CampusInbox,
  card: CampusCard,
  library: CampusLibraryBooking,
  libraryBooking: CampusLibraryBooking,
  textbook: CampusTextbook,
  coupons: CampusCoupons,
  sportsCourse: CampusSportsCourse,
  venues: CampusVenue,
  attendance: CampusAttendance,
  fitness: CampusFitness,
  profile: CampusProfile,
};

const SECTIONS: Record<string, { title: string; group?: string }> = {
  overview: { title: '概览', group: 'me' },
  todo: { title: '待办' },
  notices: { title: '通知', group: 'info' },
  yellowPage: { title: '校园黄页', group: 'info' },
  lms: { title: '思源学堂', group: 'study' },
  courseFiles: { title: '课程资料', group: 'study' },
  grades: { title: '成绩', group: 'academic' },
  exams: { title: '考试', group: 'academic' },
  evaluations: { title: '评教', group: 'academic' },
  rooms: { title: '空闲教室', group: 'academic' },
  courses: { title: '全校课程', group: 'academic' },
  calendar: { title: '校历', group: 'academic' },
  faculty: { title: '教师信息', group: 'academic' },
  card: { title: '校园卡', group: 'me' },
  library: { title: '图书馆', group: 'booking' },
  libraryBooking: { title: '图书馆预约', group: 'booking' },
  textbook: { title: '教材', group: 'academic' },
  coupons: { title: '加餐券', group: 'me' },
  sportsCourse: { title: '体育课成绩', group: 'me' },
  venues: { title: '场馆', group: 'booking' },
  bus: { title: '校车', group: 'booking' },
  attendance: { title: '考勤', group: 'academic' },
  fitness: { title: '体测', group: 'me' },
  fitnessBooking: { title: '体测预约', group: 'me' },
  run: { title: '乐跑', group: 'me' },
  inbox: { title: '门户', group: 'info' },
  leave: { title: '请假', group: 'academic' },
  profile: { title: '学籍档案', group: 'me' },
};

// 全校课程 is hidden from the tabs for now (2026-11-12). The page, view
// mapping and section entry stay in the code, so restoring the tab is only a
// matter of putting 'courses' back into the list.
const HIDDEN_SECTIONS = new Set(['courses']);

type Group = { id: string; title: string; children: string[] };

// 生活 is gone: 预约中心 and 个人画像 are separate default-enabled plugins
// (see plugins/cn.xjtu.campus-*). 考勤 stays with 学业.
const PRESET_GROUPS: Record<'all' | 'reservations' | 'profile', Group[]> = {
  all: [
    { id: 'info', title: '信息', children: ['inbox', 'notices', 'yellowPage'] },
    { id: 'study', title: '学习', children: ['lms', 'courseFiles'] },
    {
      id: 'academic',
      title: '学业',
      children: [
        'grades',
        'exams',
        'evaluations',
        'rooms',
        'calendar',
        'attendance',
        'textbook',
        'leave',
      ],
    },
  ],
  reservations: [
    { id: 'booking', title: '预约', children: ['library', 'libraryBooking', 'venues', 'bus'] },
  ],
  profile: [
    {
      id: 'me',
      title: '个人画像',
      children: [
        'overview',
        'card',
        'coupons',
        'fitness',
        'fitnessBooking',
        'run',
        'sportsCourse',
        'profile',
      ],
    },
  ],
};
const groups = computed(() => PRESET_GROUPS[props.preset]);

// A fresh launch opens the first section; within one run the page remembers
// where the user was, so leaving and coming back does not reset it. The memory
// lives in module scope only, so quitting the app starts from the first page.
const DEFAULT_TOOL: Record<'all' | 'reservations' | 'profile', string> = {
  all: 'todo',
  reservations: 'library',
  profile: 'overview',
};
function firstAvailable(): string {
  const children = groups.value[0].children;
  return children.find((id) => !vpnBlocked(id) && !HIDDEN_SECTIONS.has(id)) ?? children[0];
}
const preferred = campusLastSection[props.preset] ?? DEFAULT_TOOL[props.preset];
tool.value =
  views[preferred] && !vpnBlocked(preferred) && !HIDDEN_SECTIONS.has(preferred)
    ? preferred
    : firstAvailable();

const activeView = computed<Component | undefined>(() => {
  if (tool.value === 'evaluations' && props.degree === 'postgraduate') {
    return CampusGste;
  }
  return views[tool.value];
});
const activePrimary = computed(() => SECTIONS[tool.value]?.group ?? tool.value);
const activeGroup = computed(() => groups.value.find((group) => group.id === activePrimary.value));
const secondaryItems = computed(
  () =>
    activeGroup.value?.children
      .filter((id) => views[id])
      .map((id) => ({ id, title: SECTIONS[id].title })) ?? [],
);
// The focused plugins open one group, so their first row is just the plugin
// name and the section tabs below; only 畅行校园 needs partition tabs.
const primaryTabs = computed<{ id: string; title: string; count?: number | null }[]>(() =>
  props.preset === 'all'
    ? [
        { id: 'todo', title: '待办', count: campusTodoCount.value },
        { id: 'info', title: '信息', count: campusNoticeCount.value },
        { id: 'study', title: '学习' },
        { id: 'academic', title: '学业' },
      ]
    : [],
);

// Quick switches inside a group (学习 → 资料库 → 学习) return to the section the
// user last had open there, not always the first child.
const lastByGroup = new Map<string, string>();

/** Direct-only sections log in on demand; a failed login explains itself. */
async function openDirect(id: string): Promise<boolean> {
  if (!vpnBlocked(id)) return true;
  try {
    await ensureDirectSession();
    directReady.value = true;
    emit('direct-session');
    return true;
  } catch (e) {
    console.error('[campus] direct login', id, e);
    error.value = e instanceof Error ? e.message : String(e);
    return false;
  }
}

async function select(id: string) {
  if (!views[id]) return;
  error.value = '';
  if (!(await openDirect(id))) return;
  tool.value = id;
  error.value = '';
  const group = SECTIONS[id]?.group;
  if (group) lastByGroup.set(group, id);
  campusLastSection[props.preset] = id;
}

function selectPrimary(id: string) {
  if (SECTIONS[id] && !SECTIONS[id].group) {
    void select(id);
    return;
  }
  const group = groups.value.find((entry) => entry.id === id);
  if (!group) return;
  const remembered = lastByGroup.get(id);
  const target = remembered && group.children.includes(remembered) ? remembered : group.children[0];
  void select(target);
}
</script>

<template>
  <section
    class="campus-v2"
    :class="{ 'library-browser': tool === 'library' || tool === 'libraryBooking' }"
  >
    <header class="cv-top">
      <h1 class="cv-title">{{ name }}</h1>
      <nav v-if="primaryTabs.length" class="cv-ptabs" aria-label="校园分区">
        <template v-for="(tab, index) in primaryTabs" :key="tab.id">
          <span v-if="index === 2" class="cv-vsep" aria-hidden="true"></span>
          <button
            type="button"
            class="cv-ptab"
            :class="{ on: activePrimary === tab.id }"
            :aria-current="activePrimary === tab.id ? 'page' : undefined"
            @click="selectPrimary(tab.id)"
          >
            {{ tab.title }}<span v-if="tab.count != null" class="n">{{ tab.count }}</span>
          </button>
        </template>
      </nav>
      <div ref="actionsTarget" class="cv-top-right"></div>
    </header>

    <!-- Grouped sections keep this row for their tabs; the page meta then sits
         with the tools on the right instead of being wedged among the tabs. -->
    <div class="cv-sub">
      <nav class="cv-tabs" aria-label="校园功能">
        <button
          v-for="item in secondaryItems"
          :key="item.id"
          type="button"
          class="cv-stab"
          :class="{ on: tool === item.id }"
          :aria-current="tool === item.id ? 'page' : undefined"
          @click="select(item.id)"
        >
          {{ item.title }}
        </button>
      </nav>
      <div ref="metaTarget" class="cv-head-meta" :class="{ push: !!activeGroup }"></div>
      <div ref="toolsTarget" class="cv-tools"></div>
    </div>

    <InlineAlert v-if="error" tone="error" :title="error" />

    <div class="cv-body">
      <CampusOverview
        v-if="tool === 'overview'"
        :access-mode="accessMode"
        :direct-session="hasDirect"
        :avatar="avatar"
        @open-section="select"
      />
      <CampusTodos v-else-if="tool === 'todo'" @open-section="select" />
      <CampusProfile v-else-if="tool === 'profile'" :avatar="avatar" />
      <CampusLibraryBooking
        v-else-if="tool === 'library' || tool === 'libraryBooking'"
        :booking="tool === 'libraryBooking'"
        @book="select('libraryBooking')"
      />
      <component :is="activeView" v-else @capture="emit('capture', $event)" />
    </div>
  </section>
</template>
