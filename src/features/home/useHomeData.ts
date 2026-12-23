import { computed, onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue';
import { bridge, native } from '../../shared/bridge';
import { applyCached, cacheName } from '../../shared/cache';
import { examEntries, type ExamEntry } from '../../shared/domain';
import { loadLmsTodos } from '../campus/campusOverview';
import { campusTodoCount } from '../campus/campusNav';
import type { AccountStatus, Exams, LmsTodos } from '../../types';
import { normalizeHomeTodos, type HomeTodoRow } from './homeModel';

const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

/**
 * Real-data loader for Home: reads cached & live LMS homework todos (`lmsTodos`)
 * and current-term exam rows (`exams`). Respects account isolation via a
 * generation counter and never invents mock numbers when disconnected.
 */
export function useHomeData(account: Ref<AccountStatus>, now: Ref<Date>) {
  const todos = ref<HomeTodoRow[]>([]);
  const todosLoading = ref(false);
  const todosError = ref('');

  const rawExams = ref<Exams | null>(null);
  const examsLoading = ref(false);
  const examsError = ref('');

  let generation = 0;
  let disposed = false;

  const minuteStamp = computed(() => Math.floor(now.value.getTime() / 60_000) * 60_000);

  const exams = computed<ExamEntry[]>(() =>
    rawExams.value?.rows.length
      ? examEntries(rawExams.value.rows, new Date(minuteStamp.value))
      : [],
  );

  const accountKey = computed(() =>
    account.value.connected
      ? `${account.value.studentId ?? account.value.name ?? ''}:${account.value.degree ?? ''}`
      : '',
  );

  async function loadTodos(force = false) {
    if (!native || !account.value.connected) return;
    const own = generation;
    todosLoading.value = true;
    todosError.value = '';
    try {
      await applyCached<LmsTodos>('lmsTodos', undefined, (cached) => {
        if (disposed || own !== generation || !Array.isArray(cached.items)) return;
        if (!todos.value.length) todos.value = normalizeHomeTodos(cached.items);
        campusTodoCount.value = cached.items.length;
      });
      const fresh = await loadLmsTodos(force);
      if (disposed || own !== generation) return;
      if (Array.isArray(fresh.items)) {
        todos.value = normalizeHomeTodos(fresh.items);
        campusTodoCount.value = fresh.items.length;
      }
    } catch (error) {
      if (!disposed && own === generation) {
        todosError.value = errorText(error);
      }
    } finally {
      if (!disposed && own === generation) todosLoading.value = false;
    }
  }

  async function loadExams(force = false) {
    if (!native || !account.value.connected) return;
    const own = generation;
    examsLoading.value = true;
    examsError.value = '';
    const params = { term: null };
    try {
      await applyCached<Exams>('exams', params, (cached) => {
        if (disposed || own !== generation) return;
        if (!rawExams.value) rawExams.value = cached;
      });
      const fresh = (await bridge.schoolQuery(
        { type: 'exams', term: null },
        cacheName('exams', params),
        force,
      )) as Exams;
      if (disposed || own !== generation) return;
      if (fresh && Array.isArray(fresh.rows)) rawExams.value = fresh;
    } catch (error) {
      if (!disposed && own === generation) {
        examsError.value = errorText(error);
      }
    } finally {
      if (!disposed && own === generation) examsLoading.value = false;
    }
  }

  async function refreshAll(force = false) {
    if (!native || !account.value.connected) return;
    await Promise.allSettled([loadTodos(force), loadExams(force)]);
  }

  watch(
    accountKey,
    (key) => {
      generation += 1;
      todos.value = [];
      todosError.value = '';
      rawExams.value = null;
      examsError.value = '';
      if (key) void refreshAll(false);
    },
    { immediate: false },
  );

  onMounted(() => {
    if (account.value.connected) void refreshAll(false);
  });

  onBeforeUnmount(() => {
    disposed = true;
  });

  return {
    todos,
    todosLoading,
    todosError,
    exams,
    examsLoading,
    examsError,
    refreshAll,
  };
}
