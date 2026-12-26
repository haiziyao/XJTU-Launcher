<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { Ticket } from 'lucide-vue-next';
import { invoke } from '@tauri-apps/api/core';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import { applyCached, cacheName } from '../../../../shared/cache';
import { siteQuery } from '../../campusSession';
import { updatedInfo } from '../../../../shared/domain';
import type { SchoolQuery } from '../../../../types';

/**
 * 加餐券 (layout v2): my vouchers on the left, one voucher's detail on the
 * right. The voucher site keeps its own OAuth token, so a missing session is
 * renewed through `refresh_coupon_session` once and the query is retried.
 * List and detail are read-only; activating a voucher is not part of this page.
 */
interface CouponRow {
  cardId: string;
  id: string;
  title: string;
  typeName: string;
  amount: string;
  balance: string;
  status: string;
  statusText: string;
  expired: boolean;
  startTime: string;
  endTime: string;
  usedAt: string;
  merchant: string;
  description: string;
  code: string;
}
interface CouponList {
  rows: CouponRow[];
  total: number | null;
  hasMore: boolean;
}

const rows = ref<CouponRow[]>([]);
const total = ref<number | null>(null);
const selected = ref<CouponRow | null>(null);
const detail = ref<CouponRow | null>(null);
const loading = ref(false);
const detailLoading = ref(false);
const loadedAt = ref<number | null>(null);
const error = ref('');
const copied = ref('');

const count = computed(() =>
  total.value != null ? `${total.value} 张` : rows.value.length ? `${rows.value.length} 张` : '',
);
const meta = computed(() =>
  [count.value, loadedAt.value ? `更新于 ${updatedInfo(loadedAt.value)}` : '']
    .filter(Boolean)
    .join(' · '),
);
const validity = computed(() => {
  const value = detail.value;
  if (!value) return '';
  return [value.startTime, value.endTime].filter(Boolean).join(' 至 ');
});
const statusBadge = computed(() => {
  const value = detail.value;
  if (!value) return 'muted';
  if (value.expired) return 'muted';
  return /已使用|已核销|已过期|used|invalid/i.test(`${value.statusText} ${value.status}`)
    ? 'muted'
    : 'ok';
});

function applyList(value: CouponList) {
  rows.value = value.rows;
  total.value = value.total;
  if (!selected.value || !rows.value.some((row) => row.cardId === selected.value?.cardId)) {
    selected.value = rows.value[0] ?? null;
    detail.value = null;
  }
}

