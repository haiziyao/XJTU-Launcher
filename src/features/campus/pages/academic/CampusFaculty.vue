<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Mail, Search, UserRound } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import type { FacultyPage, FacultyRow } from '../../../../types';

/**
 * 教师信息 (layout v2): search in the header, results on the left, one teacher's
 * card on the right. The directory is public; no account session is used.
 */
const query = ref('');
const rows = ref<FacultyRow[]>([]);
const total = ref(0);
const page = ref(0);
const selected = ref<FacultyRow | null>(null);
const loading = ref(false);
const error = ref('');
const copied = ref('');
let searchTimer = 0;

const summary = computed(() => (total.value ? `${total.value} 位教师` : ''));
const initial = computed(() => selected.value?.name.slice(0, 1) ?? '');

async function load(force = false) {
  loading.value = true;
  error.value = '';
  try {
    const data = (await bridge.schoolQuery(
      { type: 'faculty', name: query.value.trim(), page: page.value },
      `faculty:${query.value.trim()}:${page.value}`,
      force,
    )) as FacultyPage;
    rows.value = data.rows;
    total.value = data.total;
    if (selected.value) {
      selected.value = data.rows.find((row) => row.id === selected.value?.id) ?? null;
    }
  } catch (e) {
    console.error('[campus] faculty', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

function onQuery(value: string) {
  query.value = value;
  page.value = 0;
  selected.value = null;
  window.clearTimeout(searchTimer);
  searchTimer = window.setTimeout(() => void load(), 280);
}

function changePage(next: number) {
  page.value = Math.max(0, next);
  selected.value = null;
  void load();
}

async function copy(text: string) {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    copied.value = text;
    window.setTimeout(() => {
      if (copied.value === text) copied.value = '';
    }, 1500);
  } catch {
    // Clipboard access can be denied; the text stays visible for manual copy.
  }
}

function openHome(row: FacultyRow) {
  if (row.url) void bridge.openUrl(row.url);
}

onMounted(() => void load());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span>{{ summary }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <label class="cv-search">
      <Search :size="13" aria-hidden="true" />
      <input
        :value="query"
        type="search"
        placeholder="搜索教师姓名"
        aria-label="搜索教师"
        spellcheck="false"
        @input="onQuery(($event.target as HTMLInputElement).value)"
      />
    </label>
    <button type="button" class="cv-btn" :disabled="loading" @click="load(true)">刷新</button>
  </CampusHeaderSlot>

  <div class="cv-cols lc">
    <div class="cv-panel cv-list">
      <div class="cv-lh"><span>教师</span></div>
      <div v-if="loading && !rows.length" class="cv-empty compact">
        <UserRound :size="20" /><b>正在读取教师信息…</b>
      </div>
      <div v-else-if="!rows.length" class="cv-empty compact">
        <UserRound :size="20" /><b>没有找到教师</b>
      </div>
      <button
        v-for="row in rows"
        :key="row.id"
        type="button"
        class="cv-item faculty-item"
        :class="{ on: selected?.id === row.id }"
        @click="selected = row"
      >
        <img v-if="row.avatar" class="faculty-avatar" :src="row.avatar" alt="" />
        <span v-else class="faculty-avatar initial">{{ row.name.slice(0, 1) }}</span>
        <b>{{ row.name }}</b>
        <small>{{ [row.title, row.unit].filter(Boolean).join(' · ') }}</small>
      </button>
    </div>

    <div class="cv-center">
      <InlineAlert v-if="error" tone="error" :title="error" />
      <div v-if="!selected" class="cv-empty">
        <UserRound :size="22" />
        <b>选择左侧教师查看详情</b>
        <span>教师信息来自学校教师主页，未登录也能查询。</span>
      </div>
      <div v-else class="cv-panel cv-detail faculty-detail">
        <div class="faculty-head">
          <img v-if="selected.avatar" class="faculty-portrait" :src="selected.avatar" alt="" />
          <span v-else class="faculty-portrait initial">{{ initial }}</span>
          <div>
            <h2>{{ selected.name }}</h2>
            <p class="meta">
              {{ [selected.title, selected.unit, selected.discipline].filter(Boolean).join(' · ') }}
            </p>
            <p v-if="selected.ename" class="quiet">{{ selected.ename }}</p>
          </div>
        </div>

        <dl class="faculty-facts">
          <div v-if="selected.job">
            <dt>职务</dt>
            <dd>{{ selected.job }}</dd>
          </div>
          <div v-if="selected.research">
            <dt>研究方向</dt>
            <dd>{{ selected.research }}</dd>
          </div>
          <div v-if="selected.degree">
            <dt>学历</dt>
            <dd>{{ selected.degree }}</dd>
          </div>
          <div v-if="selected.office">
            <dt>办公室</dt>
            <dd>{{ selected.office }}</dd>
          </div>
          <div v-if="selected.email">
            <dt>邮箱</dt>
            <dd>
              {{ selected.email }}
              <button type="button" class="cv-btn sm" @click="copy(selected.email)">
                {{ copied === selected.email ? '已复制' : '复制' }}
              </button>
            </dd>
          </div>
          <div v-if="selected.phone">
            <dt>电话</dt>
            <dd>{{ selected.phone }}</dd>
          </div>
        </dl>

        <p v-if="selected.profile" class="faculty-profile">{{ selected.profile }}</p>
        <div class="faculty-actions">
          <button v-if="selected.url" type="button" class="cv-btn" @click="openHome(selected)">
            打开教师主页
          </button>
          <span v-if="copied" class="copied"><Mail :size="13" /> 已复制到剪贴板</span>
        </div>
      </div>

      <div v-if="total > rows.length" class="faculty-pager">
        <button
          type="button"
          class="cv-btn sm"
          :disabled="page === 0 || loading"
          @click="changePage(page - 1)"
        >
          上一页
        </button>
        <span>第 {{ page + 1 }} 页</span>
        <button
          type="button"
          class="cv-btn sm"
          :disabled="loading || (page + 1) * 20 >= total"
          @click="changePage(page + 1)"
        >
          下一页
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.faculty-item {
  grid-template-columns: 30px 1fr;
  grid-auto-rows: auto;
  row-gap: 1px;
}
.faculty-item small {
  grid-column: 2;
  overflow: hidden;
  color: var(--text-tertiary);
  font-size: 11.5px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.faculty-avatar {
  grid-row: 1 / span 2;
  width: 26px;
  height: 26px;
  border-radius: 50%;
  object-fit: cover;
}
.faculty-avatar.initial {
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--accent-soft, var(--surface-subtle));
  color: var(--accent);
  font-size: 12px;
  font-weight: 600;
}
.faculty-detail {
  gap: 14px;
}
.faculty-head {
  display: flex;
  align-items: center;
  gap: 14px;
}
.faculty-portrait {
  width: 64px;
  height: 64px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
}
.faculty-portrait.initial {
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--accent-soft, var(--surface-subtle));
  color: var(--accent);
  font-size: 24px;
  font-weight: 600;
}
.faculty-head h2 {
  margin: 0 0 4px;
  font-size: 17px;
}
.faculty-head .meta {
  margin: 0;
  color: var(--text-secondary);
  font-size: 12.5px;
}
.faculty-head .quiet {
  margin: 2px 0 0;
  color: var(--text-tertiary);
  font-size: 12px;
}
.faculty-facts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
  gap: 10px 18px;
  margin: 0;
}
.faculty-facts dt {
  color: var(--text-tertiary);
  font-size: 11.5px;
}
.faculty-facts dd {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 2px 0 0;
  font-size: 13px;
  word-break: break-all;
}
.faculty-profile {
  margin: 0;
  color: var(--text-secondary);
  font-size: 12.5px;
  line-height: 1.7;
}
.faculty-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}
.copied {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--success, var(--text-secondary));
  font-size: 12px;
}
.faculty-pager {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: var(--text-tertiary);
  font-size: 12px;
}
</style>
