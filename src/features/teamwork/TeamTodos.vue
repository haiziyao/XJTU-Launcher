<script setup lang="ts">
import { computed } from 'vue';
import { Check, RotateCcw, Trash2 } from 'lucide-vue-next';
import type { TeamTodo } from '../../types';
import { levelText } from './format';

/**
 * 待办：待处理 / 已完成 / 已删除三段，不另做筛选页签。删除是逻辑删除，历史段
 * 给出恢复入口。改动只落在本地这份数据上，接口就绪后换成 PATCH。
 */
const todos = defineModel<TeamTodo[]>('todos', { required: true });

const pending = computed(() =>
  todos.value
    .filter((item) => !item.doneAt && !item.deletedAt)
    .sort((a, b) => (a.dueDate < b.dueDate ? -1 : a.dueDate > b.dueDate ? 1 : 0)),
);
const done = computed(() => todos.value.filter((item) => item.doneAt && !item.deletedAt));
const removed = computed(() => todos.value.filter((item) => item.deletedAt));

const today = new Date().toISOString().slice(0, 10);

function patch(id: string, change: Partial<TeamTodo>) {
  todos.value = todos.value.map((item) => (item.id === id ? { ...item, ...change } : item));
}
const complete = (id: string) => patch(id, { doneAt: today });
const reopen = (id: string) => patch(id, { doneAt: null });
const remove = (id: string) => patch(id, { deletedAt: today });
const restore = (id: string) => patch(id, { deletedAt: null });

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
      <div class="tw-group">待处理 · {{ pending.length }}</div>
      <div v-for="item in pending" :key="item.id" class="tw-row">
        <label class="tw-check">
          <input type="checkbox" @change="complete(item.id)" />
          <span></span>
        </label>
        <div>
          <div class="tt">{{ item.title }}</div>
          <div v-if="item.detail" class="note">{{ item.detail }}</div>
          <div class="tagline">
            <span class="tw-pill" :class="item.level">
              <i class="tw-dot" :class="item.level"></i>{{ levelText(item.level) }}
            </span>
            <span :class="{ overdue: due(item).overdue }">{{ due(item).text }}</span>
            <span>·</span>
            <span>{{ item.createdBy }} 创建于 {{ shortDate(item.createdAt) }}</span>
          </div>
        </div>
        <div class="tw-actions">
          <button @click="remove(item.id)"><Trash2 :size="12" />删除</button>
        </div>
      </div>
      <p v-if="!pending.length" class="tw-empty">没有待处理的待办。</p>

      <div v-if="done.length" class="tw-group">已完成 · {{ done.length }}</div>
      <div v-for="item in done" :key="item.id" class="tw-row is-done">
        <label class="tw-check">
          <input type="checkbox" checked @change="reopen(item.id)" />
          <span></span>
        </label>
        <div>
          <div class="tt">{{ item.title }}</div>
          <div class="tagline">
            <span>{{ item.createdBy }} 完成于 {{ shortDate(item.doneAt ?? '') }}</span>
          </div>
        </div>
        <div class="tw-actions">
          <button @click="reopen(item.id)"><Check :size="12" />重新打开</button>
        </div>
      </div>

      <div v-if="removed.length" class="tw-group">已删除 · {{ removed.length }}</div>
      <div v-for="item in removed" :key="item.id" class="tw-row is-removed">
        <div>
          <div class="tt">{{ item.title }}</div>
          <div class="tagline">
            <span>{{ item.createdBy }} 删除于 {{ shortDate(item.deletedAt ?? '') }}</span>
          </div>
        </div>
        <div class="tw-actions">
          <button @click="restore(item.id)"><RotateCcw :size="12" />恢复</button>
        </div>
      </div>
      <p v-if="removed.length" class="tw-footnote">删除的待办保留 30 天，之后自动清除。</p>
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
.tw-group {
  padding: 16px 0 4px;
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.tw-row {
  display: grid;
  grid-template-columns: 16px minmax(0, 1fr) auto;
  gap: 11px;
  align-items: start;
  padding: 13px 4px 14px;
  border-bottom: 1px solid var(--divider);
}
.tw-row.is-removed {
  grid-template-columns: minmax(0, 1fr) auto;
}
.tw-row .tt {
  color: var(--text);
  font-size: 13px;
  font-weight: 500;
  line-height: 1.55;
}
.tw-row.is-done .tt {
  color: var(--text-secondary);
  font-weight: 400;
  text-decoration: line-through;
  text-decoration-color: var(--border-strong);
}
.tw-row.is-removed .tt {
  color: var(--text-tertiary);
  font-weight: 400;
}
.tw-row .note {
  margin-top: 4px;
  color: var(--text-secondary);
  font-size: 12px;
  line-height: 1.65;
}
.tw-row .tagline {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-top: 7px;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tagline .overdue {
  color: var(--danger);
}
/* 勾选框沿用原生 input 的可访问性与键盘行为，只换外观。 */
.tw-check {
  display: grid;
  place-items: center;
  width: 15px;
  height: 15px;
  margin-top: 2px;
}
.tw-check input {
  position: absolute;
  width: 15px;
  height: 15px;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}
.tw-check span {
  width: 15px;
  height: 15px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-xs);
  background: var(--control-bg);
}
.tw-check input:checked + span {
  border-color: var(--accent);
  background: var(--accent);
}
.tw-check input:checked + span::after {
  content: '';
  display: block;
  width: 7px;
  height: 4px;
  margin: 4px auto 0;
  border-bottom: 1.6px solid #fff;
  border-left: 1.6px solid #fff;
  transform: rotate(-45deg);
}
.tw-check input:focus-visible + span {
  outline: none;
  box-shadow: var(--focus-ring);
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
.tw-actions button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 4px;
  border: 0;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-tertiary);
  font-size: 12px;
  white-space: nowrap;
}
.tw-actions button:hover {
  background: var(--surface-hover);
  color: var(--text);
}
.tw-actions button:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.tw-footnote {
  margin-top: 10px;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
</style>
