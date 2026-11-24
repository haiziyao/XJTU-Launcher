<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { Send, ShieldCheck, Trash2 } from 'lucide-vue-next';
import PageHeader from '../../components/ui/PageHeader.vue';
import UiButton from '../../components/ui/UiButton.vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import { bridge } from '../../shared/bridge';
import type { HttpPanelResponse, HttpPanelStatus } from '../../types';

const props = withDefaults(
  defineProps<{
    studentNo?: string;
    nickname?: string;
  }>(),
  { studentNo: '', nickname: '' },
);

const DEFAULT_BASE = 'http://127.0.0.1:8080';

interface Preset {
  id: string;
  label: string;
  path: string;
  inject: 'none' | 'campus';
  capture: boolean;
  body: (studentNo: string, nickname: string) => Record<string, unknown>;
}

const PRESETS: Preset[] = [
  {
    id: 'lookup',
    label: '正式 · 登录查询',
    path: '/api/auth/login/lookup',
    inject: 'none',
    capture: false,
    body: (studentNo) => ({ studentNo }),
  },
  {
    id: 'login',
    label: '正式 · 登录',
    path: '/api/auth/login',
    inject: 'campus',
    capture: true,
    body: (studentNo, nickname) => ({
      studentNo,
      privacyAccepted: true,
      nickname: nickname || '校园用户',
    }),
  },
  {
    id: 'test-lookup',
    label: '测试 · 登录查询',
    path: '/api-test/auth/login/lookup',
    inject: 'none',
    capture: false,
    body: (studentNo) => ({ studentNo }),
  },
  {
    id: 'test-login',
    label: '测试 · 登录',
    path: '/api-test/auth/login',
    inject: 'campus',
    capture: true,
    body: (studentNo, nickname) => ({
      studentNo,
      privacyAccepted: true,
      nickname: nickname || '校园用户',
    }),
  },
];

const baseUrl = ref(DEFAULT_BASE);
const method = ref('POST');
const url = ref(`${DEFAULT_BASE}/api/auth/login/lookup`);
const bodyText = ref(
  JSON.stringify({ studentNo: props.studentNo }, null, 2),
);
const inject = ref<'none' | 'campus' | 'bearer'>('none');
const capture = ref(false);
const activePreset = ref('lookup');
const studentNo = ref(props.studentNo);
const nickname = ref(props.nickname);
const status = ref<HttpPanelStatus>({ credential: null, accessToken: null });
const response = ref<HttpPanelResponse | null>(null);
const loading = ref(false);
const error = ref('');

const prettyBody = computed(() => {
  const value = response.value?.body ?? '';
  try {
    return JSON.stringify(JSON.parse(value), null, 2);
  } catch {
    return value;
  }
});
const statusTone = computed(() => {
  const code = response.value?.status ?? 0;
  if (code >= 200 && code < 300) return 'ok';
  if (code >= 400) return 'danger';
  return 'muted';
});

function applyPreset(id: string) {
  const preset = PRESETS.find((item) => item.id === id);
  if (!preset) return;
  activePreset.value = id;
  method.value = 'POST';
  url.value = `${baseUrl.value}${preset.path}`;
  inject.value = preset.inject;
  capture.value = preset.capture;
  bodyText.value = JSON.stringify(preset.body(studentNo.value, nickname.value), null, 2);
}

function applyBase() {
  const preset = PRESETS.find((item) => item.id === activePreset.value);
  if (preset) url.value = `${baseUrl.value.trim()}${preset.path}`;
}

async function loadStatus() {
  try {
    status.value = await bridge.httpPanelStatus();
  } catch {
    status.value = { credential: null, accessToken: null };
  }
}

