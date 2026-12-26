<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import UiButton from '../../components/ui/UiButton.vue';
import UiDialog from '../../components/ui/UiDialog.vue';
import { bridge } from '../../shared/bridge';
import type { HomeLayoutMode } from './useHomeLayout';

const props = defineProps<{
  mode: HomeLayoutMode;
  target: HTMLButtonElement | null;
  fallback?: boolean;
}>();
const invite = computed(() => props.mode === 'classic');
const title = computed(() => (invite.value ? '试试灵动白板' : '想回经典主页？'));
const open = ref(false);
let requested = false;
let disposed = false;

// Only consume a hint when its real control is mounted on a visible page.
async function requestHint() {
  if (requested || document.hidden || !props.target?.isConnected) return;
  requested = true;
  document.removeEventListener('visibilitychange', requestHint);
  try {
    const show = await bridge.takeHomeGuide(props.mode);
    if (!disposed) open.value = show;
  } catch (error) {
    console.warn('主页引导不可用', error);
  }
}
onMounted(() => {
  if (document.hidden) document.addEventListener('visibilitychange', requestHint);
  else void requestHint();
});
watch(() => props.target, requestHint, { flush: 'post' });
onBeforeUnmount(() => {
  disposed = true;
  document.removeEventListener('visibilitychange', requestHint);
});

function activate() {
  const control = props.target;
  open.value = false;
  control?.click();
}

const anchor = ref<{
  x: number;
  y: number;
  width: number;
  height: number;
  vw: number;
  vh: number;
}>();
watch(
  [open, () => props.target],
  ([visible, button], _, onCleanup) => {
    anchor.value = undefined;
    if (!visible || !button) return;
    const measure = () => {
      const rect = button.getBoundingClientRect();
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      const width = rect.width + 18;
      const height = rect.height + 14;
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const last = anchor.value;
      if (
        last &&
        last.x === x &&
        last.y === y &&
        last.width === width &&
        last.height === height &&
        last.vw === vw &&
        last.vh === vh
      )
        return;
      anchor.value = { x, y, width, height, vw, vh };
    };
    // The floating card scales on entry. Follow that animation only while the
    // hint is on screen, then rely on layout changes rather than polling.
    let frame = 0;
    const follow = () => {
      cancelAnimationFrame(frame);
      const until = performance.now() + 950;
      const tick = () => {
        measure();
        if (performance.now() < until) frame = requestAnimationFrame(tick);
      };
      tick();
    };
    follow();
    window.addEventListener('resize', follow);
    window.addEventListener('scroll', measure, true);
    onCleanup(() => {
      cancelAnimationFrame(frame);
      window.removeEventListener('resize', follow);
      window.removeEventListener('scroll', measure, true);
    });
  },
  { flush: 'post' },
);

// The user can put the actions card anywhere. Point from the other side of
// the label when its default position would cover the highlighted control.
const placement = computed(() => {
  if (!anchor.value) return;
  const { x, y, width, height, vw, vh } = anchor.value;
  const below = y < vh / 2;
  const right = x >= Math.min(425, vw / 2);
  const left = Math.max(28, Math.min(vw - 490, right ? x - 505 : x + 90));
  const top = below ? Math.min(vh - 235, Math.max(y + 153, 212)) : Math.max(24, y - 340);
  const dx = right ? 1 : -1;
  const dy = below ? 1 : -1;
  const sx = left + (right ? 275 : 8);
  const sy = top + (below ? 21 : 181);
  const ex = x - dx * 7;
  const ey = y + dy * 42;
  const bend = (ex - sx) * 0.44;
  return {
    focus: {
      left: x - width / 2 + 'px',
      top: y - height / 2 + 'px',
      width: width + 'px',
      height: height + 'px',
    },
    copy: { left: left + 'px', top: top + 'px' },
    curve: `M${sx} ${sy} C${sx + bend} ${sy - dy * 58} ${ex - bend * 0.55} ${sy + dy * 39} ${ex - dx} ${ey + dy * 3}`,
    tip: `translate(${ex} ${ey}) scale(${dx} ${dy})`,
  };
});
</script>

