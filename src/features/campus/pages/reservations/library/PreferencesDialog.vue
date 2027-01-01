<script setup lang="ts">
import { ref } from 'vue';
import SettingsDialog from '../../../../../components/ui/SettingsDialog.vue';
import SegmentedTabs from '../../../../../components/ui/SegmentedTabs.vue';
import ListItem from '../../../../../components/ui/ListItem.vue';
import UiButton from '../../../../../components/ui/UiButton.vue';
import { preferences } from './useSeatBrowser';

const props = defineProps<{ mode: string; size: string; area?: string }>();
const emit = defineEmits<{ pick: [mode: string, size: string, local: boolean] }>();
const open = ref(false),
  local = ref(false),
  mode = ref(''),
  size = ref('');
function show(inArea = false) {
  local.value = inArea;
  mode.value = props.mode;
  size.value = props.size;
  open.value = true;
}
function pick() {
  open.value = false;
  emit('pick', mode.value, size.value, local.value);
}
defineExpose({ show });
</script>
<template>
  <SettingsDialog :open="open" title="智能选座" @close="open = false">
    <div class="preferences">
      <div class="people">
        <strong>{{ local ? area : '全馆' }} · 选座人数</strong>
        <SegmentedTabs
          v-model="size"
          compact
          :tabs="[
            { id: '1', title: '单人' },
            { id: '2', title: '双人' },
          ]"
          label="选座人数"
        />
      </div>
      <div role="listbox" aria-label="选座偏好">
        <ListItem
          v-for="p in preferences"
          :key="p.id"
          :title="p.title"
          :subtitle="p.hint"
          :selected="mode === p.id"
          @select="mode = p.id"
        />
      </div>
      <span v-if="size === '2'">双人推荐只为本人预约一个座位，同行人需要自行预约。</span>
    </div>
    <template #footer>
      <UiButton @click="open = false">取消</UiButton>
      <UiButton variant="primary" @click="pick">开始选座</UiButton>
    </template>
  </SettingsDialog>
</template>
<style scoped>
.preferences {
  display: grid;
  gap: var(--space-16);
}
.people {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-12);
}
.preferences span {
  color: var(--text-secondary);
}
</style>
