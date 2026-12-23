<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';

export type SpatialPalette = 'sky' | 'mint' | 'sakura' | 'ginkgo' | 'dark';

/**
 * Constrained bottom-band blurred bubbles backdrop, inspired by
 * YYsuni/2025-blog-public (MIT). Keeps the upper/center canvas bright and
 * serene while softly tinting the bottom edge at ~6 fps (zero CPU pressure).
 */
const props = withDefaults(
  defineProps<{
    palette?: SpatialPalette;
    dark?: boolean;
    reducedMotion?: boolean;
    hidden?: boolean;
  }>(),
  { palette: 'sky', dark: false, reducedMotion: false, hidden: false },
);

const PALETTE_COLORS: Record<SpatialPalette, string[]> = {
  sky: ['#bbf7d0', '#bae6fd', '#fef3c7', '#e0e7ff'],
  mint: ['#86efac', '#99f6e4', '#fef08a', '#e0f2fe'],
  sakura: ['#fbcfe8', '#fde68a', '#e9d5ff', '#ffe4e6'],
  ginkgo: ['#fde68a', '#fed7aa', '#d9f99d', '#fef3c7'],
  dark: ['#1e3a8a', '#0f766e', '#312e81', '#1e293b'],
};

interface Bubble {
  x: number;
  y: number;
  r: number;
  vx: number;
  vy: number;
  colorIndex: number;
}

const canvasRef = ref<HTMLCanvasElement | null>(null);
let timer: ReturnType<typeof setInterval> | undefined;
let observer: ResizeObserver | undefined;
let cw = 0;
let ch = 0;

// Bubbles stay mainly along the bottom band (80%-96% height) with two subtle
// upper corner whispers, keeping the center crystal clear.
const bubbles: Bubble[] = [
  { x: 0.14, y: 0.9, r: 0.36, vx: 0.0014, vy: -0.0005, colorIndex: 0 },
  { x: 0.48, y: 0.94, r: 0.32, vx: -0.0011, vy: -0.0004, colorIndex: 1 },
  { x: 0.85, y: 0.88, r: 0.36, vx: -0.0013, vy: -0.0005, colorIndex: 2 },
  { x: 0.22, y: 0.16, r: 0.2, vx: 0.0007, vy: 0.0004, colorIndex: 3 },
  { x: 0.78, y: 0.14, r: 0.22, vx: -0.0006, vy: 0.0004, colorIndex: 1 },
];

function effectivePalette(): SpatialPalette {
  return props.dark ? 'dark' : props.palette;
}

function draw(step: boolean) {
  const canvas = canvasRef.value;
  if (!canvas || props.hidden) return;
  const ctx = canvas.getContext('2d');
  if (!ctx || !cw || !ch) return;

  const active = effectivePalette();
  const colors = PALETTE_COLORS[active] ?? PALETTE_COLORS.sky;
  ctx.clearRect(0, 0, cw, ch);

  for (let i = 0; i < bubbles.length; i += 1) {
    const b = bubbles[i];
    if (step) {
      b.x += b.vx;
      b.y += b.vy;
      if (b.x < 0.06 || b.x > 0.94) b.vx *= -1;
      const minY = i < 3 ? 0.78 : 0.08;
      const maxY = i < 3 ? 0.98 : 0.28;
      if (b.y < minY || b.y > maxY) b.vy *= -1;
    }
    const cx = b.x * cw;
    const cy = b.y * ch;
    const rad = b.r * Math.max(cw, ch);
    const grad = ctx.createRadialGradient(cx, cy, 0, cx, cy, rad);
    grad.addColorStop(0, colors[b.colorIndex % colors.length]);
    grad.addColorStop(1, 'transparent');
    ctx.globalAlpha = active === 'dark' ? 0.48 : 0.62;
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.arc(cx, cy, rad, 0, Math.PI * 2);
    ctx.fill();
  }
}

function syncSize() {
  const canvas = canvasRef.value;
  if (!canvas) return;
  cw = Math.max(320, Math.floor(canvas.clientWidth / 2));
  ch = Math.max(240, Math.floor(canvas.clientHeight / 2));
  canvas.width = cw;
  canvas.height = ch;
  draw(false);
}

function syncLoop() {
  if (timer) {
    clearInterval(timer);
    timer = undefined;
  }
  const prefersReduced =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
  if (props.reducedMotion || prefersReduced || props.hidden) return;
  // 6 fps keeps movement silky behind a 52px blur with negligible CPU usage.
  timer = setInterval(() => draw(true), 166);
}

function attachObserver(canvas: HTMLCanvasElement | null) {
  observer?.disconnect();
  observer = undefined;
  if (!canvas) return;
  syncSize();
  if (typeof ResizeObserver !== 'undefined') {
    observer = new ResizeObserver(() => syncSize());
    observer.observe(canvas);
  }
}

watch(canvasRef, (canvas) => {
  attachObserver(canvas);
});

watch(
  () => [props.palette, props.dark, props.hidden],
  () => {
    draw(false);
    syncLoop();
  },
);

watch(() => props.reducedMotion, syncLoop);

onMounted(() => {
  attachObserver(canvasRef.value);
  syncLoop();
});

onBeforeUnmount(() => {
  if (timer) clearInterval(timer);
  observer?.disconnect();
});
</script>

<template>
  <div v-if="!hidden" class="spatial-aura-layer" aria-hidden="true">
    <canvas ref="canvasRef" class="spatial-aura-canvas" />
  </div>
</template>

<style scoped>
.spatial-aura-layer {
  position: absolute;
  inset: -40px;
  z-index: 0;
  overflow: hidden;
  filter: blur(52px);
  pointer-events: none;
}
.spatial-aura-canvas {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
