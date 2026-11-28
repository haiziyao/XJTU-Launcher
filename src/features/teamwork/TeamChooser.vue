<script setup lang="ts">
import { computed } from 'vue';
import { ChevronRight, Plus, UsersRound } from 'lucide-vue-next';
import type { TeamOrganization } from '../../types';
import UiButton from '../../components/ui/UiButton.vue';
import { roleText } from './format';

/**
 * 进入插件的落地页：按「我管理的 / 我加入的」分组列出团队。
 * 只做展示与选择，创建与进入由页面处理。
 */
const props = defineProps<{ organizations: TeamOrganization[] }>();
const emit = defineEmits<{ select: [org: TeamOrganization]; create: [] }>();

const managed = computed(() => props.organizations.filter((org) => org.role === 'leader'));
const joined = computed(() => props.organizations.filter((org) => org.role !== 'leader'));

const initial = (name: string) => name.trim().slice(0, 1) || '组';
</script>

<template>
  <div class="tw-chooser">
    <div v-if="!organizations.length" class="tw-chooser-empty">
      <span class="tw-chooser-icon"><UsersRound :size="26" /></span>
      <p class="title">你还没有加入任何课题组</p>
      <p class="text">
        创建一个团队，邀请同学一起记录实验和待办；也可以联系课题组长，让对方把你加入团队。
      </p>
      <UiButton variant="primary" @click="emit('create')">
        <Plus :size="14" /><span>创建团队</span>
      </UiButton>
    </div>

    <template v-else>
      <div class="tw-chooser-head">
        <div>
          <h2>选择团队</h2>
          <p>进入一个课题组，或创建一个新的团队。</p>
        </div>
        <UiButton @click="emit('create')"> <Plus :size="14" /><span>创建团队</span> </UiButton>
      </div>

      <section v-if="managed.length" class="tw-team-group">
        <h3>我管理的</h3>
        <div class="tw-team-grid">
          <button
            v-for="org in managed"
            :key="org.id"
            type="button"
            class="tw-team-card"
            @click="emit('select', org)"
          >
            <span class="tw-team-avatar">{{ initial(org.name) }}</span>
            <span class="tw-team-copy">
              <strong>{{ org.name }}</strong>
              <span>{{ org.memberCount }} 位成员 · {{ roleText(org.role) }}</span>
            </span>
            <ChevronRight :size="15" class="tw-team-arrow" />
          </button>
        </div>
      </section>

      <section class="tw-team-group">
        <h3>我加入的</h3>
        <div v-if="joined.length" class="tw-team-grid">
          <button
            v-for="org in joined"
            :key="org.id"
            type="button"
            class="tw-team-card"
            @click="emit('select', org)"
          >
            <span class="tw-team-avatar">{{ initial(org.name) }}</span>
            <span class="tw-team-copy">
              <strong>{{ org.name }}</strong>
              <span>{{ org.memberCount }} 位成员 · {{ roleText(org.role) }}</span>
            </span>
            <ChevronRight :size="15" class="tw-team-arrow" />
          </button>
        </div>
        <p v-else class="tw-team-none">还没有加入其他团队。</p>
      </section>
    </template>
  </div>
</template>

<style scoped>
.tw-chooser {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  scrollbar-gutter: stable;
}
.tw-chooser-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  height: 100%;
  min-height: 320px;
  text-align: center;
}
.tw-chooser-icon {
  display: grid;
  place-items: center;
  width: 52px;
  height: 52px;
  border-radius: var(--radius-lg);
  background: var(--surface-subtle);
  color: var(--text-tertiary);
}
.tw-chooser-empty .title {
  margin-top: 4px;
  color: var(--text);
  font-size: 15px;
  font-weight: 600;
}
.tw-chooser-empty .text {
  max-width: 400px;
  color: var(--text-tertiary);
  font-size: 12.5px;
  line-height: 1.75;
}
.tw-chooser-empty .btn {
  margin-top: 4px;
}
.tw-chooser-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  padding: 2px 0 14px;
}
.tw-chooser-head h2 {
  color: var(--text);
  font-size: 15px;
  font-weight: 600;
}
.tw-chooser-head p {
  margin-top: 4px;
  color: var(--text-tertiary);
  font-size: 12px;
}
.tw-team-group {
  padding-bottom: 8px;
}
.tw-team-group h3 {
  padding: 4px 0 10px;
  color: var(--text-secondary);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.04em;
}
.tw-team-none {
  padding: 4px 0 18px;
  color: var(--text-tertiary);
  font-size: 12.5px;
}
.tw-team-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 10px;
  padding-bottom: 16px;
}
.tw-team-card {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 14px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface-subtle);
  text-align: left;
  transition:
    background var(--duration-fast) ease,
    border-color var(--duration-fast) ease;
}
.tw-team-card:hover {
  border-color: var(--border-strong);
  background: var(--surface-hover);
}
.tw-team-card:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.tw-team-avatar {
  display: grid;
  place-items: center;
  flex-shrink: 0;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent-text);
  font-size: 14px;
  font-weight: 600;
}
.tw-team-copy {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
  flex: 1;
}
.tw-team-copy strong {
  overflow: hidden;
  color: var(--text);
  font-size: 13.5px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.tw-team-copy span {
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.tw-team-arrow {
  flex-shrink: 0;
  color: var(--text-tertiary);
}
</style>