async function send() {
  if (loading.value) return;
  loading.value = true;
  error.value = '';
  response.value = null;
  try {
    response.value = await bridge.httpPanelRequest({
      method: method.value,
      url: url.value.trim(),
      body: bodyText.value,
      inject: inject.value,
      captureToken: capture.value,
    });
    await loadStatus();
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function clearToken() {
  await bridge.httpPanelClear();
  await loadStatus();
}

onMounted(() => void loadStatus());
onBeforeUnmount(() => {
  // The accessToken lives only in the backend while this panel is open.
  void bridge.httpPanelClear();
});
</script>

<template>
  <section class="desktop-page http-panel">
    <PageHeader title="接口调试" description="手动请求社区接口；学籍 token 由后台注入，accessToken 只在本次运行内存中">
      <template #actions>
        <span class="token-badge">
          <ShieldCheck :size="13" />
          学籍 token {{ status.credential ?? '不可用' }}
        </span>
        <span class="token-badge">
          accessToken {{ status.accessToken ?? '未获取' }}
        </span>
        <UiButton variant="ghost" :disabled="!status.accessToken" @click="clearToken">
          <Trash2 :size="14" />清空 token
        </UiButton>
      </template>
    </PageHeader>

    <InlineAlert v-if="error" tone="error" :title="error" />

    <div class="panel-card">
      <div class="row">
        <label class="field grow">
          <span>服务地址</span>
          <input v-model="baseUrl" type="url" @change="applyBase" />
        </label>
        <label class="field">
          <span>学号</span>
          <input v-model="studentNo" type="text" @change="applyPreset(activePreset)" />
        </label>
        <label class="field">
          <span>昵称</span>
          <input v-model="nickname" type="text" @change="applyPreset(activePreset)" />
        </label>
      </div>

      <div class="presets">
        <button
          v-for="preset in PRESETS"
          :key="preset.id"
          type="button"
          class="preset"
          :class="{ on: activePreset === preset.id }"
          @click="applyPreset(preset.id)"
        >
          {{ preset.label }}
        </button>
      </div>

      <div class="row">
        <label class="field method">
          <span>方法</span>
          <select v-model="method">
            <option>GET</option>
            <option>POST</option>
            <option>PUT</option>
            <option>PATCH</option>
            <option>DELETE</option>
          </select>
        </label>
        <label class="field grow">
          <span>URL</span>
          <input v-model="url" type="url" spellcheck="false" />
        </label>
        <label class="field">
          <span>注入</span>
          <select v-model="inject">
            <option value="none">不注入</option>
            <option value="campus">body.campusCredential</option>
            <option value="bearer">Authorization: Bearer</option>
          </select>
        </label>
        <label class="check">
          <input v-model="capture" type="checkbox" />
          保存 accessToken
        </label>
      </div>

      <label class="field body">
        <span>JSON 请求体</span>
        <textarea v-model="bodyText" spellcheck="false" rows="8"></textarea>
      </label>

      <div class="actions">
        <UiButton variant="primary" :disabled="loading" @click="send">
          <Send :size="14" />{{ loading ? '请求中' : '发送' }}
        </UiButton>
        <span class="hint">token 只显示末 4 位；不写磁盘、不写剪贴板</span>
      </div>
    </div>

    <div v-if="response" class="panel-card response">
      <div class="response-head">
        <span class="status" :class="statusTone">{{ response.status }}</span>
        <span class="meta">{{ response.durationMs }} ms</span>
        <span class="meta">{{ response.contentType || '未知类型' }}</span>
      </div>

      <details class="headers">
        <summary>响应头（{{ response.headers.length }}）</summary>
        <table>
          <tbody>
            <tr v-for="[name, value] in response.headers" :key="name + value">
              <th>{{ name }}</th>
              <td>{{ value }}</td>
            </tr>
          </tbody>
        </table>
      </details>

      <pre class="body">{{ prettyBody }}</pre>
    </div>
  </section>
</template>

<style scoped>
.http-panel {
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.token-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 9px;
  border: 1px solid var(--border);
  border-radius: 999px;
  color: var(--text-secondary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.panel-card {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 16px;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--panel, var(--surface));
}
.row {
  display: flex;
  align-items: flex-end;
  gap: 10px;
  flex-wrap: wrap;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
}
.field span {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.field.grow {
  flex: 1;
}
.field.method {
  width: 96px;
}
.field.body {
  width: 100%;
}
.field input,
.field select,
.field textarea {
  width: 100%;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--control-bg, #fff);
  color: var(--text);
  font: inherit;
  font-size: 13px;
  padding: 7px 10px;
}
.field textarea {
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  resize: vertical;
}
.check {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 12px;
  padding-bottom: 8px;
}
.presets {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.preset {
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 12px;
}
.preset.on {
  border-color: var(--accent);
  background: var(--accent-soft, var(--surface-subtle));
  color: var(--accent);
  font-weight: 600;
}
.actions {
  display: flex;
  align-items: center;
  gap: 12px;
}
.hint {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.response-head {
  display: flex;
  align-items: center;
  gap: 10px;
}
.status {
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.status.ok {
  background: var(--success-soft, #ebf6ef);
  color: var(--success, #2c8653);
}
.status.danger {
  background: var(--danger-soft, #fdefed);
  color: var(--danger, #c23a2f);
}
.status.muted {
  background: var(--surface-sunken);
  color: var(--text-secondary);
}
.meta {
  color: var(--text-tertiary);
  font-size: 12px;
}
.headers summary {
  color: var(--text-secondary);
  font-size: 12.5px;
  cursor: pointer;
}
.headers table {
  width: 100%;
  margin-top: 8px;
  border-collapse: collapse;
  font-size: 12px;
}
.headers th,
.headers td {
  text-align: left;
  padding: 4px 8px;
  border-top: 1px solid var(--divider, var(--border));
  vertical-align: top;
  word-break: break-all;
}
.headers th {
  color: var(--text-tertiary);
  font-weight: 500;
  width: 180px;
}
.body {
  margin: 0;
  padding: 12px;
  max-height: 420px;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface-subtle);
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
}
</style>
