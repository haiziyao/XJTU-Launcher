<script setup lang="ts">
import { computed } from 'vue';
import { FileText, Image as ImageIcon } from 'lucide-vue-next';
import type { TeamExperiment, TeamFile, TeamProject, TeamTodo } from '../../types';
import { fileKind, fileLabel, formatSize, levelText, roleText } from './format';

const props = defineProps<{
  project: TeamProject;
  experiments: TeamExperiment[];
  todos: TeamTodo[];
  attachments: TeamFile[];
  isLeader: boolean;
}>();
const emit = defineEmits<{
  'open-record': [id: string];
  'open-todos': [];
  'open-files': [];
  'open-members': [];
}>();

/** Most recent first, capped so the overview stays one screen. */
const recent = computed(() =>
  [...props.experiments]
    .sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0))
    .slice(0, 6),
);
const span = computed(() => {
  const dates = props.experiments.map((item) => item.date).sort();
  if (!dates.length) return '';
  const first = dates[0].slice(0, 7).replace('-', ' 年 ') + ' 月';
  const last = dates[dates.length - 1].slice(0, 7).replace('-', ' 年 ') + ' 月';
  return first === last
    ? first
    : `${dates[0].slice(0, 7).replace('-', '-')} 至 ${dates[dates.length - 1].slice(0, 7)}`;
});
const initials = computed(() =>
  props.project.members.slice(0, 5).map((member) => ({
    id: member.id,
    initial: member.name.slice(0, 1),
    advisor: member.role === 'viewer',
  })),
);
const visibleMembers = computed(() => props.project.members.slice(0, 5));
const extraMembers = computed(() => Math.max(0, props.project.members.length - 5));
const shortDate = (date: string) => date.slice(5);
</script>

<template>
  <div class="tw-scroll">
    <p class="tw-intro">{{ project.intro }}</p>
    <div class="tw-meta">
      <span class="tw-avatars">
        <span v-for="member in initials" :key="member.id" :class="{ t: member.advisor }">
          {{ member.initial }}
        </span>
      </span>
      <span>{{ project.members.length }} 位成员</span>
      <span class="sep"></span>
      <div class="tw-steps">
        <template v-for="(step, index) in project.progressSteps" :key="step">
          <span v-if="index" class="link"></span>
          <span
            class="tw-step"
            :class="{ done: index < project.currentStep, now: index === project.currentStep }"
          >
            <i></i>{{ step }}
          </span>
        </template>
      </div>
      <span class="sep"></span>
      <span>最近更新于 {{ project.updatedAt.slice(5) }}</span>
    </div>

    <div class="tw-home">
      <div>
        <div class="tw-block-head">
          <h2>最近记录</h2>
          <span class="count">{{ experiments.length }} 条 · {{ span }}</span>
          <button class="tw-more" @click="emit('open-record', recent[0]?.id ?? '')">
            全部记录
          </button>
        </div>
        <button
          v-for="item in recent"
          :key="item.id"
          class="tw-rec"
          @click="emit('open-record', item.id)"
        >
          <span class="d">{{ shortDate(item.date) }}</span>
          <span>
            <span class="t">{{ item.title }}</span>
            <span class="x">{{ item.summary }}</span>
          </span>
          <span class="by">
            {{ item.recorder }}
            <span v-if="item.imageCount" class="imgs">
              <ImageIcon :size="12" />{{ item.imageCount }}
            </span>
          </span>
        </button>
        <p v-if="!recent.length" class="tw-empty">这个项目还没有实验记录。</p>
      </div>

      <aside class="tw-side">
        <section>
          <h3>
            成员
            <button class="tw-more" @click="emit('open-members')">
              {{ isLeader ? '管理' : '查看' }}
            </button>
          </h3>
          <div v-for="member in visibleMembers" :key="member.id" class="tw-member-mini">
            <span class="tw-member-avatar">{{ member.name.slice(0, 1) }}</span>
            <span class="tw-member-name">{{ member.name }}</span>
            <span class="tw-member-role">{{ roleText(member.role) }}</span>
          </div>
          <p v-if="extraMembers" class="tw-empty">另有 {{ extraMembers }} 位成员</p>
          <p v-if="!project.members.length" class="tw-empty">还没有成员。</p>
        </section>
        <section>
          <h3>
            待办
            <button class="tw-more" @click="emit('open-todos')">全部</button>
          </h3>
          <div v-for="item in todos" :key="item.id" class="tw-todo">
            <span class="box"></span>
            <span>
              <span class="tt">{{ item.title }}</span>
              <span class="tm">
                <i class="tw-dot" :class="item.level"></i>{{ levelText(item.level) }}
                <span>·</span>截止 {{ shortDate(item.dueDate) }}
              </span>
            </span>
          </div>
          <p v-if="!todos.length" class="tw-empty">没有待处理的待办。</p>
        </section>
        <section>
          <h3>
            附件
            <button class="tw-more" @click="emit('open-files')">组织文件</button>
          </h3>
          <div v-for="item in attachments" :key="item.id" class="tw-file-mini">
            <span class="tw-fi" :class="fileKind(item)">{{ fileLabel(item) }}</span>
            <span class="fn">{{ item.name }}</span>
            <span class="fs">{{ formatSize(item.size) }}</span>
          </div>
          <p v-if="!attachments.length" class="tw-empty"><FileText :size="13" /> 还没有附件。</p>
        </section>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.tw-scroll {
  height: 100%;
  overflow-y: auto;
  scrollbar-gutter: stable;
}
.tw-intro {
  max-width: 720px;
  color: var(--text-secondary);
  font-size: 13px;
  line-height: 1.75;
}
.tw-meta {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 12px;
  color: var(--text-tertiary);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}
