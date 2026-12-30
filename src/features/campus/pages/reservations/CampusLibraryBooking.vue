<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue';
import {
  Box,
  CalendarCheck,
  ChevronLeft,
  Landmark,
  LoaderCircle,
  Maximize,
  Minus,
  Plus,
  RefreshCw,
  Search,
  Sparkles,
} from 'lucide-vue-next';
import CampusHeaderSlot from '../../widgets/CampusHeaderSlot.vue';
import SeatMap from '../../widgets/SeatMap.vue';
import UiButton from '../../../../components/ui/UiButton.vue';
import UiIconButton from '../../../../components/ui/UiIconButton.vue';
import MenuSelect from '../../../../components/ui/MenuSelect.vue';
import SegmentedTabs from '../../../../components/ui/SegmentedTabs.vue';
import ListItem from '../../../../components/ui/ListItem.vue';
import EmptyState from '../../../../components/ui/EmptyState.vue';
import InlineAlert from '../../../../components/ui/InlineAlert.vue';
import ReservationDialog from './library/ReservationDialog.vue';
import PreferencesDialog from './library/PreferencesDialog.vue';
import { useSeatBrowser, preferences } from './library/useSeatBrowser';

defineProps<{ booking: boolean }>();
const emit = defineEmits<{ book: [] }>();
const {
  renderer,
  enabled,
  view,
  scene,
  current,
  campus,
  campuses,
  tabs,
  position,
  areaRows,
  active,
  canMap,
  all,
  whole,
  name,
  choice,
  mappedSeat,
  bookable,
  live,
  hits,
  mode,
  size,
  search,
  loading,
  error,
  mapWarning,
  ranking,
  mapReady,
  mapFailed,
  mapArea,
  mapFloor,
  no3d,
  viewAs,
  level,
  changeCampus,
  openArea,
  select,
  enter,
  refresh,
  back,
  recommend,
  ranked,
  next,
  cancelRank,
  invalidate,
} = useSeatBrowser();
const reservation = ref<InstanceType<typeof ReservationDialog>>();
const prefs = ref<InstanceType<typeof PreferencesDialog>>();
const focused = ref(false);
const list = ref<HTMLElement>();
const views = [
  { id: '2d', title: '2D' },
  { id: '3d', title: '3D' },
  { id: 'list', title: '列表' },
];
const library = computed(() =>
  campus.value === '兴庆' ? '钱学森图书馆' : campus.value + '图书馆',
);
const floorLabel = computed(() => current.value?.name.replace(/\s/g, '') ?? '');
const counts = computed(() => {
  if (all.value) return '';
  const rows = areaRows.value.filter(
    (row) => !position.value.area || row.code === position.value.area,
  );
  if (!rows.length || rows.some((r) => r.total === undefined || r.free === undefined)) return '';
  return (
    '空闲 ' +
    rows.reduce((n, r) => n + (r.free ?? 0), 0) +
    ' / ' +
    rows.reduce((n, r) => n + (r.total ?? 0), 0)
  );
});
const areaOptions = computed(() =>
  areaRows.value.map((r) => ({
    value: r.code,
    label: r.name + (r.free === undefined ? '' : ' · ' + r.free + ' 空闲'),
  })),
);
const status = computed(() =>
  loading.value
    ? '核对中'
    : bookable.value
      ? '空闲'
      : live.value?.seats.some((s) => s.id === choice.value?.id)
        ? '不可用'
        : '未核实',
);
const preference = computed(() => preferences.find((p) => p.id === mode.value)?.title);
function pickPreference(m: string, n: string, local: boolean) {
  mode.value = m;
  size.value = n;
  void recommend(local);
}
function afterWrite() {
  invalidate();
  choice.value = undefined;
  void refresh();
}
watch([view, choice, live], async () => {
  if (view.value === 'list' && choice.value) {
    await nextTick();
    list.value?.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest' });
  }
});
</script>
<template>
  <ReservationDialog ref="reservation" @refresh="afterWrite" />
  <PreferencesDialog ref="prefs" :size="size" :mode="mode" :area="name" @pick="pickPreference" />
  <CampusHeaderSlot slot="tools">
    <MenuSelect
      v-if="campus"
      fit
      label="校区"
      :options="campuses"
      :model-value="campus"
      @update:model-value="changeCampus"
    />
    <div class="finder">
      <label class="cv-search">
        <Search :size="14" />
        <input
          v-model="search"
          type="search"
          aria-label="查找座位号"
          placeholder="查找座位号"
          maxlength="32"
          @focus="focused = true"
          @blur="focused = false"
          @keydown.enter="enter"
          @keydown.esc="search = ''"
        />
      </label>
      <div
        v-if="focused && search.trim()"
        class="results cv-panel"
        role="listbox"
        aria-label="匹配的座位"
        @mousedown.prevent
      >
        <ListItem
          v-for="hit in hits"
          :key="hit.floor + ':' + hit.area + ':' + hit.id"
          :title="hit.id"
          @select="select(hit)"
        >
          <template #meta>{{ hit.name }}</template>
        </ListItem>
        <EmptyState v-if="!hits.length" title="未找到匹配的座位" compact />
      </div>
    </div>
    <UiButton size="sm" aria-label="刷新" :disabled="loading || ranking" @click="refresh"
      ><RefreshCw :size="14" /><span class="refresh-text">刷新</span></UiButton
    >
  </CampusHeaderSlot>
  <div class="seat-browser" @keydown.esc="back">
    <div class="seat-toolbar">
      <strong v-if="current" class="library-name"><Landmark :size="16" />{{ library }}</strong>
      <SegmentedTabs
        v-if="current"
        compact
        :model-value="all ? 'all' : position.floor"
        :tabs="tabs"
        label="楼层"
        @update:model-value="level"
      />
      <div class="spacer"></div>
      <template v-if="canMap">
        <UiButton v-if="ranking" size="sm" @click="cancelRank">停止选座</UiButton>
        <UiButton v-else size="sm" @click="prefs?.show()"><Sparkles :size="14" />智能选座</UiButton>
        <SegmentedTabs
          compact
          :model-value="view"
          :tabs="views"
          label="视图"
          @update:model-value="viewAs"
        />
      </template>
    </div>
    <InlineAlert
      v-if="error || mapWarning"
      :tone="error ? 'error' : 'warning'"
      :title="error || mapWarning"
      dismissible
      :key="error || mapWarning"
      @dismiss="error ? (error = '') : (mapWarning = '')"
    />
    <div class="seat-workspace">
      <section class="seat-panel cv-panel">
        <header class="map-head">
          <UiButton v-if="choice || position.area" variant="ghost" size="sm" @click="back"
            ><ChevronLeft :size="14" />{{ choice ? '全区' : floorLabel + '总览' }}</UiButton
          >
          <strong>{{ all ? '全馆总览' : position.area ? name : floorLabel + '总览' }}</strong>
          <span class="spacer" />
          <span class="counts">{{
            ranking ? '正在查找空座…' : loading ? '正在查询…' : counts
          }}</span>
        </header>
        <div class="stage">
          <SeatMap
            v-if="enabled"
            :class="{ hidden: view === 'list' }"
            ref="renderer"
            :scene="scene"
            @ready="mapReady"
            @error="mapFailed"
            @no3d="no3d"
            @pick="select"
            @floor="mapFloor"
            @area="mapArea"
            @back="back"
            @blur="focused = false"
            @ranked="ranked"
          />
          <template v-if="view === 'list'">
            <div v-if="live?.seats.length" ref="list" class="seat-list">
              <UiButton
                v-for="s in live.seats"
                :key="s.id"
                size="sm"
                :disabled="!s.free"
                :aria-pressed="choice?.id === s.id"
                :variant="choice?.id === s.id ? 'primary' : s.free ? 'tinted' : 'secondary'"
                @click="select({ ...position, id: s.id })"
                >{{ s.id }}</UiButton
              >
            </div>
            <EmptyState
              v-else
              compact
              :busy="loading"
              :icon="loading ? LoaderCircle : CalendarCheck"
              :title="loading ? '正在查询座位…' : !position.area ? '请选择阅览区' : '暂无座位信息'"
            />
          </template>
        </div>
        <footer class="map-foot">
          <div class="legend" :class="{ listing: view === 'list' }">
            <span>空闲</span><span>不可用</span><span>选中</span>
          </div>
          <div class="spacer" />
          <template v-if="view !== 'list'">
            <UiIconButton
              v-if="view === '3d'"
              label="切换俯视"
              title="切换俯视"
              @click="renderer?.send('overhead')"
              ><Box :size="16"
            /></UiIconButton>
            <UiIconButton label="缩小" title="缩小" @click="renderer?.send('minus')"
              ><Minus :size="16"
            /></UiIconButton>
            <UiIconButton label="放大" title="放大" @click="renderer?.send('plus')"
              ><Plus :size="16"
            /></UiIconButton>
            <UiIconButton label="复位" title="复位" @click="renderer?.send('reset')"
              ><Maximize :size="16"
            /></UiIconButton>
          </template>
        </footer>
      </section>
      <aside class="seat-side cv-panel">
        <template v-if="!all">
          <div class="area-index">
            <div class="row">
              <strong>{{ floorLabel }}阅览区</strong><span>空闲 / 总数</span>
            </div>
            <div class="areas" role="listbox" aria-label="阅览区">
              <ListItem
                v-for="r in areaRows"
                :key="r.code"
                :title="r.name"
                :selected="position.area === r.code"
                @select="openArea(r.code)"
              >
                <template #meta>
                  <span v-if="r.total != null" class="capacity">
                    {{ r.free }} / {{ r.total }}
                    <span class="meter"
                      ><i :style="{ width: (r.total ? ((r.free ?? 0) * 100) / r.total : 0) + '%' }"
                    /></span>
                  </span>
                  <span v-else>—</span>
                </template>
              </ListItem>
            </div>
          </div>
          <div class="compact-areas">
            <MenuSelect
              label="阅览区"
              placeholder="选择阅览区"
              :model-value="position.area"
              :options="areaOptions"
              @update:model-value="openArea"
            />
          </div>
        </template>
        <div class="details">
          <template v-if="choice">
            <div class="row">
              <span>所选座位</span
              ><UiButton
                v-if="mappedSeat && view !== 'list'"
                size="sm"
                variant="ghost"
                @click="whole = !whole"
                >{{ whole ? '看近景' : '看全区' }}</UiButton
              >
            </div>
            <div class="row">
              <strong class="seat-id">{{ choice.id }}</strong
              ><span :class="{ free: bookable }">{{ status }}</span>
            </div>
            <span v-if="mappedSeat">{{ mappedSeat.description }}</span>
            <span v-if="choice.mate">同行座位 {{ choice.mate }}，仅预约本人座位</span>
            <span v-if="choice.detail">{{ choice.detail }}</span>
            <div v-if="mappedSeat" class="neighbors">
              <UiButton
                v-for="id in mappedSeat.alongside"
                :key="id"
                size="sm"
                @click="select({ ...position, id })"
                >同侧 {{ id }}</UiButton
              >
              <UiButton
                v-if="mappedSeat.opposite"
                size="sm"
                @click="select({ ...position, id: mappedSeat.opposite })"
                >对面 {{ mappedSeat.opposite }}</UiButton
              >
            </div>
          </template>
          <template v-else-if="all">
            <strong>楼层总览</strong><span>选择楼层，查看阅览区和座位。</span>
          </template>
          <template v-else-if="position.area">
            <strong>{{ name }}</strong
            ><span>{{ counts || '暂无空座统计' }}</span>
            <span>选择座位查看详情</span>
          </template>
          <template v-else-if="canMap">
            <strong>选座偏好</strong
            ><span>{{ size === '2' ? '双人' : '单人' }} · {{ preference }}</span>
          </template>
        </div>
        <div v-if="choice || (canMap && active)" class="seat-actions">
          <UiButton
            v-if="choice?.detail || choice?.mate"
            size="sm"
            :disabled="ranking"
            @click="next"
            >换一组</UiButton
          >
          <UiButton
            v-if="choice"
            size="sm"
            variant="primary"
            :disabled="!bookable || ranking"
            @click="booking ? reservation?.prepare(choice) : emit('book')"
          >
            {{ !booking ? '去预约' : reservation?.hasBooking ? '换到此座位' : '预约此座位' }}
          </UiButton>
          <UiButton v-else size="sm" :disabled="ranking" @click="prefs?.show(true)"
            >本区智能选座</UiButton
          >
        </div>
      </aside>
    </div>
  </div>
</template>
<style scoped src="./library/browser.css"></style>
