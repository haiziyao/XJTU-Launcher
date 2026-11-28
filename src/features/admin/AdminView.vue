<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
  KeyRound,
  LoaderCircle,
  RefreshCw,
  Search,
  Server,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  UserPlus,
  Users,
} from 'lucide-vue-next';
import PageHeader from '../../components/ui/PageHeader.vue';
import PageTabs from '../../components/ui/PageTabs.vue';
import InlineAlert from '../../components/ui/InlineAlert.vue';
import EmptyState from '../../components/ui/EmptyState.vue';
import SettingGroup from '../../components/ui/SettingGroup.vue';
import SettingRow from '../../components/ui/SettingRow.vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiSwitch from '../../components/ui/UiSwitch.vue';
import { bridge } from '../../shared/bridge';
import type {
  AdminContent,
  AdminGrant,
  AdminGrantList,
  AdminMe,
  AdminStatus,
  AdminToken,
  AdminTokenList,
  AdminUser,
  AdminUserPage,
} from '../../types';
import { contentRows, formatTime, isStudentNo, statusGroups } from './format';

/** The primary administrator cannot be unbound from this page. */
const PROTECTED_ADMIN = '2244113205';
const PAGE_SIZE = 20;

const tabs = [
  { id: 'users', title: '用户' },
  { id: 'tokens', title: '令牌' },
  { id: 'status', title: '服务状态' },
  { id: 'admins', title: '管理员' },
];

type Access = 'checking' | 'ok' | 'login' | 'forbidden' | 'error';

const tab = ref('users');
const access = ref<Access>('checking');
const me = ref<AdminMe | null>(null);
const error = ref('');

const query = ref('');
const page = ref<AdminUserPage | null>(null);
const usersLoading = ref(false);
const offset = ref(0);
const toggling = ref('');
const confirming = ref('');
let confirmTimer: ReturnType<typeof setTimeout> | undefined;

const tokenStudent = ref('');
const tokens = ref<AdminTokenList | null>(null);
const tokensLoading = ref(false);
const revoking = ref('');

const status = ref<AdminStatus | null>(null);
const content = ref<AdminContent | null>(null);
const statusLoading = ref(false);

const grants = ref<AdminGrantList | null>(null);
const adminsLoading = ref(false);
const newAdmin = ref('');
const binding = ref(false);
const unbinding = ref('');

const total = computed(() => page.value?.total ?? 0);
const rangeStart = computed(() => (total.value === 0 ? 0 : offset.value + 1));
const rangeEnd = computed(() => Math.min(offset.value + PAGE_SIZE, total.value));
const hasPrevious = computed(() => offset.value > 0);
const hasNext = computed(() => offset.value + PAGE_SIZE < total.value);
const statusCards = computed(() => statusGroups(status.value));
const contentCard = computed(() => contentRows(content.value));

function message(value: unknown): string {
  return value instanceof Error ? value.message : String(value);
}

/** 401 / 403 move the whole page to its sign-in or permission state. */
function authFailure(text: string): boolean {
  if (text.includes('不是管理员')) {
    access.value = 'forbidden';
    return true;
  }
  if (text.includes('登录')) {
    access.value = 'login';
    return true;
  }
  return false;
}

function failIdentity(value: unknown) {
  const text = message(value);
  if (!authFailure(text)) {
    access.value = 'error';
    error.value = text;
  }
}

function failOperation(value: unknown) {
  const text = message(value);
  if (!authFailure(text)) error.value = text;
}

async function check() {
  access.value = 'checking';
  me.value = null;
  error.value = '';
  page.value = null;
  tokens.value = null;
  status.value = null;
  content.value = null;
  grants.value = null;
  try {
    const identity = await bridge.adminMe();
    if (!identity.isAdmin) {
      access.value = 'forbidden';
      return;
    }
    me.value = identity;
    access.value = 'ok';
  } catch (value) {
    failIdentity(value);
    return;
  }
  await refreshTab();
}

async function refreshTab() {
  if (access.value !== 'ok') return;
  error.value = '';
  if (tab.value === 'users') await loadUsers();
  else if (tab.value === 'tokens') {
    if (tokenStudent.value.trim()) await loadTokens();
  } else if (tab.value === 'status') await loadStatus();
  else await loadAdmins();
}

function refresh() {
  if (access.value === 'ok') void refreshTab();
  else void check();
}

async function loadUsers() {
  if (access.value !== 'ok') return;
  error.value = '';
  usersLoading.value = true;
  try {
    page.value = await bridge.adminUsers(query.value, PAGE_SIZE, offset.value);
  } catch (value) {
    failOperation(value);
  } finally {
    usersLoading.value = false;
  }
}

