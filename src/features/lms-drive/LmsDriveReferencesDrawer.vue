<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue';
import { ExternalLink, FileText, X } from 'lucide-vue-next';
import { bridge } from '../../shared/bridge';
import type { LmsDriveItem, LmsDriveReference } from '../../types';
import EmptyState from '../../components/ui/EmptyState.vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import Skeleton from '../../components/ui/Skeleton.vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiIconButton from '../../components/ui/UiIconButton.vue';
import { errorText } from './format';

const REFERENCE_KINDS: Record<string, string> = {
  homework: '作业',
  assignment: '作业',
  exam: '考试',
  bulletin: '公告',
  announcement: '公告',
  material: '资料',
  resource: '资料',
  courseware: '课件',
  forum: '讨论',
  discussion: '讨论',
  live: '直播',
};

const props = defineProps<{ target: LmsDriveItem | null }>();
const emit = defineEmits<{ close: [] }>();

const references = ref<LmsDriveReference[]>([]);
const loading = ref(false);
const error = ref('');

function referenceKind(value: string): string {
  return REFERENCE_KINDS[value] ?? '引用';
}

async function load(item: LmsDriveItem) {
  references.value = [];
  error.value = '';
  loading.value = true;
  try {
    const result = await bridge.lmsDriveReferences(item.id);
    references.value = result.items;
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    loading.value = false;
  }
}

async function openReference(reference: LmsDriveReference) {
  const url =
    reference.url ||
    (reference.courseId ? `https://lms.xjtu.edu.cn/course/${reference.courseId}` : '');
  if (!url) return;
  try {
    await bridge.openUrl(url);
  } catch (reason) {
    error.value = errorText(reason);
  }
}

function closeOnEscape(event: KeyboardEvent) {
  if (event.key === 'Escape') emit('close');
}

watch(
  () => props.target,
  (target) => {
    if (target) {
      window.addEventListener('keydown', closeOnEscape);
      void load(target);
    } else {
      window.removeEventListener('keydown', closeOnEscape);
      references.value = [];
      error.value = '';
    }
  },
);

onBeforeUnmount(() => {
  window.removeEventListener('keydown', closeOnEscape);
});
</script>

<template>
  <Teleport to="body">
    <div v-if="target" class="drive-drawer-backdrop" @click.self="emit('close')">
      <aside
        class="drive-drawer"
        role="dialog"
        aria-modal="true"
        :aria-label="`${target.name} 的关联处`"
      >
        <header class="drive-drawer-head">
          <div>
            <h2>关联处</h2>
            <p>{{ target.name }}</p>
          </div>
          <UiIconButton label="关闭关联处" @click="emit('close')">
            <X :size="16" />
          </UiIconButton>
        </header>
        <div class="drive-drawer-body">
          <Skeleton v-if="loading" :lines="4" label="正在读取关联处" />
          <InlineAlert v-else-if="error" tone="error" title="读取关联失败">
            {{ error }}
          </InlineAlert>
          <EmptyState
            v-else-if="!references.length"
            :icon="FileText"
            title="还没有关联处"
            description="这个文件没有被课程作业或公告引用。"
            compact
          />
          <ul v-else class="reference-list">
            <li v-for="reference in references" :key="reference.id">
              <div class="reference-copy">
                <strong>{{ reference.title }}</strong>
                <span>
                  {{ referenceKind(reference.kind) }}
                  <template v-if="reference.courseName"> · {{ reference.courseName }}</template>
                </span>
              </div>
              <UiButton
                v-if="reference.url || reference.courseId"
                size="sm"
                variant="ghost"
                @click="openReference(reference)"
              >
                <ExternalLink :size="13" />
                <span>打开</span>
              </UiButton>
            </li>
          </ul>
        </div>
      </aside>
    </div>
  </Teleport>
</template>

<style scoped>
.drive-drawer-backdrop {
  position: fixed;
  z-index: 140;
  inset: 0;
  display: flex;
  justify-content: flex-end;
  background: color-mix(in srgb, var(--text) 28%, transparent);
}
.drive-drawer {
  display: flex;
  flex-direction: column;
  width: 360px;
  max-width: 100%;
  height: 100%;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.drive-drawer-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 18px 12px;
  border-bottom: 1px solid var(--border);
}
.drive-drawer-head h2 {
  margin: 0;
  font-size: 15px;
  font-weight: 650;
}
.drive-drawer-head p {
  margin: 3px 0 0;
  overflow: hidden;
  color: var(--text-tertiary);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.drive-drawer-body {
  flex: 1;
  min-height: 0;
  padding: 14px 18px 20px;
  overflow-y: auto;
}
.reference-list {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.reference-list li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 8px;
  border-bottom: 1px solid var(--divider);
}
.reference-list li:last-child {
  border-bottom: 0;
}
.reference-copy {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.reference-copy strong {
  overflow: hidden;
  color: var(--text);
  font-size: 12.5px;
  font-weight: 560;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.reference-copy span {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
</style>
