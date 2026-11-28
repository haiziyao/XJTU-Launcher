<script setup lang="ts">
import { computed, ref } from 'vue';
import { Check, Circle, LoaderCircle, RotateCcw, Trash2 } from 'lucide-vue-next';
import type { TeamTodo, TeamTodoInput, TeamTodoLevel, TeamTodoPatch } from '../../types';
import SettingGroup from '../../components/ui/SettingGroup.vue';
import SettingRow from '../../components/ui/SettingRow.vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiIconButton from '../../components/ui/UiIconButton.vue';
import { bridge } from '../../shared/bridge';
import { errorText, levelText, localToday } from './format';

/**
 * 待办：待处理 / 已完成 / 已删除三段，不另做筛选页签。删除是逻辑删除，历史段
 * 给出恢复入口；写操作直接走 ApiHub，成功后由页面重新拉取列表。
 */
const props = defineProps<{ orgId: string; canWrite: boolean }>();
const emit = defineEmits<{ refresh: [] }>();
const todos = defineModel<TeamTodo[]>('todos', { required: true });
const creating = defineModel<boolean>('creating', { default: false });

const today = localToday();
const busy = ref('');
const saving = ref(false);
const error = ref('');
const draft = ref({ title: '', level: 'medium', dueDate: today, detail: '' });

const levels: { value: TeamTodoLevel; label: string }[] = [
  { value: 'critical', label: '紧急' },
  { value: 'high', label: '较高' },
  { value: 'medium', label: '一般' },
  { value: 'low', label: '较低' },
];

const pending = computed(() =>
  todos.value
    .filter((item) => !item.doneAt && !item.deletedAt)
    .sort((a, b) => (a.dueDate < b.dueDate ? -1 : a.dueDate > b.dueDate ? 1 : 0)),
);
const done = computed(() => todos.value.filter((item) => item.doneAt && !item.deletedAt));
const removed = computed(() => todos.value.filter((item) => item.deletedAt));

async function patch(id: string, change: Omit<TeamTodoPatch, 'orgId'>) {
  if (!props.canWrite) return;
  busy.value = id;
  error.value = '';
  try {
    await bridge.teamworkPatchTodo(id, { orgId: props.orgId, ...change });
    emit('refresh');
  } catch (value) {
    error.value = errorText(value);
  } finally {
    busy.value = '';
  }
}

const complete = (id: string) => patch(id, { done: true });
const reopen = (id: string) => patch(id, { done: false });
const remove = (id: string) => patch(id, { deleted: true });
const restore = (id: string) => patch(id, { deleted: false });

async function create() {
  if (!props.canWrite || saving.value) return;
  const title = draft.value.title.trim();
  if (!title) return;
  const input: TeamTodoInput = {
    orgId: props.orgId,
    title,
    level: draft.value.level as TeamTodoLevel,
    dueDate: draft.value.dueDate || today,
    detail: draft.value.detail,
  };
  saving.value = true;
  error.value = '';
  try {
    await bridge.teamworkCreateTodo(input);
    creating.value = false;
    draft.value = { title: '', level: 'medium', dueDate: today, detail: '' };
    emit('refresh');
  } catch (value) {
    error.value = errorText(value);
  } finally {
    saving.value = false;
  }
}

/** 截止日期只剩几天：过期或今天单独标出来，其余只显示日期。 */
function due(item: TeamTodo): { text: string; overdue: boolean } {
  const days = Math.round(
    (Date.parse(`${item.dueDate}T00:00:00`) - Date.parse(`${today}T00:00:00`)) / 86_400_000,
  );
  if (days < 0) return { text: `已过期 ${-days} 天`, overdue: true };
  if (days === 0) return { text: '今天截止', overdue: true };
  return { text: `截止 ${item.dueDate}`, overdue: false };
}
const shortDate = (date: string) => date.slice(5);
</script>

