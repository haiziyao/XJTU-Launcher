<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue';
import { Motion } from 'motion-v';
import { X } from 'lucide-vue-next';

/**
 * Unified floating spatial card powered by motion-v spring physics.
 * Mirrors the tactile feel of YYsuni/2025-blog-public (MIT): bouncy scale-in
 * on mount, spring lift on hover, subtle press squish on tap, and optional
 * free-form whiteboard dragging in edit mode without remounting siblings.
 */
const props = withDefaults(
  defineProps<{
    id: string;
    label: string;
    x: number;
    y: number;
    order?: number;
    editing?: boolean;
    reducedMotion?: boolean;
    /** Disable the glass card shell (e.g. unboxed floating icon dock or pill). */
    bare?: boolean;
    /** Radius preset when `bare` is false. */
    shape?: 'squircle' | 'compact' | 'pill';
    /** Hover scale; interactive grids (calendar/nav) use a gentler lift. */
    hoverScale?: number;
    /** Elevate stacking order while an inner popover is open. */
    elevated?: boolean;
    /** Allow hiding this widget in edit mode. */
    removable?: boolean;
  }>(),
  {
    order: 0,
    editing: false,
    reducedMotion: false,
    bare: false,
    shape: 'squircle',
    hoverScale: 1.045,
    elevated: false,
    removable: true,
  },
);

const emit = defineEmits<{
  move: [coords: { x: number; y: number }];
  remove: [];
}>();

const dragging = ref(false);
let dragPointerId = -1;
let startX = 0;
let startY = 0;
let origX = 0;
let origY = 0;
let dragScale = 1;
let moved = false;

const spring = { type: 'spring' as const, stiffness: 320, damping: 25, mass: 0.85 };

// Only the transition out of the initial state should wait for the card's turn.
const initialState = computed(() =>
  props.reducedMotion
    ? { opacity: 1, scale: 1 }
    : {
        opacity: 0,
        scale: 0.72,
        transition: { out: { ...spring, delay: Math.min(props.order * 0.055, 0.38) } },
      },
);

const hoverState = computed(() =>
  props.reducedMotion || dragging.value || props.hoverScale === 1
    ? undefined
    : { scale: props.hoverScale, y: -3 },
);

const pressState = computed(() =>
  props.reducedMotion || dragging.value || props.elevated
    ? undefined
    : { scale: props.hoverScale > 1.03 ? 0.96 : 0.99 },
);

function onPointerDown(event: PointerEvent) {
  if (!props.editing || event.button !== 0) return;
  const target = event.target as HTMLElement | null;
  if (target?.closest('[data-card-remove]')) return;
  dragPointerId = event.pointerId;
  startX = event.clientX;
  startY = event.clientY;
  // Start at the visible position, even if a saved coordinate was clamped
  // on a smaller screen. The drawer scales the preview around the stage centre.
  const slot = event.currentTarget as HTMLElement;
  const stage = slot.parentElement?.getBoundingClientRect();
  const visible = slot.getBoundingClientRect();
  dragScale = Number(getComputedStyle(slot).getPropertyValue('--sp-stage-scale')) || 1;
  origX = stage?.width ? (visible.left - stage.left - stage.width / 2) / dragScale : props.x;
  origY = stage?.height ? (visible.top - stage.top - stage.height / 2) / dragScale : props.y;
  moved = false;
  window.addEventListener('pointermove', onPointerMove);
  window.addEventListener('pointerup', onPointerUp);
  window.addEventListener('pointercancel', onPointerUp);
}

function onPointerMove(event: PointerEvent) {
  if (event.pointerId !== dragPointerId) return;
  const dx = event.clientX - startX;
  const dy = event.clientY - startY;
  if (!moved && Math.hypot(dx, dy) < 4) return;
  moved = true;
  dragging.value = true;
  emit('move', { x: Math.round(origX + dx / dragScale), y: Math.round(origY + dy / dragScale) });
}