async function load(force = false) {
  loading.value = true;
  error.value = '';
  try {
    await applyCached<CouponList>('coupons', undefined, applyList);
    const data = await siteQuery<CouponList>(
      { type: 'coupons' } as unknown as SchoolQuery,
      'coupon',
      () => invoke<boolean>('refresh_coupon_session'),
      'coupons',
      force,
    );
    applyList(data);
    loadedAt.value = Date.now();
    if (selected.value) await loadDetail(selected.value, force);
  } catch (e) {
    console.error('[campus] coupons', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    loading.value = false;
  }
}

async function loadDetail(row: CouponRow, force = false) {
  if (!row.cardId) return;
  detailLoading.value = true;
  error.value = '';
  try {
    const value = await siteQuery<CouponRow>(
      { type: 'couponDetail', cardId: row.cardId } as unknown as SchoolQuery,
      'coupon',
      () => invoke<boolean>('refresh_coupon_session'),
      cacheName('couponDetail', { cardId: row.cardId }),
      force,
    );
    if (selected.value?.cardId === row.cardId) detail.value = value;
  } catch (e) {
    console.error('[campus] coupon detail', e);
    error.value = e instanceof Error ? e.message : String(e);
  } finally {
    detailLoading.value = false;
  }
}

function select(row: CouponRow) {
  if (selected.value?.cardId !== row.cardId) detail.value = null;
  selected.value = row;
  void loadDetail(row);
}

async function copy(value: string | null | undefined) {
  if (!value) return;
  try {
    await navigator.clipboard.writeText(value);
    copied.value = value;
    window.setTimeout(() => {
      if (copied.value === value) copied.value = '';
    }, 1500);
  } catch {
    // Clipboard access can be denied; the value stays visible.
  }
}

onMounted(() => void load());
</script>

<template>
  <CampusHeaderSlot slot="meta">
    <span v-if="meta">{{ meta }}</span>
  </CampusHeaderSlot>
  <CampusHeaderSlot slot="tools">
    <button type="button" class="cv-btn" :disabled="loading" @click="load(true)">刷新</button>
  </CampusHeaderSlot>

  <InlineAlert v-if="error" tone="error" :title="error" />

  <div class="cv-cols lc">
    <div class="cv-panel cv-list">
      <div class="cv-lh">
        加餐券<span>{{ rows.length }}</span>
      </div>
      <div v-if="loading && !rows.length" class="cv-placeholder">正在读取加餐券…</div>
      <div v-else-if="!rows.length" class="cv-placeholder">还没有加餐券</div>
      <template v-else>
        <button
          v-for="row in rows"
          :key="row.cardId || `${row.title}-${row.code}`"
          type="button"
          class="cv-item plain"
          :class="{ on: selected?.cardId === row.cardId }"
          @click="select(row)"
        >
          <b>{{ row.title || '加餐券' }}</b>
          <span class="cv-n">{{ row.amount || '' }}</span>
          <span class="s">
            {{ [row.statusText || row.status, row.merchant].filter(Boolean).join(' · ') || '—' }}
          </span>
        </button>
      </template>
    </div>

    <div class="cv-center">
      <div v-if="detailLoading && !detail" class="cv-empty">
        <Ticket :size="22" /><b>正在读取加餐券详情…</b>
      </div>
      <div v-else-if="!selected" class="cv-empty">
        <Ticket :size="22" />
        <b>{{ rows.length ? '选择左侧加餐券查看详情' : '暂时没有可查看的加餐券' }}</b>
      </div>
      <div v-else class="cv-panel cv-detail">
        <template v-if="detail">
          <div class="cv-type">
            {{ detail.typeName || '加餐券' }}
            <span class="cv-badge" :class="statusBadge">
              {{ detail.statusText || detail.status || '—' }}
            </span>
          </div>
          <h3>{{ detail.title || selected?.title || '加餐券' }}</h3>

          <dl class="cv-kv">
            <div v-if="detail.amount">
              <dt>面额</dt>
              <dd class="cv-num">{{ detail.amount }}</dd>
            </div>
            <div v-if="detail.balance">
              <dt>余额</dt>
              <dd class="cv-num">{{ detail.balance }}</dd>
            </div>
            <div v-if="validity">
              <dt>有效期</dt>
              <dd class="cv-num">{{ validity }}</dd>
            </div>
            <div v-if="detail.usedAt">
              <dt>使用时间</dt>
              <dd class="cv-num">{{ detail.usedAt }}</dd>
            </div>
            <div v-if="detail.merchant">
              <dt>使用地点</dt>
              <dd>{{ detail.merchant }}</dd>
            </div>
            <div v-if="detail.code">
              <dt>券号</dt>
              <dd class="coupon-code">
                <span class="cv-num cv-ellip">{{ detail.code }}</span>
                <button type="button" class="cv-link" @click="copy(detail.code)">
                  {{ copied === detail.code ? '已复制' : '复制' }}
                </button>
              </dd>
            </div>
          </dl>

          <div v-if="detail.description" class="cv-blk">
            <h4>使用说明</h4>
            <p>{{ detail.description }}</p>
          </div>
          <div v-else class="cv-placeholder">暂无更多详情。</div>
        </template>
        <template v-else>
          <div class="cv-type">
            {{ selected?.typeName || '加餐券' }}
            <span class="cv-badge" :class="statusBadge">
              {{ selected?.statusText || selected?.status || '—' }}
            </span>
          </div>
          <h3>{{ selected?.title || '加餐券' }}</h3>
          <div class="cv-placeholder">
            {{ detailLoading ? '正在读取详情…' : '暂时无法读取这张加餐券的详情。' }}
          </div>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.coupon-code {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.cv-kv dd {
  word-break: break-word;
}
</style>
