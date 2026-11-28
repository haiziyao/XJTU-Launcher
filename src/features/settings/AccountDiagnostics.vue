<script setup lang="ts">
// Account and per-service diagnostics for the settings page.
//
// Every check calls an existing bridge command. Session rows are probed only
// when the user asks: each probe logs in to that service again, so opening the
// panel must not trigger six network logins.
import { computed, onBeforeUnmount, onMounted, reactive } from 'vue';
import { IconRefresh } from '@tabler/icons-vue';
import { bridge, native } from '../../shared/bridge';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import SettingGroup from '../../components/ui/SettingGroup.vue';
import SettingRow from '../../components/ui/SettingRow.vue';
import StatusBadge from '../../components/ui/StatusBadge.vue';
import UiButton from '../../components/ui/UiButton.vue';

type RowStatus = 'idle' | 'running' | 'ok' | 'error';

interface RowState {
  status: RowStatus;
  detail: string;
  error: string;
}

interface DiagnosticService {
  id: string;
  title: string;
  /** Resolves to the success detail; rejects with the error to show. */
  probe: () => Promise<string>;
}

const SERVICES: DiagnosticService[] = [
  {
    id: 'account',
    title: '校园账号',
    async probe() {
      const account = await bridge.account();
      if (!account.connected) throw new Error('未登录校园账号');
      const parts = [
        account.name || account.studentId || '',
        account.accessMode === 'webvpn' ? 'WebVPN' : '直连',
        account.directSession ? '直连会话有效' : '',
      ].filter(Boolean);
      return parts.join(' · ') || '已登录';
    },
  },
  {
    id: 'network',
    title: '校园网络',
    async probe() {
      const check = await bridge.checkNetwork();
      if (check.tone !== 'campus' && check.tone !== 'vpn') throw new Error(check.message);
      return check.message;
    },
  },
  {
    id: 'direct',
    title: '直连会话',
    async probe() {
      await bridge.refreshDirectSession(true);
      return '直连会话已刷新';
    },
  },
  {
    id: 'profile',
    title: '学籍档案',
    async probe() {
      await bridge.refreshProfileSession();
      return '档案会话已刷新';
    },
  },
  {
    id: 'lms',
    title: '学习通',
    async probe() {
      await bridge.refreshLmsSession();
      return '学习通会话已刷新';
    },
  },
  {
    id: 'library',
    title: '图书馆座位',
    async probe() {
      await bridge.refreshLibrarySession();
      return '图书馆会话已刷新';
    },
  },
  {
    id: 'venue',
    title: '场馆预约',
    async probe() {
      await bridge.refreshVenueSession();
      return '场馆会话已刷新';
    },
  },
  {
    id: 'fitness',
    title: '体测系统',
    async probe() {
      await bridge.refreshFitnessSession();
      return '体测会话已刷新';
    },
  },
];

const LABELS: Record<RowStatus, string> = {
  idle: '未检测',
  running: '检测中',
  ok: '可用',
  error: '异常',
};

const BADGES: Record<RowStatus, 'done' | 'near' | 'urgent' | 'active' | 'neutral'> = {
  idle: 'neutral',
  running: 'active',
  ok: 'done',
  error: 'urgent',
};

const rows = reactive<Record<string, RowState>>(
  Object.fromEntries(
    SERVICES.map((service) => [service.id, { status: 'idle', detail: '', error: '' }]),
  ) as Record<string, RowState>,
);

const busy = computed(() => SERVICES.some((service) => rows[service.id].status === 'running'));
let disposed = false;

async function run(id: string): Promise<void> {
  const service = SERVICES.find((entry) => entry.id === id);
  const row = rows[id];
  if (!service || !row || row.status === 'running') return;
  row.status = 'running';
  row.error = '';
  try {
    const detail = await service.probe();
    if (disposed) return;
    row.detail = detail;
    row.status = 'ok';
  } catch (error) {
    if (disposed) return;
    row.detail = '';
    row.error = error instanceof Error ? error.message : String(error);
    row.status = 'error';
  }
}

async function runAll(): Promise<void> {
  await Promise.all(SERVICES.map((service) => run(service.id)));
}

onMounted(() => {
  if (!native) return;
  // Cheap overview first; the session rows stay untouched until asked.
  void run('account');
  void run('network');
});

onBeforeUnmount(() => {
  disposed = true;
});
</script>

<template>
  <div class="account-diagnostics">
    <InlineAlert v-if="!native" tone="warning" title="账号诊断只在 XJTU Launcher 桌面应用中可用" />
    <SettingGroup v-else title="账号与服务诊断">
      <template #actions>
        <UiButton size="sm" variant="secondary" :disabled="busy" @click="runAll">
          <IconRefresh :size="14" :class="{ spin: busy }" />
          全部检测
        </UiButton>
      </template>
      <SettingRow
        v-for="service in SERVICES"
        :key="service.id"
        :title="service.title"
        :description="rows[service.id].error || rows[service.id].detail"
      >
        <template #leading>
          <StatusBadge
            :status="BADGES[rows[service.id].status]"
            :label="LABELS[rows[service.id].status]"
          />
        </template>
        <UiButton size="sm" :disabled="busy" @click="run(service.id)">
          {{ rows[service.id].status === 'idle' ? '检测' : '重试' }}
        </UiButton>
      </SettingRow>
    </SettingGroup>
  </div>
</template>

<style scoped>
.account-diagnostics {
  display: block;
}
.spin {
  animation: diagnostics-spin 1s linear infinite;
}
@keyframes diagnostics-spin {
  to {
    transform: rotate(360deg);
  }
}
@media (prefers-reduced-motion: reduce) {
  .spin {
    animation: none;
  }
}
</style>