function searchUsers() {
  offset.value = 0;
  void loadUsers();
}

function previousPage() {
  if (offset.value <= 0) return;
  offset.value = Math.max(0, offset.value - PAGE_SIZE);
  void loadUsers();
}

function nextPage() {
  if (offset.value + PAGE_SIZE >= total.value) return;
  offset.value += PAGE_SIZE;
  void loadUsers();
}

async function toggleDisabled(user: AdminUser) {
  toggling.value = user.studentNo;
  try {
    await bridge.adminSetUserDisabled(user.studentNo, !user.disabled);
    await loadUsers();
  } catch (value) {
    failOperation(value);
  } finally {
    toggling.value = '';
  }
}

function removeUser(user: AdminUser) {
  if (confirming.value !== user.studentNo) {
    confirming.value = user.studentNo;
    if (confirmTimer) clearTimeout(confirmTimer);
    confirmTimer = setTimeout(() => (confirming.value = ''), 4000);
    return;
  }
  if (confirmTimer) clearTimeout(confirmTimer);
  confirming.value = '';
  void deleteUser(user);
}

async function deleteUser(user: AdminUser) {
  try {
    await bridge.adminDeleteUser(user.studentNo);
    // The last row on a later page was removed; step back one page.
    if ((page.value?.items.length ?? 0) === 1 && offset.value > 0) {
      offset.value = Math.max(0, offset.value - PAGE_SIZE);
    }
    await loadUsers();
  } catch (value) {
    failOperation(value);
  }
}

function openTokens(user: AdminUser) {
  tokenStudent.value = user.studentNo;
  tokens.value = null;
  tab.value = 'tokens';
  void loadTokens();
}

async function loadTokens() {
  const student = tokenStudent.value.trim();
  if (!isStudentNo(student)) {
    error.value = '请输入有效学号';
    return;
  }
  error.value = '';
  tokensLoading.value = true;
  try {
    tokens.value = await bridge.adminTokens(student);
  } catch (value) {
    failOperation(value);
  } finally {
    tokensLoading.value = false;
  }
}

async function revokeToken(token: AdminToken) {
  if (token.revokedAt) return;
  revoking.value = token.tokenPrefix;
  try {
    await bridge.adminRevokeToken(token.tokenPrefix);
    await loadTokens();
  } catch (value) {
    failOperation(value);
  } finally {
    revoking.value = '';
  }
}

async function loadStatus() {
  error.value = '';
  statusLoading.value = true;
  try {
    status.value = await bridge.adminStatus();
  } catch (value) {
    failOperation(value);
  }
  try {
    content.value = await bridge.adminContent();
  } catch (value) {
    failOperation(value);
  } finally {
    statusLoading.value = false;
  }
}

async function loadAdmins() {
  error.value = '';
  adminsLoading.value = true;
  try {
    grants.value = await bridge.adminAdmins();
  } catch (value) {
    failOperation(value);
  } finally {
    adminsLoading.value = false;
  }
}

async function bindAdmin() {
  const student = newAdmin.value.trim();
  if (!isStudentNo(student)) {
    error.value = '请输入有效学号';
    return;
  }
  binding.value = true;
  try {
    await bridge.adminBind(student);
    newAdmin.value = '';
    await loadAdmins();
  } catch (value) {
    failOperation(value);
  } finally {
    binding.value = false;
  }
}

async function unbindAdmin(grant: AdminGrant) {
  if (grant.studentNo === PROTECTED_ADMIN) return;
  unbinding.value = grant.studentNo;
  try {
    await bridge.adminUnbind(grant.studentNo);
    await loadAdmins();
  } catch (value) {
    failOperation(value);
  } finally {
    unbinding.value = '';
  }
}

function userMeta(user: AdminUser): string {
  const parts: string[] = [];
  if (user.nickname) parts.push(user.nickname);
  parts.push(user.disabled ? '已禁用' : '正常');
  parts.push(`${user.activeTokens ?? 0} 个活跃令牌`);
  parts.push(user.lastLoginAt ? `最近登录 ${formatTime(user.lastLoginAt)}` : '从未登录');
  return parts.join(' · ');
}

function tokenMeta(token: AdminToken): string {
  const parts = [`创建 ${formatTime(token.createdAt)}`, `到期 ${formatTime(token.expiresAt)}`];
  if (token.revokedAt) parts.push(`已吊销 ${formatTime(token.revokedAt)}`);
  else if (token.lastUsedAt) parts.push(`最近使用 ${formatTime(token.lastUsedAt)}`);
  else parts.push('尚未使用');
  return parts.join(' · ');
}

