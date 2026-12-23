<script setup lang="ts">
import { computed } from 'vue';

/**
 * Pure SVG 7-segment digital clock with subtle unlit ghost segments.
 * Updates only the changed SVG segment classes — zero layout reflow.
 */
const props = withDefaults(
  defineProps<{
    now: Date;
    showSeconds?: boolean;
  }>(),
  { showSeconds: false },
);

const SEG_MAP: Record<string, boolean[]> = {
  '0': [true, true, true, true, true, true, false],
  '1': [false, true, true, false, false, false, false],
  '2': [true, true, false, true, true, false, true],
  '3': [true, true, true, true, false, false, true],
  '4': [false, true, true, false, false, true, true],
  '5': [true, false, true, true, false, true, true],
  '6': [true, false, true, true, true, true, true],
  '7': [true, true, true, false, false, false, false],
  '8': [true, true, true, true, true, true, true],
  '9': [true, true, true, true, false, true, true],
};

// Beveled 7-segment polygons in a 28×48 coordinate box.
const POLYS = [
  '4,2 24,2 20.5,5.5 7.5,5.5', // a (top)
  '25,3.5 25,22.5 21.5,19.5 21.5,6.8', // b (top-right)
  '25,25.5 25,44.5 21.5,41.2 21.5,28.5', // c (bottom-right)
  '4,46 24,46 20.5,42.5 7.5,42.5', // d (bottom)
  '3,25.5 6.5,28.5 6.5,41.2 3,44.5', // e (bottom-left)
  '3,3.5 6.5,6.8 6.5,19.5 3,22.5', // f (top-left)
  '4.5,24 7.8,21.4 20.2,21.4 23.5,24 20.2,26.6 7.8,26.6', // g (middle)
];

const pad2 = (n: number) => String(n).padStart(2, '0');

const digits = computed(() => {
  const hh = pad2(props.now.getHours());
  const mm = pad2(props.now.getMinutes());
  const ss = pad2(props.now.getSeconds());
  return {
    h1: SEG_MAP[hh[0]] ?? SEG_MAP['0'],
    h2: SEG_MAP[hh[1]] ?? SEG_MAP['0'],
    m1: SEG_MAP[mm[0]] ?? SEG_MAP['0'],
    m2: SEG_MAP[mm[1]] ?? SEG_MAP['0'],
    s1: SEG_MAP[ss[0]] ?? SEG_MAP['0'],
    s2: SEG_MAP[ss[1]] ?? SEG_MAP['0'],
    label: props.showSeconds ? `${hh}:${mm}:${ss}` : `${hh}:${mm}`,
  };
});

const viewBox = computed(() => (props.showSeconds ? '0 0 248 48' : '0 0 156 48'));
</script>

<template>
  <time class="seg-clock-wrap" :datetime="now.toISOString()" :aria-label="digits.label">
    <svg
      class="seg-clock-svg"
      :class="{ 'has-seconds': showSeconds }"
      :viewBox="viewBox"
      aria-hidden="true"
    >
      <g transform="translate(0, 0)">
        <polygon
          v-for="(pts, i) in POLYS"
          :key="`h1-${i}`"
          class="seg"
          :class="{ on: digits.h1[i] }"
          :points="pts"
        />
      </g>
      <g transform="translate(36, 0)">
        <polygon
          v-for="(pts, i) in POLYS"
          :key="`h2-${i}`"
          class="seg"
          :class="{ on: digits.h2[i] }"
          :points="pts"
        />
      </g>
      <circle class="seg-colon" cx="78" cy="15" r="2.7" />
      <circle class="seg-colon" cx="78" cy="33" r="2.7" />
      <g transform="translate(92, 0)">
        <polygon
          v-for="(pts, i) in POLYS"
          :key="`m1-${i}`"
          class="seg"
          :class="{ on: digits.m1[i] }"
          :points="pts"
        />
      </g>
      <g transform="translate(128, 0)">
        <polygon
          v-for="(pts, i) in POLYS"
          :key="`m2-${i}`"
          class="seg"
          :class="{ on: digits.m2[i] }"
          :points="pts"
        />
      </g>
      <template v-if="showSeconds">
        <circle class="seg-colon" cx="170" cy="15" r="2.7" />
        <circle class="seg-colon" cx="170" cy="33" r="2.7" />
        <g transform="translate(184, 0)">
          <polygon
            v-for="(pts, i) in POLYS"
            :key="`s1-${i}`"
            class="seg"
            :class="{ on: digits.s1[i] }"
            :points="pts"
          />
        </g>
        <g transform="translate(220, 0)">
          <polygon
            v-for="(pts, i) in POLYS"
            :key="`s2-${i}`"
            class="seg"
            :class="{ on: digits.s2[i] }"
            :points="pts"
          />
        </g>
      </template>
    </svg>
  </time>
</template>

<style scoped>
.seg-clock-wrap {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  user-select: none;
}
.seg-clock-svg {
  width: 152px;
  height: 44px;
  display: block;
}
.seg-clock-svg.has-seconds {
  width: 186px;
  height: 36px;
}
.seg {
  fill: var(--sp-seg-off);
  transition: fill 180ms ease;
}
.seg.on {
  fill: var(--sp-seg-on);
}
.seg-colon {
  fill: var(--sp-seg-on);
  opacity: 0.85;
}
</style>
