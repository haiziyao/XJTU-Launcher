<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
import type { Choice, Place, Room } from '../pages/reservations/library/seats';

const props = defineProps<{
  scene: {
    view: '2d' | '3d';
    number: number;
    all: boolean;
    area: string;
    floor: string;
    id?: string;
    mate?: string;
    free?: string[];
    whole: boolean;
  } | null;
}>();
const emit = defineEmits<{
  ready: [rooms: Room[]];
  error: [reason: string];
  no3d: [];
  pick: [choice: Choice];
  area: [place: Place];
  floor: [number: number];
  back: [];
  blur: [];
  ranked: [seq: number, choices: Choice[]];
}>();
const frame = ref<HTMLIFrameElement>();
let channel: MessagePort | undefined;
let timer: ReturnType<typeof setTimeout>;
let ready = false;
function send(type: string, payload: Record<string, unknown> = {}) {
  if (ready) channel?.postMessage({ ...payload, type });
}
function sync() {
  if (props.scene) send('show', props.scene);
}
function fail() {
  emit('error', '座位地图未能加载，已切换到列表。');
}
function connect() {
  if (!frame.value?.contentWindow) return;
  channel?.close();
  const { port1, port2 } = new MessageChannel();
  channel = port1;
  port1.onmessage = ({ data: m }) => {
    if (!m || typeof m !== 'object') return;
    switch (m.type) {
      case 'ready':
        if (ready || !Array.isArray(m.rooms) || !m.rooms.length) return fail();
        clearTimeout(timer);
        ready = true;
        emit('ready', m.rooms);
        sync();
        break;
      case 'no3d':
        emit('no3d');
        break;
      case 'area':
        emit('area', m);
        break;
      case 'floor':
        emit('floor', m.number);
        break;
      case 'seat':
        emit('pick', m);
        break;
      case 'back':
        emit('back');
        break;
      case 'blur':
        emit('blur');
        break;
      case 'ranked':
        emit('ranked', m.seq, m.list);
        break;
      case 'error':
        fail();
    }
  };
  // A sandboxed frame has an opaque origin. Transfer one private port to the
  // fixed child, then accept only this port's navigation/selection messages.
  frame.value.contentWindow.postMessage('seat-map-init', '*', [port2]);
}
onMounted(() => {
  timer = setTimeout(fail, 10000);
});
onBeforeUnmount(() => {
  clearTimeout(timer);
  channel?.close();
});
watch(() => props.scene, sync, { flush: 'post' });
defineExpose({ send });
</script>
<template>
  <iframe
    ref="frame"
    title="图书馆座位图"
    sandbox="allow-scripts"
    referrerpolicy="no-referrer"
    src="/seat-map/viewer.html"
    @load="connect"
    @error="fail"
  />
</template>
<style scoped>
iframe {
  border: 0;
  width: 100%;
  height: 100%;
  display: block;
}
</style>