<template>
  <UiDialog v-if="placement" :title="title" @close="open = false">
    <div class="home-guide" @click.self="open = false">
      <div class="guide-copy" :style="placement.copy">
        <h2>{{ title }}</h2>
        <svg class="underline" aria-hidden="true" viewBox="0 0 200 13">
          <path d="M2 9 Q 81 -2 187 6 Q 113 3 39 10 M142 7 l48 -1" />
        </svg>
        <template v-if="invite">
          <p>把课表、日历和待办摆在顺手的位置。</p>
          <p>不习惯？随时可以切回经典主页。</p>
        </template>
        <p v-else-if="fallback">点「白板设置」，在「主页风格」里选「经典主页」。</p>
        <template v-else>
          <p>点九宫格，在「主页风格」里选「经典主页」。</p>
          <p>如果收起了九宫格，点「白板设置」也可以。</p>
        </template>
        <div class="guide-actions">
          <UiButton v-if="invite" variant="ghost" @click="open = false">留在经典主页</UiButton>
          <UiButton variant="primary" @click="invite ? activate() : (open = false)">
            {{ invite ? '试试白板' : '知道了' }}
          </UiButton>
        </div>
      </div>
      <UiButton
        class="guide-focus"
        variant="ghost"
        :style="placement.focus"
        :aria-label="invite ? '切换灵动白板' : '白板排布与组件设置'"
        @click="activate"
      >
        <svg class="circle" aria-hidden="true" viewBox="0 0 150 60" preserveAspectRatio="none">
          <path d="M111 5 C65 -4 0 8 3 33 S55 61 100 55 S175 14 102 5 C75 2 55 2 37 9" />
          <path d="M31 9 C9 15 0 22 1 33 C3 53 34 57 53 58" opacity=".7" />
        </svg>
      </UiButton>
      <svg class="swoop" aria-hidden="true" width="100%" height="100%">
        <path :d="placement.curve" />
        <path :transform="placement.tip" d="M-27 12 Q-18 10 0 0 Q3 12 8 27" />
      </svg>
    </div>
  </UiDialog>
</template>

<style scoped>
@font-face {
  font-family: 'Launcher Home Notes';
  src: url('../../assets/fonts/home-guide.woff2') format('woff2');
  font-display: swap;
}
.home-guide {
  position: absolute;
  inset: 0;
  color: var(--accent-contrast);
  user-select: none;
}
.guide-focus.btn {
  position: absolute;
  border-radius: var(--radius-full);
  padding: 0;
  box-shadow: 0 0 0 150vmax var(--text);
  box-shadow: 0 0 0 150vmax color-mix(in srgb, var(--text) 76%, transparent);
  transition: none;
}
.guide-copy {
  position: absolute;
  z-index: 1;
  width: max-content;
  max-width: min(490px, 100vw - 56px);
  font-family: 'Launcher Home Notes', 'Kaiti SC', KaiTi, var(--font-sans);
}
.guide-copy::before {
  content: '';
  position: absolute;
  inset: -110px -150px;
  pointer-events: none;
  z-index: -1;
  background: radial-gradient(
    ellipse closest-side,
    color-mix(in srgb, var(--text) 73%, transparent) 13%,
    transparent
  );
}
.guide-copy h2 {
  margin: 0;
  color: inherit;
  font: inherit;
  font-size: 34px;
  line-height: 1.35;
  letter-spacing: 1px;
  transform: rotate(-2deg);
  transform-origin: left;
}
.guide-copy p {
  margin: 15px 0 0;
  font: inherit;
  font-size: 20px;
  line-height: 1.6;
  color: inherit;
  text-shadow: var(--shadow-xs);
}
.guide-copy p + p {
  margin-top: 0;
  font-size: 18px;
  color: color-mix(in srgb, var(--accent-contrast) 86%, transparent);
}
.home-guide svg {
  pointer-events: none;
  fill: none;
  stroke: var(--warning-soft);
  stroke: color-mix(in srgb, var(--warning-soft) 78%, var(--warning));
  stroke-width: 3.2;
  stroke-linejoin: round;
  stroke-linecap: round;
  overflow: visible;
}
.swoop {
  position: absolute;
  inset: 0;
  z-index: 2;
}
.circle {
  position: absolute;
  left: -6%;
  top: -9%;
  width: 112%;
  height: 118%;
  transform: rotate(-4deg);
}
.circle path {
  vector-effect: non-scaling-stroke;
}
.underline {
  display: block;
  margin-top: -6px;
  width: 221px;
}
.guide-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 22px;
  font-family: var(--font-sans);
}
.guide-actions .btn {
  min-height: 34px;
  padding-inline: 16px;
}
.guide-actions .btn.ghost {
  color: var(--accent-contrast);
  background: color-mix(in srgb, var(--accent-contrast) 15%, transparent);
}
</style>
