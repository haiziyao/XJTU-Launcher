<script setup lang="ts">
import { computed, onBeforeUnmount } from 'vue';
import PetArt from './PetArt.vue';
import { petDisplayName, type PetId } from '../shared/pets';
import type { PetState } from '../types';

const props = defineProps<{
  state: PetState;
  message: string;
  variant: PetId;
  collapsed?: boolean;
}>();
const emit = defineEmits<{ check: []; pet: [] }>();

let clickTimer: ReturnType<typeof setTimeout> | undefined;

const label = computed(() => {
  switch (props.state) {
    case 'checking':
      return '正在检查校园网络';
    case 'ok':
      return props.message || '校园网络正常';
    case 'vpn':
      return props.message || '已通过 WebVPN 连通';
    case 'warn':
      return props.message || '校园网络异常';
    case 'sleepy':
      return props.message || '夜深了，打盹中';
    case 'classSoon':
      return props.message || '今日有课';
    case 'update':
      return props.message || '发现新版本可更新';
    case 'happy':
      return props.message || `${petDisplayName(props.variant)}被你摸开心啦`;
    default:
      return '校园网络';
  }
});

const shortTip = computed(() => {
  switch (props.state) {
    case 'checking':
      return '检查网络…';
    case 'ok':
      return '校园网直连';
    case 'vpn':
      return 'WebVPN 已连';
    case 'warn':
      return '网络异常';
    case 'sleepy':
      return '夜深打盹中';
    case 'classSoon':
      return props.message || '今日有课';
    case 'update':
      return '发现新版本';
    case 'happy':
      return '好开心 ♥';
    default:
      return '点击自检';
  }
});

const hint = computed(() => {
  if (props.state === 'idle') return '点一下检查校园网络 · 双击或右键摸摸';
  if (props.state === 'checking' || props.state === 'happy') return label.value;
  return `${label.value} · 点一下检查网络`;
});

function clearClickTimer() {
  if (clickTimer !== undefined) {
    clearTimeout(clickTimer);
    clickTimer = undefined;
  }
}

function onClick() {
  if (props.state === 'checking') return;
  clearClickTimer();
  clickTimer = setTimeout(() => {
    clickTimer = undefined;
    emit('check');
  }, 210);
}

function onPet() {
  if (props.state === 'checking') return;
  clearClickTimer();
  emit('pet');
}

onBeforeUnmount(clearClickTimer);
</script>

<template>
  <div class="sidebar-pet-wrap" :class="{ 'is-collapsed': collapsed }">
    <button
      type="button"
      class="sidebar-pet"
      :class="`is-${state}`"
      :title="hint"
      :aria-label="`${label}，点击检查`"
      :aria-busy="state === 'checking'"
      :disabled="state === 'checking'"
      @click="onClick"
      @dblclick.prevent="onPet"
      @contextmenu.prevent="onPet"
    >
      <span class="pet-slot">
        <PetArt :variant="variant" />
        <span class="pet-think" aria-hidden="true"><i></i><i></i><i></i></span>
        <span class="pet-status" role="status">{{ state === 'idle' ? '' : label }}</span>
      </span>
      <span v-if="!collapsed" class="pet-hover-tip" aria-hidden="true">{{ shortTip }}</span>
    </button>
  </div>
</template>

<style scoped>
.sidebar-pet-wrap {
  display: flex;
  justify-content: center;
  width: 100%;
  padding: 0 8px 4px;
  flex-shrink: 0;
}
.sidebar-pet-wrap.is-collapsed {
  padding: 0 4px 4px;
}

.sidebar-pet {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  width: 100%;
  padding: 2px 4px 3px;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: inherit;
  cursor: pointer;
  transition: background var(--duration-fast) ease;
}
.sidebar-pet-wrap.is-collapsed .sidebar-pet {
  padding: 2px 0;
}
.sidebar-pet:hover:not(:disabled) {
  background: var(--nav-hover);
}
.sidebar-pet:disabled {
  cursor: default;
  opacity: 1;
}
.sidebar-pet:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}

.pet-slot {
  position: relative;
  display: block;
  width: 48px;
  height: 46px;
  flex-shrink: 0;
  transition:
    width var(--sidebar-motion),
    height var(--sidebar-motion),
    transform var(--duration) var(--ease-out);
}
.sidebar-pet-wrap.is-collapsed .pet-slot {
  width: 38px;
  height: 36px;
}
.sidebar-pet:hover:not(:disabled) .pet-slot {
  transform: translateY(-1px) scale(1.04);
}
.sidebar-pet:active:not(:disabled) .pet-slot {
  transform: scale(0.95);
}

/* Checking: drifting thought dots beside the head. */
.pet-think {
  position: absolute;
  top: -2px;
  right: -4px;
  display: flex;
  gap: 2px;
  padding: 2.5px 4.5px;
  border-radius: var(--radius-full);
  background: var(--surface);
  box-shadow: var(--shadow-sm);
  opacity: 0;
  pointer-events: none;
  transition: opacity var(--duration-fast) ease;
}
.pet-think i {
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: var(--accent);
  animation: pet-dot 900ms ease-in-out infinite;
}
.pet-think i:nth-child(2) {
  animation-delay: 140ms;
}
.pet-think i:nth-child(3) {
  animation-delay: 280ms;
}

/* Hover-only micro pill: zero vertical height impact so navigation never jumps. */
.pet-hover-tip {
  position: absolute;
  left: 50%;
  bottom: -16px;
  z-index: 8;
  max-width: calc(100% - 4px);
  padding: 1px 7px;
  border-radius: var(--radius-full);
  background: var(--text);
  color: var(--surface);
  font-size: 10px;
  line-height: 1.45;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  pointer-events: none;
  opacity: 0;
  transform: translateX(-50%) translateY(2px);
  transition:
    opacity var(--duration-fast) ease,
    transform var(--duration-fast) ease;
}
.sidebar-pet:hover:not(:disabled) .pet-hover-tip,
.sidebar-pet:focus-visible .pet-hover-tip {
  opacity: 0.9;
  transform: translateX(-50%) translateY(0);
}

.pet-status {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
  border: 0;
}

@keyframes pet-dot {
  0%,
  100% {
    transform: translateY(0);
    opacity: 0.45;
  }
  50% {
    transform: translateY(-2.5px);
    opacity: 1;
  }
}
</style>
