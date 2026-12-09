<script setup lang="ts">
import { ref, watch } from 'vue';
import { ask } from '@tauri-apps/plugin-dialog';
import { bridge } from '../../shared/bridge';
import type { LmsSubmitPreview, WorkbenchAssignment, WorkbenchFile } from '../../types';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import SettingsDialog from '../../components/ui/SettingsDialog.vue';
import UiButton from '../../components/ui/UiButton.vue';

const props = defineProps<{
  open: boolean;
  assignment: WorkbenchAssignment | null;
  folder: string;
}>();
const emit = defineEmits<{
  close: [];
  submitted: [message: string];
}>();

const submitFiles = ref<WorkbenchFile[]>([]);
const submitChecked = ref(new Set<string>());
const submitComment = ref('');
const preview = ref<LmsSubmitPreview | null>(null);
const previewing = ref(false);
const submitting = ref(false);
const submitError = ref('');

function sizeLabel(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function toggleSubmitFile(path: string) {
  const next = new Set(submitChecked.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  submitChecked.value = next;
  preview.value = null;
}

async function previewSubmit() {
  const assignment = props.assignment;
  if (!assignment) return;
  const paths = [...submitChecked.value];
  if (!paths.length && !submitComment.value.trim()) {
    submitError.value = '请选择文件或填写文字说明';
    return;
  }
  previewing.value = true;
  submitError.value = '';
  try {
    preview.value = await bridge.workbenchSubmitPreview(
      assignment.id,
      submitComment.value.trim(),
      paths,
    );
  } catch (failure) {
    preview.value = null;
    submitError.value = String(failure);
  } finally {
    previewing.value = false;
  }
}

async function confirmSubmit() {
  const assignment = props.assignment;
  const checked = preview.value;
  if (!assignment || !checked) return;
  const what = checked.files.length ? `${checked.files.length} 个文件` : '文字说明';
  const ok = await ask(`确认把${what}提交到「${checked.title}」？提交后不能再撤回。`, {
    title: '确认提交作业',
    kind: 'warning',
    okLabel: '确认提交',
    cancelLabel: '取消',
  });
  if (!ok) return;
  submitting.value = true;
  submitError.value = '';
  try {
    const result = await bridge.workbenchSubmit(assignment.id, submitComment.value.trim(), [
      ...submitChecked.value,
    ]);
    emit('submitted', result.message || `已提交「${result.title}」`);
  } catch (failure) {
    submitError.value = String(failure);
  } finally {
    submitting.value = false;
  }
}

watch(
  () => [props.open, props.assignment?.id, props.folder] as const,
  async ([isOpen]) => {
    if (!isOpen || !props.assignment) return;
    submitComment.value = '';
    preview.value = null;
    submitError.value = '';
    submitChecked.value = new Set();
    try {
      submitFiles.value = await bridge.workbenchFolder(props.folder);
    } catch (failure) {
      submitFiles.value = [];
      submitError.value = String(failure);
    }
  },
);
</script>

<template>
  <SettingsDialog :open="open" title="提交作业" wide @close="emit('close')">
    <p class="muted">{{ assignment?.title }}</p>

    <div class="submit-files">
      <label v-for="file in submitFiles" :key="file.path" class="check">
        <input
          type="checkbox"
          :checked="submitChecked.has(file.path)"
          @change="toggleSubmitFile(file.path)"
        />
        <span class="ellipsis">{{ file.name }}</span>
        <span class="muted">{{ sizeLabel(file.size) }}</span>
      </label>
      <p v-if="!submitFiles.length" class="muted">这个课程文件夹里还没有文件。</p>
    </div>

    <textarea
      v-model="submitComment"
      class="wb-input"
      rows="3"
      placeholder="提交说明（可选）"
      @input="preview = null"
    ></textarea>

    <InlineAlert v-if="submitError" tone="error" title="提交没有完成">
      {{ submitError }}
    </InlineAlert>

    <div v-if="preview" class="preview">
      <div class="preview-row">
        <span>作业</span><b>{{ preview.title }}</b>
      </div>
      <div class="preview-row">
        <span>截止</span><b>{{ preview.end || '不限' }}</b>
      </div>
      <div class="preview-row">
        <span>状态</span>
        <b>{{ preview.closed ? '已截止 · 仍可尝试提交' : '可提交' }}</b>
      </div>
      <div class="preview-row">
        <span>文件</span>
        <b v-if="preview.files.length">
          {{ preview.files.length }} 个 · {{ sizeLabel(preview.totalSize) }}
        </b>
        <b v-else>不提交文件</b>
      </div>
      <p class="muted small">{{ preview.note }}</p>
    </div>

    <template #footer>
      <UiButton size="sm" @click="emit('close')">取消</UiButton>
      <UiButton size="sm" :disabled="previewing || submitting" @click="previewSubmit">
        预览提交
      </UiButton>
      <UiButton
        size="sm"
        variant="primary"
        :disabled="!preview || submitting"
        @click="confirmSubmit"
      >
        {{ submitting ? '正在提交…' : '确认提交' }}
      </UiButton>
    </template>
  </SettingsDialog>
</template>

<style scoped>
.wb-input {
  width: 100%;
  padding: 7px 10px;
  border: 1px solid var(--control-border);
  border-radius: var(--radius-sm);
  background: var(--control-bg);
  color: var(--text);
  font: inherit;
  font-size: 13px;
}
.wb-input:focus {
  outline: none;
  border-color: var(--accent);
  box-shadow: var(--focus-ring);
}
.submit-files {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 180px;
  overflow: auto;
}
.check {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
}
.ellipsis {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.preview {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface-subtle);
}
.preview-row {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  font-size: 13px;
}
.preview-row span {
  color: var(--text-tertiary);
}
.muted {
  margin: 0;
  color: var(--text-tertiary);
  font-size: 13px;
}
.small {
  font-size: 12px;
}
</style>