function stopDragListeners() {
  window.removeEventListener('pointermove', onPointerMove);
  window.removeEventListener('pointerup', onPointerUp);
  window.removeEventListener('pointercancel', onPointerUp);
}

function onPointerUp(event: PointerEvent) {
  if (event.pointerId !== dragPointerId) return;
  stopDragListeners();
  if (moved) {
    // Suppress the accidental click right after releasing a drag.
    const suppress = (ev: MouseEvent) => {
      ev.stopPropagation();
      ev.preventDefault();
    };
    window.addEventListener('click', suppress, { capture: true, once: true });
    setTimeout(() => window.removeEventListener('click', suppress, { capture: true }), 0);
  }
  dragging.value = false;
  dragPointerId = -1;
}

onBeforeUnmount(stopDragListeners);
</script>

<template>
  <div
    class="floating-slot"
    :class="{
      'is-editing': editing,
      'is-dragging': dragging,
      'is-elevated': elevated,
    }"
    :style="{ '--card-x': x + 'px', '--card-y': y + 'px' }"
    @pointerdown="onPointerDown"
  >
    <Motion
      as="div"
      class="floating-motion"
      :class="[
        !bare && 'spatial-card',
        !bare && shape,
        { 'is-bare': bare, 'is-dragging-card': dragging },
      ]"
      :initial="initialState"
      :animate="{ opacity: 1, scale: dragging ? 1.04 : 1, y: 0 }"
      :while-hover="hoverState"
      :while-press="pressState"
      :transition="reducedMotion ? { duration: 0 } : spring"
    >
      <button
        v-if="editing && removable"
        type="button"
        class="floating-remove"
        data-card-remove
        :title="`从白板收起「${label}」`"
        :aria-label="`从白板收起${label}`"
        @click.stop="emit('remove')"
      >
        <X :size="12" />
      </button>
      <slot />
    </Motion>
  </div>
</template>

<style scoped>
.floating-slot {
  position: absolute;
  left: 50%;
  top: 50%;
  z-index: 10;
  transform-origin: top left;
  transform: scale(var(--sp-stage-scale, 1))
    translate3d(
      clamp(12px - 50vw, var(--card-x), 50vw - 100% - 12px),
      clamp(12px - 50vh, var(--card-y), 50vh - 100% - 12px),
      0
    );
  will-change: transform;
}
.floating-slot:hover {
  z-index: 24;
}
.floating-slot.is-elevated {
  z-index: 60 !important;
}
.floating-slot.is-dragging {
  z-index: 80 !important;
  cursor: grabbing;
}
.floating-slot.is-editing {
  cursor: grab;
}

.floating-motion {
  position: relative;
  transform-origin: center center;
}
.floating-slot.is-editing .floating-motion::after {
  content: '';
  position: absolute;
  inset: -6px;
  border: 1.5px dashed var(--sp-brand);
  border-radius: 42px;
  opacity: 0.45;
  pointer-events: none;
  transition: opacity var(--duration-fast) ease;
}
.floating-slot.is-editing:hover .floating-motion::after {
  opacity: 0.9;
}
.floating-motion.is-dragging-card {
  box-shadow:
    0 46px 72px -20px rgba(15, 23, 42, 0.22),
    inset 0 0 28px rgba(255, 255, 255, 0.58);
}

.floating-remove {
  position: absolute;
  top: -7px;
  right: -7px;
  z-index: 12;
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  padding: 0;
  border: 1.5px solid var(--sp-card-border);
  border-radius: 50%;
  background: var(--sp-card-strong);
  color: var(--sp-ink-2);
  box-shadow: 0 4px 12px rgba(15, 23, 42, 0.14);
  cursor: pointer;
  transition:
    background var(--duration-fast) ease,
    color var(--duration-fast) ease,
    border-color var(--duration-fast) ease;
}
.floating-remove:hover {
  background: var(--danger);
  border-color: var(--danger);
  color: #ffffff;
}
</style>