.tw-meta .sep {
  width: 1px;
  height: 12px;
  background: var(--border);
}
.tw-avatars {
  display: flex;
}
.tw-avatars span {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  margin-left: -6px;
  border: 1.5px solid var(--surface);
  border-radius: 50%;
  background: var(--surface-sunken);
  color: var(--text-secondary);
  font-size: 10.5px;
}
.tw-avatars span:first-child {
  margin-left: 0;
}
.tw-avatars .t {
  background: var(--accent-soft);
  color: var(--accent-text);
}
.tw-steps {
  display: flex;
  align-items: center;
  gap: 6px;
}
.tw-step {
  display: flex;
  align-items: center;
  gap: 5px;
}
.tw-step i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--border-strong);
}
.tw-step.done i {
  background: var(--success);
}
.tw-step.now {
  color: var(--text-secondary);
}
.tw-step.now i {
  background: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-wash);
}
.tw-steps .link {
  width: 18px;
  height: 1px;
  background: var(--border);
}

.tw-home {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 288px;
  gap: 32px;
  padding-top: 20px;
}
@media (max-width: 900px) {
  .tw-home {
    grid-template-columns: minmax(0, 1fr);
  }
}
.tw-block-head {
  display: flex;
  align-items: baseline;
  gap: 10px;
  margin-bottom: 4px;
}
.tw-block-head h2 {
  color: var(--text);
  font-size: 14px;
  font-weight: 600;
}
.tw-block-head .count {
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.tw-block-head .tw-more {
  margin-left: auto;
}
.tw-more {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--accent-text);
  font-size: 12px;
}
.tw-more:hover {
  text-decoration: underline;
}
.tw-more:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
  border-radius: var(--radius-xs);
}

/* 最近记录：行式时间线，正文区给最大宽度。 */
.tw-rec {
  display: grid;
  grid-template-columns: 48px minmax(0, 1fr) auto;
  gap: 12px;
  align-items: baseline;
  width: 100%;
  padding: 11px 6px 11px 0;
  border: 0;
  border-bottom: 1px solid var(--divider);
  background: transparent;
  text-align: left;
}
.tw-rec:hover {
  background: var(--surface-hover);
}
.tw-rec:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
  border-radius: var(--radius-sm);
}
.tw-rec .d {
  color: var(--text-tertiary);
  font-size: 12px;
  font-variant-numeric: tabular-nums;
}
.tw-rec .t {
  display: block;
  color: var(--text);
  font-size: 13px;
  font-weight: 500;
  line-height: 1.5;
}
.tw-rec .x {
  display: block;
  margin-top: 2px;
  overflow: hidden;
  color: var(--text-tertiary);
  font-size: 12px;
  line-height: 1.55;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tw-rec .by {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-tertiary);
  font-size: 11.5px;
  white-space: nowrap;
}
.tw-rec .imgs {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  font-variant-numeric: tabular-nums;
}

/* 右侧是次要信息：浅底、无边框卡片。 */
.tw-side {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.tw-side section {
  padding: 14px 16px;
  border-radius: var(--radius-lg);
  background: var(--surface-subtle);
}
.tw-side h3 {
  display: flex;
  align-items: baseline;
  margin-bottom: 8px;
  color: var(--text);
  font-size: 13px;
  font-weight: 600;
}
.tw-side h3 .tw-more {
  margin-left: auto;
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-weight: 400;
}
.tw-member-mini {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 7px 0;
  font-size: 12px;
}
.tw-member-mini + .tw-member-mini {
  border-top: 1px solid var(--divider);
}
.tw-member-avatar {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: var(--surface-sunken);
  color: var(--text-secondary);
  font-size: 10.5px;
}
.tw-member-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--text);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tw-member-role {
  color: var(--text-tertiary);
  font-size: 11px;
}
.tw-todo {
  display: flex;
  gap: 9px;
  padding: 7px 0;
}
.tw-todo + .tw-todo {
  border-top: 1px solid var(--divider);
}
.tw-todo .box {
  flex-shrink: 0;
  width: 14px;
  height: 14px;
  margin-top: 2px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-xs);
  background: var(--control-bg);
}
.tw-todo .tt {
  display: block;
  color: var(--text);
  font-size: 12.5px;
  line-height: 1.55;
}
.tw-todo .tm {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 3px;
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.tw-file-mini {
  display: grid;
  grid-template-columns: 26px minmax(0, 1fr) auto;
  gap: 9px;
  align-items: center;
  padding: 7px 0;
  font-size: 12px;
}
.tw-file-mini + .tw-file-mini {
  border-top: 1px solid var(--divider);
}
.tw-file-mini .fn {
  overflow: hidden;
  color: var(--text);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tw-file-mini .fs {
  color: var(--text-tertiary);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
</style>
