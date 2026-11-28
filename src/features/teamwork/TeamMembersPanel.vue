<script setup lang="ts">
import { ref, watch } from 'vue';
import { ask } from '@tauri-apps/plugin-dialog';
import { LoaderCircle, Plus, Trash2 } from 'lucide-vue-next';
import type { TeamOrgMember } from '../../types';
import SettingGroup from '../../components/ui/SettingGroup.vue';
import SettingRow from '../../components/ui/SettingRow.vue';
import UiAvatar from '../../components/ui/UiAvatar.vue';
import UiButton from '../../components/ui/UiButton.vue';
import { bridge } from '../../shared/bridge';
import { errorText, removeMemberConfirmText, roleText } from './format';

/**
 * 成员页签：任一成员可查看；只有组长能添加与移除，以及解散团队。
 * 当前登录学号来自 `communityAuthStatus`，只用于把「自己」那行置灰。
 */
const props = defineProps<{ orgId: string; isLeader: boolean }>();
const emit = defineEmits<{ changed: []; dissolve: [] }>();

const members = ref<TeamOrgMember[]>([]);
const loading = ref(false);
const error = ref('');
const busy = ref('');
const adding = ref(false);
const studentNo = ref('');
const selfStudentNo = ref('');

watch(
  () => props.orgId,
  (orgId) => {
    if (orgId) void reload();
  },
  { immediate: true },
);

async function reload() {
  if (!props.orgId) return;
  loading.value = true;
  error.value = '';
  studentNo.value = '';
  members.value = [];
  selfStudentNo.value = '';
  try {
    const [list, auth] = await Promise.all([
      bridge.teamworkMembers(props.orgId),
      bridge.communityAuthStatus().catch(() => null),
    ]);
    members.value = Array.isArray(list) ? list : [];
    selfStudentNo.value = auth?.studentNo ?? '';
  } catch (value) {
    error.value = errorText(value);
  } finally {
    loading.value = false;
  }
}

function isSelf(member: TeamOrgMember): boolean {
  return !!selfStudentNo.value && member.studentNo === selfStudentNo.value;
}

/**
 * 自己那行不能移除。登录学号拿不到时按组长行兜底：当前账号就是组长，
 * 服务端也禁止组长移除自己，这样即使状态查询失败也不会出现误导按钮。
 */
function cannotRemove(member: TeamOrgMember): boolean {
  if (isSelf(member)) return true;
  return props.isLeader && !selfStudentNo.value && member.role === 'leader';
}

async function add() {
  if (!props.isLeader || adding.value) return;
  const value = studentNo.value.trim();
  if (!value) return;
  adding.value = true;
  error.value = '';
  try {
    await bridge.teamworkAddMember(props.orgId, value);
    studentNo.value = '';
    await refreshMembers();
    emit('changed');
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    adding.value = false;
  }
}

async function remove(member: TeamOrgMember) {
  if (!props.isLeader || busy.value || cannotRemove(member)) return;
  const confirmed = await ask(removeMemberConfirmText(member.name), {
    title: '移除成员',
    kind: 'warning',
    okLabel: '移除',
    cancelLabel: '取消',
  });
  if (!confirmed) return;
  busy.value = member.studentNo;
  error.value = '';
  try {
    await bridge.teamworkRemoveMember(props.orgId, member.studentNo);
    await refreshMembers();
    emit('changed');
  } catch (reason) {
    error.value = errorText(reason);
  } finally {
    busy.value = '';
  }
}

/** 写成功后只重拉成员列表；首次加载仍走完整的 `reload`。 */
async function refreshMembers() {
  const list = await bridge.teamworkMembers(props.orgId);
  members.value = Array.isArray(list) ? list : [];
}
</script>

<template>
  <div class="tw-members">
    <div v-if="loading" class="tw-member-state">
      <LoaderCircle :size="16" class="spinning" />
      <span>正在读取成员…</span>
    </div>
    <template v-else>
      <p v-if="error" class="tw-member-error">{{ error }}</p>
      <SettingGroup
        :title="`成员（${members.length}）`"
        :footnote="isLeader ? '' : '只有组长可以添加或移除成员。'"
      >
        <SettingRow v-for="member in members" :key="member.studentNo">
          <template #leading>
            <UiAvatar :size="30" :alt="member.name" />
          </template>
          <template #title>
            {{ member.name }}
            <span v-if="isSelf(member)" class="badge accent">我</span>
          </template>
          <template #description> {{ member.studentNo }} · {{ roleText(member.role) }} </template>
          <template v-if="isLeader" #default>
            <UiButton
              size="sm"
              variant="ghost"
              danger
              :disabled="cannotRemove(member) || busy === member.studentNo"
              :title="cannotRemove(member) ? '不能移除自己' : `移除 ${member.name}`"
              @click="remove(member)"
            >
              <LoaderCircle v-if="busy === member.studentNo" :size="13" class="spinning" />
              <Trash2 v-else :size="13" />
              <span>移除</span>
            </UiButton>
          </template>
        </SettingRow>
        <SettingRow
          v-if="!members.length"
          title="还没有成员"
          description="添加学号即可邀请同学加入。"
        />
        <SettingRow v-if="isLeader" title="添加成员" description="输入学号，把同学加入团队">
          <input
            v-model="studentNo"
            class="text-field tw-member-input"
            inputmode="numeric"
            maxlength="32"
            placeholder="学号"
            aria-label="学号"
            autocomplete="off"
            @keydown.enter.prevent="add"
          />
          <UiButton
            size="sm"
            variant="primary"
            :disabled="adding || !studentNo.trim()"
            @click="add"
          >
            <LoaderCircle v-if="adding" :size="13" class="spinning" />
            <Plus v-else :size="13" />
            <span>{{ adding ? '添加中…' : '添加' }}</span>
          </UiButton>
        </SettingRow>
      </SettingGroup>

      <SettingGroup v-if="isLeader" title="危险操作">
        <SettingRow title="解散团队" description="实验记录、待办与文件索引都会被删除，且无法恢复。">
          <UiButton size="sm" danger @click="emit('dissolve')">解散团队</UiButton>
        </SettingRow>
      </SettingGroup>
    </template>
  </div>
</template>

<style scoped>
.tw-members {
  display: flex;
  flex-direction: column;
  gap: 18px;
  min-width: 0;
  overflow-y: auto;
  padding-bottom: 8px;
}
.tw-member-state {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 24px 0;
  color: var(--text-tertiary);
  font-size: 12.5px;
}
.tw-member-error {
  color: var(--danger);
  font-size: 12px;
}
.tw-member-input {
  width: 140px;
}
</style>
