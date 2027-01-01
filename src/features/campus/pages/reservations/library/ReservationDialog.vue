<script setup lang="ts">
import { computed, ref, shallowRef } from 'vue';
import { CalendarCheck, LoaderCircle } from 'lucide-vue-next';
import SettingsDialog from '../../../../../components/ui/SettingsDialog.vue';
import UiButton from '../../../../../components/ui/UiButton.vue';
import EmptyState from '../../../../../components/ui/EmptyState.vue';
import InlineAlert from '../../../../../components/ui/InlineAlert.vue';
import CampusHeaderSlot from '../../../widgets/CampusHeaderSlot.vue';
import { bridge } from '../../../../../shared/bridge';
import type { LibraryReservation, LibraryIntent, LibraryPreview } from '../../../../../types';
import { message } from './useSeatBrowser';
import type { Choice } from './seats';

const emit = defineEmits<{ refresh: [] }>();
const open = ref(false);
const loading = ref(false),
  submitting = ref(false);
const mine = shallowRef<LibraryReservation | null>();
const draft = shallowRef<LibraryPreview>();
const review = computed(() => draft.value?.review);
const notice = ref(''),
  failure = ref(''),
  unverified = ref(false);
const title = computed(() => (review.value ? '确认' + review.value.label : '我的预约'));
let request = 0;
function close() {
  if (submitting.value) return;
  ++request;
  open.value = false;
  draft.value = undefined;
  loading.value = false;
}
async function preview(intent?: LibraryIntent) {
  if (submitting.value || loading.value) return;
  const seq = ++request;
  open.value = true;
  loading.value = true;
  failure.value = '';
  notice.value = '';
  draft.value = undefined;
  try {
    if (intent) {
      const data = await bridge.libraryPrepare(intent);
      if (request === seq) {
        draft.value = data;
        mine.value = data.review.reservation;
      }
    } else {
      const data = (await bridge.schoolQuery({ type: 'libraryReservations' }, undefined, true)) as {
        reservation: LibraryReservation | null;
      };
      if (data?.reservation === undefined) throw new Error('未能识别当前预约');
      if (request === seq) mine.value = data.reservation;
    }
  } catch (e) {
    if (request === seq) {
      mine.value = undefined;
      failure.value = message(e);
    }
  } finally {
    if (request === seq) loading.value = false;
  }
}
function prepare(choice: Choice) {
  void preview({ type: 'seat', seat: choice.id, floor: choice.floor, area: choice.area });
}
async function confirm() {
  const id = draft.value?.previewId;
  if (!id || submitting.value) return;
  submitting.value = true;
  try {
    const result = await bridge.libraryConfirm(id, true);
    if (!result.ok) throw new Error(result.message || '学校未确认操作结果');
    mine.value = result.reservation;
    notice.value = result.message;
    unverified.value = result.verified === false;
  } catch (e) {
    mine.value = undefined;
    failure.value = message(e) + '。请先核对我的预约，系统不会自动重试。';
  } finally {
    draft.value = undefined;
    submitting.value = false;
    emit('refresh');
  }
}
defineExpose({ prepare, hasBooking: computed(() => !!mine.value) });
</script>

<template>
  <CampusHeaderSlot slot="actions">
    <UiButton size="sm" @click="preview()"><CalendarCheck :size="14" />我的预约</UiButton>
  </CampusHeaderSlot>
  <SettingsDialog :title="title" :open="open" @close="close">
    <EmptyState v-if="loading" title="正在核对预约信息…" :icon="LoaderCircle" busy compact />
    <div v-else class="reservation-details">
      <InlineAlert v-if="failure" tone="error" :title="failure" />
      <InlineAlert v-if="notice" :tone="unverified ? 'warning' : 'info'" :title="notice" />
      <div v-if="mine">
        <p>当前预约 · {{ mine.status }}</p>
        <strong>{{ mine.area }}　{{ mine.seat }}</strong>
      </div>
      <p v-else-if="mine === null && !review && !notice">当前没有预约</p>
      <div v-if="review?.seat">
        <p>{{ review.action === 'change' ? '换到' : '预约' }}以下座位</p>
        <strong>{{ review.areaName }}　{{ review.seat }}</strong>
      </div>
      <p v-if="review">确认后将向学校提交{{ review.label }}申请。</p>
      <div v-else-if="mine?.actions.length" class="actions">
        <UiButton
          v-for="a in mine.actions"
          :key="a.kind"
          :danger="a.kind === 'cancel'"
          @click="preview({ type: 'action', kind: a.kind, reserveId: mine.reserveId })"
          >{{ a.label }}</UiButton
        >
      </div>
    </div>
    <template #footer>
      <UiButton :disabled="submitting" @click="close">{{ review ? '返回' : '关闭' }}</UiButton>
      <UiButton
        v-if="review"
        variant="primary"
        :danger="review.action === 'cancel'"
        :disabled="submitting"
        @click="confirm"
      >
        {{ submitting ? '正在提交…' : title }}
      </UiButton>
      <UiButton v-else :disabled="loading" @click="preview()">刷新预约</UiButton>
    </template>
  </SettingsDialog>
</template>
<style scoped>
.reservation-details {
  display: grid;
  gap: var(--space-16);
  line-height: 1.6;
  overflow-wrap: anywhere;
}
.reservation-details p {
  margin: 0;
  color: var(--text-secondary);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}
</style>