<template>
  <div class="tw-scroll">
    <div class="tw-single">
      <form v-if="creating && canWrite" class="tw-creator" @submit.prevent="create">
        <input
          v-model="draft.title"
          class="text-field"
          placeholder="待办标题"
          maxlength="120"
          aria-label="待办标题"
        />
        <div class="tw-creator-row">
          <select v-model="draft.level" class="text-field" aria-label="紧急程度">
            <option v-for="item in levels" :key="item.value" :value="item.value">
              {{ item.label }}
            </option>
          </select>
          <input v-model="draft.dueDate" type="date" class="text-field" aria-label="截止日期" />
          <input
            v-model="draft.detail"
            class="text-field grow"
            placeholder="说明（可选）"
            maxlength="1000"
            aria-label="说明"
          />
        </div>
        <div class="tw-creator-actions">
          <UiButton size="sm" type="button" :disabled="saving" @click="creating = false"
            >取消</UiButton
          >
          <UiButton
            size="sm"
            variant="primary"
            type="submit"
            :disabled="saving || !draft.title.trim()"
            >{{ saving ? '创建中…' : '创建' }}</UiButton
          >
        </div>
      </form>

      <p v-if="error" class="tw-empty tw-error">{{ error }}</p>

      <SettingGroup :title="`待处理 · ${pending.length}`">
        <SettingRow v-for="item in pending" :key="item.id">
          <template #leading>
            <UiIconButton
              v-if="canWrite"
              :label="`标记完成：${item.title}`"
              variant="accent"
              :disabled="busy === item.id"
              @click="complete(item.id)"
            >
              <LoaderCircle v-if="busy === item.id" :size="16" class="spinning" />
              <Circle v-else :size="17" />
            </UiIconButton>
            <span v-else class="tw-todo-status"><Circle :size="16" /></span>
          </template>
          <template #title>
            <span class="tw-todo-title">{{ item.title }}</span>
          </template>
          <template #description>
            <span class="tw-todo-desc">
              <span v-if="item.detail" class="tw-todo-note">{{ item.detail }}</span>
              <span class="tw-todo-meta">
                <span class="tw-pill" :class="item.level">
                  <i class="tw-dot" :class="item.level"></i>{{ levelText(item.level) }}
                </span>
                <span :class="{ overdue: due(item).overdue }">{{ due(item).text }}</span>
                <span>·</span>
                <span>{{ item.createdBy }} 创建于 {{ shortDate(item.createdAt) }}</span>
              </span>
            </span>
          </template>
          <template v-if="canWrite" #default>
            <UiIconButton
              :label="`删除待办：${item.title}`"
              variant="danger"
              :disabled="busy === item.id"
              @click="remove(item.id)"
            >
              <Trash2 :size="14" />
            </UiIconButton>
          </template>
        </SettingRow>
        <SettingRow v-if="!pending.length" title="没有待处理的待办" />
      </SettingGroup>

      <SettingGroup v-if="done.length" :title="`已完成 · ${done.length}`">
        <SettingRow v-for="item in done" :key="item.id">
          <template #leading>
            <span class="tw-todo-status done"><Check :size="16" /></span>
          </template>
          <template #title>
            <span class="tw-todo-title done">{{ item.title }}</span>
          </template>
          <template #description>
            <span class="tw-todo-meta">
              {{ item.createdBy }} 完成于 {{ shortDate(item.doneAt ?? '') }}
            </span>
          </template>
          <template v-if="canWrite" #default>
            <UiButton
              size="sm"
              variant="ghost"
              :disabled="busy === item.id"
              @click="reopen(item.id)"
            >
              <RotateCcw :size="13" />
              <span>重新打开</span>
            </UiButton>
          </template>
        </SettingRow>
      </SettingGroup>

      <SettingGroup
        v-if="removed.length"
        :title="`已删除 · ${removed.length}`"
        footnote="删除的待办保留 30 天，之后自动清除。"
      >
        <SettingRow v-for="item in removed" :key="item.id">
          <template #leading>
            <span class="tw-todo-status"><Trash2 :size="16" /></span>
          </template>
          <template #title>
            <span class="tw-todo-title removed">{{ item.title }}</span>
          </template>
          <template #description>
            <span class="tw-todo-meta">
              {{ item.createdBy }} 删除于 {{ shortDate(item.deletedAt ?? '') }}
            </span>
          </template>
          <template v-if="canWrite" #default>
            <UiButton
              size="sm"
              variant="ghost"
              :disabled="busy === item.id"
              @click="restore(item.id)"
            >
              <RotateCcw :size="13" />
              <span>恢复</span>
            </UiButton>
          </template>
        </SettingRow>
      </SettingGroup>
    </div>
  </div>
</template>

<style scoped>
.tw-scroll {
  height: 100%;
  overflow-y: auto;
  scrollbar-gutter: stable;
}
.tw-single {
  max-width: 720px;
}
.tw-creator {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 4px 0 6px;
  padding: 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface-subtle);
}
.tw-creator-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.tw-creator-row select {
  width: 96px;
}
.tw-creator-row input[type='date'] {
  width: 148px;
}
.tw-creator-row .grow {
  flex: 1;
  min-width: 0;
}
.tw-creator-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
/* 待办行沿用 SettingRow 的骨架，这里只补状态图标与多行说明。 */
.tw-todo-status {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  color: var(--text-tertiary);
}
.tw-todo-status.done {
  color: var(--success);
}
.tw-todo-title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tw-todo-title.done {
  color: var(--text-secondary);
  font-weight: 400;
  text-decoration: line-through;
  text-decoration-color: var(--border-strong);
}
.tw-todo-title.removed {
  color: var(--text-tertiary);
  font-weight: 400;
}
.tw-todo-desc {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}
.tw-todo-note {
  color: var(--text-secondary);
  font-size: 12px;
  line-height: 1.55;
  white-space: normal;
}
.tw-todo-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 7px;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-todo-meta .overdue {
  color: var(--danger);
}
/* 说明可能换行，SettingRow 默认的小字是单行省略。 */
:deep(.setting-row-copy > small) {
  white-space: normal;
}
.tw-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 19px;
  padding: 0 7px;
  border-radius: var(--radius-full);
  background: var(--surface-sunken);
  color: var(--text-secondary);
  font-size: 11px;
}
.tw-pill.critical {
  background: var(--danger-soft);
  color: var(--danger);
}
.tw-pill.high {
  background: var(--warning-soft);
  color: var(--warning);
}
.tw-error {
  color: var(--danger);
}
</style>