function grantMeta(grant: AdminGrant): string {
  const parts = [`授予于 ${formatTime(grant.grantedAt)}`];
  if (grant.grantedBy) parts.push(`由 ${grant.grantedBy} 授予`);
  return parts.join(' · ');
}

watch(tab, (next) => {
  if (access.value !== 'ok') return;
  if (next === 'users' && !page.value) void loadUsers();
  else if (next === 'status' && !status.value) void loadStatus();
  else if (next === 'admins' && !grants.value) void loadAdmins();
});

onMounted(() => {
  void check();
});

onBeforeUnmount(() => {
  if (confirmTimer) clearTimeout(confirmTimer);
});
</script>

<template>
  <section class="desktop-page admin-page">
    <PageHeader title="管理员" description="使用当前社区账号的 accessToken 调用 ApiHub 管理接口">
      <template #actions>
        <span v-if="me" class="admin-identity">学号 {{ me.studentNo }}</span>
        <UiButton variant="ghost" :disabled="access === 'checking'" @click="refresh">
          <RefreshCw :size="14" :class="{ spin: access === 'checking' }" />刷新
        </UiButton>
      </template>
    </PageHeader>

    <EmptyState
      v-if="access === 'checking'"
      :icon="LoaderCircle"
      busy
      title="正在校验管理员身份…"
    />
    <EmptyState
      v-else-if="access === 'forbidden'"
      :icon="ShieldAlert"
      tone="danger"
      title="当前账号不是管理员"
      description="请使用已被授予管理员权限的社区账号，在社区中心登录后重试。"
    />
    <EmptyState
      v-else-if="access === 'login'"
      :icon="ShieldCheck"
      title="请先在社区中心登录"
      description="管理员页面需要当前校园账号的社区登录态。"
    />
    <InlineAlert
      v-else-if="access === 'error'"
      tone="error"
      :title="error || '无法读取管理员身份'"
    />

    <template v-else-if="access === 'ok'">
      <InlineAlert v-if="error" tone="error" :title="error" dismissible @dismiss="error = ''" />
      <PageTabs v-model="tab" :tabs="tabs" label="管理员分类" />

      <div v-if="tab === 'users'">
        <SettingGroup title="用户">
          <template #actions>
            <div class="admin-search-row">
              <label class="field-shell search">
                <Search :size="14" />
                <input
                  v-model="query"
                  placeholder="搜索学号或昵称"
                  aria-label="搜索用户"
                  @keydown.enter.prevent="searchUsers"
                />
              </label>
              <UiButton variant="ghost" size="sm" :disabled="usersLoading" @click="searchUsers">
                搜索
              </UiButton>
            </div>
          </template>
          <div v-if="usersLoading" class="admin-empty">正在载入用户…</div>
          <template v-else>
            <SettingRow
              v-for="user in page?.items ?? []"
              :key="user.studentNo"
              :title="user.studentNo"
              :description="userMeta(user)"
            >
              <span class="admin-row-control">
                <UiSwitch
                  :checked="!user.disabled"
                  :label="`${user.studentNo} 启用状态`"
                  :disabled="toggling === user.studentNo"
                  @toggle="toggleDisabled(user)"
                />
                <UiButton variant="ghost" size="sm" @click="openTokens(user)">
                  <KeyRound :size="13" />令牌
                </UiButton>
                <UiButton variant="ghost" size="sm" danger @click="removeUser(user)">
                  <Trash2 :size="13" />{{ confirming === user.studentNo ? '确认删除' : '删除' }}
                </UiButton>
              </span>
            </SettingRow>
            <EmptyState
              v-if="!page?.items.length"
              compact
              :icon="Users"
              :title="query ? '没有匹配的用户' : '还没有用户'"
            />
          </template>
        </SettingGroup>
        <div v-if="total > 0" class="admin-pager">
          <span>第 {{ rangeStart }}–{{ rangeEnd }} 条，共 {{ total }} 条</span>
          <UiButton
            variant="ghost"
            size="sm"
            :disabled="!hasPrevious || usersLoading"
            @click="previousPage"
          >
            上一页
          </UiButton>
          <UiButton
            variant="ghost"
            size="sm"
            :disabled="!hasNext || usersLoading"
            @click="nextPage"
          >
            下一页
          </UiButton>
        </div>
      </div>

      <div v-else-if="tab === 'tokens'">
        <SettingGroup title="令牌">
          <template #actions>
            <div class="admin-search-row">
              <label class="field-shell search">
                <KeyRound :size="14" />
                <input
                  v-model="tokenStudent"
                  placeholder="输入学号查询令牌"
                  aria-label="输入学号查询令牌"
                  @keydown.enter.prevent="loadTokens"
                />
              </label>
              <UiButton variant="ghost" size="sm" :disabled="tokensLoading" @click="loadTokens">
                查询
              </UiButton>
            </div>
          </template>
          <div v-if="tokensLoading" class="admin-empty">正在载入令牌…</div>
          <template v-else-if="tokens">
            <SettingRow
              v-for="token in tokens.items"
              :key="token.tokenPrefix"
              :title="token.tokenPrefix"
              :description="tokenMeta(token)"
            >
              <span class="admin-row-control">
                <span v-if="token.revokedAt" class="badge">已吊销</span>
                <UiButton
                  v-else
                  variant="ghost"
                  size="sm"
                  danger
                  :disabled="revoking === token.tokenPrefix"
                  @click="revokeToken(token)"
                >
                  <Trash2 :size="13" />吊销
                </UiButton>
              </span>
            </SettingRow>
            <EmptyState
              v-if="!tokens.items.length"
              compact
              :icon="KeyRound"
              title="这个账号没有令牌"
            />
          </template>
          <EmptyState
            v-else
            compact
            :icon="KeyRound"
            title="输入学号查询令牌"
            description="也可以从用户页点击「令牌」直接查看。"
          />
        </SettingGroup>
      </div>

      <div v-else-if="tab === 'status'">
        <div v-if="statusLoading" class="admin-empty">正在读取服务状态…</div>
        <template v-else>
          <SettingGroup v-for="group in statusCards" :key="group.key" :title="group.title">
            <SettingRow v-for="row in group.rows" :key="row.label" :title="row.label">
              <span class="admin-status-value">{{ row.value }}</span>
            </SettingRow>
          </SettingGroup>
          <SettingGroup title="内容接口">
            <SettingRow v-for="row in contentCard" :key="row.label" :title="row.label">
              <span class="admin-status-value">{{ row.value }}</span>
            </SettingRow>
            <EmptyState
              v-if="!contentCard.length"
              compact
              :icon="Server"
              title="内容接口没有数据"
            />
          </SettingGroup>
          <EmptyState v-if="!statusCards.length" compact :icon="Server" title="没有服务状态数据" />
        </template>
      </div>

      <div v-else-if="tab === 'admins'">
        <SettingGroup title="管理员">
          <template #actions>
            <div class="admin-search-row">
              <label class="field-shell search">
                <UserPlus :size="14" />
                <input
                  v-model="newAdmin"
                  placeholder="输入学号"
                  aria-label="输入要绑定的学号"
                  @keydown.enter.prevent="bindAdmin"
                />
              </label>
              <UiButton variant="ghost" size="sm" :disabled="binding" @click="bindAdmin">
                <UserPlus :size="13" />绑定
              </UiButton>
            </div>
          </template>
          <div v-if="adminsLoading" class="admin-empty">正在载入管理员…</div>
          <template v-else>
            <SettingRow
              v-for="grant in grants?.items ?? []"
              :key="grant.studentNo"
              :title="grant.studentNo"
              :description="grantMeta(grant)"
            >
              <span class="admin-row-control">
                <UiButton
                  variant="ghost"
                  size="sm"
                  danger
                  :disabled="grant.studentNo === PROTECTED_ADMIN || unbinding === grant.studentNo"
                  :title="grant.studentNo === PROTECTED_ADMIN ? '主管理员不能解绑' : '解绑管理员'"
                  @click="unbindAdmin(grant)"
                >
                  解绑
                </UiButton>
              </span>
            </SettingRow>
            <EmptyState
              v-if="!grants?.items.length"
              compact
              :icon="ShieldCheck"
              title="还没有管理员"
            />
          </template>
        </SettingGroup>
      </div>
    </template>
  </section>
</template>

<style scoped>
.admin-identity {
  color: var(--text-secondary);
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.admin-search-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.admin-row-control {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}
.admin-status-value {
  color: var(--text-secondary);
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.admin-pager {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 8px;
  color: var(--text-tertiary);
  font-size: 12px;
}
.admin-empty {
  padding: 18px 16px;
  color: var(--text-tertiary);
  font-size: 12.5px;
}
.spin {
  animation: spin 1s linear infinite;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
