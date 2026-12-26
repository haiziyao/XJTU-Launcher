<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue';
import { RefreshCw } from 'lucide-vue-next';
import { bridge } from '../../shared/bridge';
import type { LmsDriveWebdavStatus } from '../../types';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import SettingGroup from '../../components/ui/SettingGroup.vue';
import SettingRow from '../../components/ui/SettingRow.vue';
import SettingsDialog from '../../components/ui/SettingsDialog.vue';
import StatusBadge from '../../components/ui/StatusBadge.vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiSwitch from '../../components/ui/UiSwitch.vue';
import { errorText, formatDateTime } from './format';

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{ close: []; notice: [message: string] }>();

const webdav = ref<LmsDriveWebdavStatus | null>(null);
const busy = ref(false);
const error = ref('');
let timer = 0;

async function loadStatus() {
  try {
    webdav.value = await bridge.lmsDriveWebdavStatus();
    error.value = webdav.value.error ?? '';
  } catch (reason) {
    error.value = errorText(reason);
  }
}

async function toggle() {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    webdav.value = webdav.value?.running
      ? await bridge.lmsDriveWebdavStop()
      : await bridge.lmsDriveWebdavStart();
    if (webdav.value.running) emit('notice', 'WebDAV 已启动，索引正在后台刷新');
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    busy.value = false;
  }
}

async function refreshIndex() {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    const result = await bridge.lmsDriveWebdavRefresh();
    await loadStatus();
    emit('notice', `索引已刷新：新增 ${result.added}，移除 ${result.removed}`);
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    busy.value = false;
  }
}

async function copyMount() {
  busy.value = true;
  error.value = '';
  try {
    const mount = await bridge.lmsDriveWebdavMount();
    await navigator.clipboard.writeText(mount.url);
    emit('notice', '挂载地址已复制，在 Finder「前往 → 连接服务器」粘贴');
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    busy.value = false;
  }
}

async function copyPassword() {
  busy.value = true;
  error.value = '';
  try {
    const mount = await bridge.lmsDriveWebdavMount();
    await navigator.clipboard.writeText(mount.password);
    emit('notice', 'WebDAV 密码已复制');
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    busy.value = false;
  }
}

watch(
  () => props.open,
  (isOpen) => {
    window.clearInterval(timer);
    if (!isOpen) return;
    error.value = '';
    void loadStatus();
    timer = window.setInterval(() => {
      if (!busy.value) void loadStatus();
    }, 5000);
  },
);

onBeforeUnmount(() => {
  window.clearInterval(timer);
});
</script>

<template>
  <SettingsDialog :open="open" title="挂载到 Finder" @close="emit('close')">
    <InlineAlert v-if="error" tone="warning" title="WebDAV 暂不可用">
      {{ error }}
    </InlineAlert>
    <SettingGroup title="本地网关">
      <SettingRow
        title="启用 WebDAV"
        description="只监听 127.0.0.1，供 Finder 挂载；关闭后端口立即释放"
      >
        <UiSwitch
          :checked="webdav?.running ?? false"
          label="启用 WebDAV"
          :disabled="busy"
          @toggle="toggle"
        />
      </SettingRow>
      <SettingRow title="状态">
        <StatusBadge
          :status="webdav?.running ? 'done' : 'neutral'"
          :label="webdav?.running ? '运行中' : '已停止'"
        />
      </SettingRow>
      <SettingRow title="地址">
        <code>{{ webdav?.address ?? '—' }}</code>
      </SettingRow>
      <SettingRow title="用户名">
        <code>{{ webdav?.username ?? 'xjtu' }}</code>
      </SettingRow>
      <SettingRow title="本地索引">
        <span>
          {{ webdav?.nodeCount ?? 0 }} 项 ·
          {{ formatDateTime(webdav?.lastRefresh ?? null) }}
        </span>
      </SettingRow>
    </SettingGroup>
    <p class="drive-hint">
      Finder 里「前往 → 连接服务器」，粘贴复制出来的地址。挂载后可以直接拖文件进去；
      跨文件夹移动只改本地索引，不会重新上传；远端扫描每 5 分钟一次。
    </p>
    <template #footer>
      <UiButton :disabled="busy" @click="emit('close')">关闭</UiButton>
      <UiButton v-if="webdav?.running" :disabled="busy" @click="refreshIndex">
        <RefreshCw v-if="busy" :size="14" class="spinning" />
        <span>刷新索引</span>
      </UiButton>
      <UiButton v-if="webdav?.running" :disabled="busy" @click="copyMount">复制挂载地址</UiButton>
      <UiButton v-if="webdav?.running" :disabled="busy" @click="copyPassword">复制密码</UiButton>
    </template>
  </SettingsDialog>
</template>

<style scoped>
.drive-hint {
  margin: 0;
  color: var(--text-tertiary);
  font-size: 11.5px;
  line-height: 1.55;
}
</style>
