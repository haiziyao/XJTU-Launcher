<script setup lang="ts">
import { ref, watch } from 'vue';
import SettingsDialog from '../../components/ui/SettingsDialog.vue';
import UiButton from '../../components/ui/UiButton.vue';

/**
 * 创建团队：团队名必填，项目名可选（留空时由服务端默认与团队名相同）。
 * 成功后由页面刷新组织列表并直接进入新团队。
 */
const props = defineProps<{ open: boolean; busy: boolean; error: string }>();
const emit = defineEmits<{
  close: [];
  submit: [payload: { name: string; projectName: string }];
}>();

const name = ref('');
const projectName = ref('');

watch(
  () => props.open,
  (open) => {
    if (!open) return;
    name.value = '';
    projectName.value = '';
  },
);

function submit() {
  const trimmed = name.value.trim();
  if (!trimmed || props.busy) return;
  emit('submit', { name: trimmed, projectName: projectName.value.trim() });
}
</script>

<template>
  <SettingsDialog :open="open" title="创建团队" wide @close="emit('close')">
    <form class="tw-create-form" @submit.prevent="submit">
      <label class="tw-field">
        <span class="tw-field-label">团队名</span>
        <input
          v-model="name"
          class="text-field"
          maxlength="60"
          placeholder="例如：燃料电池课题组"
          autocomplete="off"
        />
      </label>
      <label class="tw-field">
        <span class="tw-field-label">项目名 <em>可选</em></span>
        <input
          v-model="projectName"
          class="text-field"
          maxlength="80"
          placeholder="默认同团队名"
          autocomplete="off"
        />
      </label>
      <p v-if="error" class="tw-create-error">{{ error }}</p>
    </form>
    <template #footer>
      <UiButton size="sm" :disabled="busy" @click="emit('close')">取消</UiButton>
      <UiButton size="sm" variant="primary" :disabled="busy || !name.trim()" @click="submit">
        {{ busy ? '创建中…' : '创建团队' }}
      </UiButton>
    </template>
  </SettingsDialog>
</template>

<style scoped>
.tw-create-form {
  display: grid;
  gap: 14px;
}
.tw-field {
  display: grid;
  gap: 6px;
}
.tw-field-label {
  color: var(--text-secondary);
  font-size: 12.5px;
  font-weight: 500;
}
.tw-field-label em {
  color: var(--text-tertiary);
  font-style: normal;
  font-weight: 400;
}
.tw-create-error {
  color: var(--danger);
  font-size: 12px;
}
</style>
