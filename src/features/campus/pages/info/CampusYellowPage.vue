<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Phone, Search } from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { bridge } from '../../../../shared/bridge';
import type { YellowPage } from '../../../../types';

/**
 * 校园黄页 (layout v2): categories on the left, departments in the centre with
 * a name / phone search. Public data; no account session is used.
 */
const data = ref<YellowPage | null>(null);
const category = ref(0);
const query = ref('');
const loading = ref(false);
const error = ref('');
const copied = ref(0);

const categoryName = computed(() => {
  const map = new Map<number, string>();
  for (const item of data.value?.categories ?? []) map.set(item.id, item.name);
  return map;
});
const counts = computed(() => {
  const map = new Map<number, number>();
  for (const item of data.value?.departments ?? []) {
    map.set(item.category, (map.get(item.category) ?? 0) + 1);
  }
  return map;
});
const rows = computed(() => {
  const keyword = query.value.trim().toLowerCase();
  return (data.value?.departments ?? []).filter((item) => {
    if (category.value && item.category !== category.value) return false;
    if (!keyword) return true;
    return `${item.name} ${item.phone}`.toLowerCase().includes(keyword);
  });
});

async function load(force = false) {
  loading.value = true;
  error.value = '';
  try {
    data.value = (await bridge.schoolQuery(
      { type: 'yellowPage' },
      'yellowPage',
      force,
    )) as YellowPage;
  } catch (e) {
    console.error('[campus] yellow page', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function copyPhone(id: number, phone: string) {
  if (!phone) return;
  try {
    await navigator.clipboard.writeText(phone);
    copied.value = id;
    window.setTimeout(() => {
      if (copied.value === id) copied.value = 0;
    }, 1500);
  } catch {
    // Clipboard can be denied; the number stays visible.
  }
}

onMounted(() => void load());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span>{{ data ? `${data.departments.length} 个部门` : '' }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <label class="cv-search">
      <Search :size="13" aria-hidden="true" />
      <input
        v-model="query"
        type="search"
        placeholder="搜索部门或电话"
        aria-label="搜索校园黄页"
        spellcheck="false"
      />
    </label>
    <button type="button" class="cv-btn" :disabled="loading" @click="load(true)">刷新</button>
  </CampusHeaderSlot>

  <div class="cv-cols lc">
    <div class="cv-panel cv-list">
      <div class="cv-lh"><span>分类</span></div>
      <button
        type="button"
        class="cv-item plain"
        :class="{ on: category === 0 }"
        @click="category = 0"
      >
        <b>全部</b><span class="count">{{ data?.departments.length ?? 0 }}</span>
      </button>
      <button
        v-for="item in data?.categories ?? []"
        :key="item.id"
        type="button"
        class="cv-item plain"
        :class="{ on: category === item.id }"
        @click="category = item.id"
      >
        <b>{{ item.name }}</b
        ><span class="count">{{ counts.get(item.id) ?? 0 }}</span>
      </button>
    </div>

    <div class="cv-center">
      <InlineAlert v-if="error" tone="error" :title="error" />
      <div v-if="loading && !data" class="cv-empty">
        <Phone :size="22" /><b>正在读取校园黄页…</b>
      </div>
      <div v-else-if="!rows.length" class="cv-empty"><Phone :size="22" /><b>没有匹配的部门</b></div>
      <div v-else class="cv-panel">
        <div class="cv-thead yellow-head" style="--cols: minmax(180px, 1fr) 150px 150px">
          <span>部门</span><span>电话</span><span>分类</span>
        </div>
        <div
          v-for="row in rows"
          :key="row.id"
          class="cv-tr yellow-row"
          style="--cols: minmax(180px, 1fr) 150px 150px"
        >
          <span class="cv-ellip">{{ row.name }}</span>
          <span class="phone">
            {{ row.phone || '—' }}
            <button
              v-if="row.phone"
              type="button"
              class="cv-btn sm"
              @click="copyPhone(row.id, row.phone)"
            >
              {{ copied === row.id ? '已复制' : '复制' }}
            </button>
          </span>
          <span class="cv-muted cv-ellip">{{ categoryName.get(row.category) ?? '—' }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.cv-item.plain {
  grid-template-columns: 1fr auto;
}
.count {
  color: var(--text-tertiary);
  font-size: 11.5px;
  font-variant-numeric: tabular-nums;
}
.yellow-row {
  height: 40px;
}
.phone {
  display: flex;
  align-items: center;
  gap: 8px;
  font-variant-numeric: tabular-nums;
}
</style>
