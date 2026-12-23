<script setup lang="ts">
import { computed, useId } from 'vue';
import { entryIcon } from '../../shared/icons';

export type SpatialAppIconKind =
  | 'brand'
  | 'timetable'
  | 'todo'
  | 'campus'
  | 'drive'
  | 'community'
  | 'reservations'
  | 'library'
  | 'workbench'
  | 'agent'
  | 'exam';

const props = withDefaults(
  defineProps<{
    kind: SpatialAppIconKind;
    /** Optional EntryIcon mapping key (e.g. `plugin.cn.xjtu.timetable`) for user custom overrides. */
    entryName?: string;
    size?: number;
  }>(),
  {
    entryName: '',
    size: 46,
  },
);

const uid = useId();
const customSrc = computed(() => (props.entryName ? entryIcon(props.entryName) : null));
const isPorcelain = computed(
  () => props.kind === 'todo' || props.kind === 'drive' || props.kind === 'reservations',
);
</script>

<template>
  <span
    class="sp-app-icon"
    :class="[`kind-${kind}`, { 'is-porcelain': isPorcelain, 'is-custom': !!customSrc }]"
    :style="{ width: `${size}px`, height: `${size}px` }"
    aria-hidden="true"
  >
    <img v-if="customSrc" :src="customSrc" alt="" class="sp-app-icon-img" />

    <!-- XJTU Launcher Brand Mark -->
    <svg v-else-if="kind === 'brand'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="6"
          y1="4"
          x2="42"
          y2="44"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#3b82f6" />
          <stop offset="55%" stop-color="#2563eb" />
          <stop offset="100%" stop-color="#1d4ed8" />
        </linearGradient>
        <linearGradient
          :id="`${uid}-gem`"
          x1="14"
          y1="12"
          x2="34"
          y2="36"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#ffffff" />
          <stop offset="100%" stop-color="#dbeafe" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <circle cx="24" cy="24" r="13.5" stroke="rgba(255,255,255,0.22)" stroke-width="1.8" />
      <path
        d="M24 11.5L27.6 20.4L36.5 24L27.6 27.6L24 36.5L20.4 27.6L11.5 24L20.4 20.4L24 11.5Z"
        :fill="`url(#${uid}-gem)`"
      />
      <circle cx="24" cy="24" r="3" fill="#2563eb" />
    </svg>

    <!-- Timetable: Luminous sapphire-azure squircle with sculpted frosted bento schedule blocks -->
    <svg v-else-if="kind === 'timetable'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="4"
          y1="2"
          x2="44"
          y2="46"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#4e94ff" />
          <stop offset="52%" stop-color="#2970f6" />
          <stop offset="100%" stop-color="#194ed8" />
        </linearGradient>
        <linearGradient
          :id="`${uid}-accent`"
          x1="27"
          y1="11"
          x2="38"
          y2="25"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#7dd3fc" />
          <stop offset="100%" stop-color="#38bdf8" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <!-- Subtle top glass sheen -->
      <ellipse cx="24" cy="4" rx="22" ry="12" fill="rgba(255,255,255,0.16)" />
      <!-- Top-left: primary 2-period class block (crisp solid white) -->
      <rect x="10" y="10.5" width="13.5" height="16.5" rx="4.5" fill="#ffffff" />
      <rect x="13" y="14.5" width="7.5" height="2.4" rx="1.2" fill="#3b82f6" opacity="0.45" />
      <rect x="13" y="19" width="5" height="2.2" rx="1.1" fill="#93c5fd" opacity="0.6" />
      <!-- Top-right: sky-cyan highlight block -->
      <rect x="26" y="10.5" width="12" height="10.5" rx="4" :fill="`url(#${uid}-accent)`" />
      <!-- Bottom-left: frosted glass slot -->
      <rect x="10" y="29.5" width="13.5" height="8" rx="3.8" fill="rgba(255,255,255,0.34)" />
      <!-- Bottom-right: afternoon solid white block -->
      <rect x="26" y="23.5" width="12" height="14" rx="4.5" fill="#ffffff" opacity="0.94" />
      <circle cx="32" cy="30.5" r="2.2" fill="#38bdf8" />
    </svg>

    <!-- Todo: Crisp porcelain squircle with sculpted two-layer sunset-coral checkmark ribbon -->
    <svg v-else-if="kind === 'todo'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-orb`"
          x1="10"
          y1="9"
          x2="39"
          y2="39"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#ff8566" />
          <stop offset="52%" stop-color="#fb5668" />
          <stop offset="100%" stop-color="#e1294b" />
        </linearGradient>
        <linearGradient
          :id="`${uid}-tail`"
          x1="12"
          y1="20"
          x2="26"
          y2="36"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#fda4af" />
          <stop offset="100%" stop-color="#fb7185" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" class="sp-svg-porcelain" />
      <!-- Soft warm halo behind emblem -->
      <circle cx="24" cy="25" r="14.5" fill="#fb5668" opacity="0.11" />
      <!-- Sculpted rounded coral orb + floating crisp dynamic check ribbon -->
      <circle cx="24" cy="24" r="13" :fill="`url(#${uid}-orb)`" />
      <!-- Secondary translucent petal accent inside orb -->
      <path
        d="M17 24.4L21.8 29.2"
        :stroke="`url(#${uid}-tail)`"
        stroke-width="4.4"
        stroke-linecap="round"
        opacity="0.55"
      />
      <!-- Crisp luminous white sweeping checkmark -->
      <path
        d="M17.2 24.2L21.9 28.9L31.4 18.8"
        stroke="#ffffff"
        stroke-width="3.6"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>

    <!-- Drive: Porcelain frosted tile with layered 3D luminous sky-blue folder -->
    <svg v-else-if="kind === 'drive'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-back`"
          x1="10"
          y1="12"
          x2="38"
          y2="34"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#60a5fa" />
          <stop offset="100%" stop-color="#3b82f6" />
        </linearGradient>
        <linearGradient
          :id="`${uid}-front`"
          x1="10"
          y1="18"
          x2="38"
          y2="38"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#38bdf8" />
          <stop offset="100%" stop-color="#2563eb" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" class="sp-svg-porcelain" />
      <path
        d="M10.5 16.5C10.5 14.015 12.515 12 15 12H20.8C22.02 12 23.18 12.56 23.94 13.52L25.2 15.1H33C35.485 15.1 37.5 17.115 37.5 19.6V31.5C37.5 33.985 35.485 36 33 36H15C12.515 36 10.5 33.985 10.5 31.5V16.5Z"
        :fill="`url(#${uid}-back)`"
      />
      <rect x="13" y="16.8" width="22" height="5" rx="2.5" fill="#ffffff" opacity="0.92" />
      <rect x="10.5" y="19.2" width="27" height="16.8" rx="5.5" :fill="`url(#${uid}-front)`" />
      <rect x="18" y="26.2" width="12" height="2.6" rx="1.3" fill="rgba(255,255,255,0.68)" />
    </svg>

    <!-- Community: Soft rose-berry tile with layered overlapping speech bubbles -->
    <svg v-else-if="kind === 'community'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="6"
          y1="4"
          x2="42"
          y2="46"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#fa7ea8" />
          <stop offset="100%" stop-color="#df437b" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <path
        d="M21 13.5C21 11.567 22.567 10 24.5 10H33.5C36.538 10 39 12.462 39 15.5V22.5C39 25.538 36.538 28 33.5 28H31.8L34 31.5L28.6 28H24.5C22.567 28 21 26.433 21 24.5V13.5Z"
        fill="rgba(255,255,255,0.34)"
      />
      <path
        d="M9.5 21.5C9.5 17.91 12.41 15 16 15H27.5C31.09 15 34 17.91 34 21.5V27.5C34 31.09 31.09 34 27.5 34H19.6L13.5 37.8L14.9 33.9C11.8 33.4 9.5 30.75 9.5 27.5V21.5Z"
        fill="#ffffff"
      />
      <circle cx="17.2" cy="24.6" r="1.9" fill="#ec568a" />
      <circle cx="22.1" cy="24.6" r="1.9" fill="#f38ab0" />
      <circle cx="27" cy="24.6" r="1.9" fill="#f9bfd4" />
    </svg>

    <!-- Reservations: Porcelain frosted tile with rich jade-mint pass emblem -->
    <svg
      v-else-if="kind === 'reservations'"
      viewBox="0 0 48 48"
      fill="none"
      class="sp-app-icon-svg"
    >
      <defs>
        <linearGradient
          :id="`${uid}-mint`"
          x1="11"
          y1="10"
          x2="38"
          y2="38"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#2dd4bf" />
          <stop offset="100%" stop-color="#0d9488" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" class="sp-svg-porcelain" />
      <rect x="11" y="13" width="26" height="24" rx="7" :fill="`url(#${uid}-mint)`" />
      <rect x="16" y="9.5" width="16" height="5.5" rx="2.75" fill="#5eead4" opacity="0.65" />
      <circle cx="24" cy="25" r="7.2" fill="rgba(255,255,255,0.22)" />
      <path
        d="M20.2 25.2L22.8 27.7L28 22.4"
        stroke="#ffffff"
        stroke-width="2.6"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>

    <!-- Library: Warm honey-amber studio tile with layered open book & ribbon -->
    <svg v-else-if="kind === 'library'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="6"
          y1="4"
          x2="42"
          y2="46"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#fbbf49" />
          <stop offset="100%" stop-color="#de7e12" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <path
        d="M10.5 16.2C10.5 14.3 12.1 12.9 14 13.1C18 13.5 21.2 14.9 23.3 17V34.6C21 32.8 17.6 31.8 13.3 31.5C11.7 31.4 10.5 30.1 10.5 28.5V16.2Z"
        fill="#ffffff"
      />
      <path
        d="M37.5 16.2C37.5 14.3 35.9 12.9 34 13.1C30 13.5 26.8 14.9 24.7 17V34.6C27 32.8 30.4 31.8 34.7 31.5C36.3 31.4 37.5 30.1 37.5 28.5V16.2Z"
        fill="rgba(255,255,255,0.82)"
      />
      <path d="M27.8 14.2H32.2V24L30 22.3L27.8 24V14.2Z" fill="#ef4444" />
    </svg>

    <!-- Workbench: Soft indigo-violet studio tile with layered bento blocks -->
    <svg v-else-if="kind === 'workbench'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="6"
          y1="4"
          x2="42"
          y2="46"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#8178f6" />
          <stop offset="100%" stop-color="#584bd8" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <rect x="11" y="11" width="12" height="15" rx="4" fill="#ffffff" />
      <rect x="25.5" y="11" width="11.5" height="9.5" rx="3.8" fill="rgba(255,255,255,0.52)" />
      <rect x="11" y="28.5" width="12" height="8.5" rx="3.5" fill="rgba(255,255,255,0.45)" />
      <rect x="25.5" y="23" width="11.5" height="14" rx="4" fill="#ffffff" />
    </svg>

    <!-- Exam: Soft amethyst-violet tile with scholarly badge -->
    <svg v-else-if="kind === 'exam'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="6"
          y1="4"
          x2="42"
          y2="46"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#9b82f8" />
          <stop offset="100%" stop-color="#6d4ce0" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <path d="M24 12L38.5 19.2L24 26.4L9.5 19.2L24 12Z" fill="#ffffff" />
      <path
        d="M15 23.2V30.4C15 32.8 19 35 24 35C29 35 33 32.8 33 30.4V23.2L24 27.7L15 23.2Z"
        fill="rgba(255,255,255,0.72)"
      />
      <rect x="35.6" y="20.5" width="2.4" height="9.5" rx="1.2" fill="#fde68a" />
      <circle cx="36.8" cy="31.2" r="2" fill="#fde68a" />
    </svg>

    <!-- Agent: Obsidian graphite tile with luminous multi-point aurora star -->
    <svg v-else-if="kind === 'agent'" viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="8"
          y1="4"
          x2="40"
          y2="46"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#2b3140" />
          <stop offset="100%" stop-color="#12151e" />
        </linearGradient>
        <linearGradient
          :id="`${uid}-star`"
          x1="14"
          y1="12"
          x2="34"
          y2="36"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#ffffff" />
          <stop offset="100%" stop-color="#93c5fd" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <circle cx="24" cy="24" r="14" fill="#60a5fa" opacity="0.14" />
      <path
        d="M23.5 11.5L26.5 20.5L35.5 23.5L26.5 26.5L23.5 35.5L20.5 26.5L11.5 23.5L20.5 20.5L23.5 11.5Z"
        :fill="`url(#${uid}-star)`"
      />
      <path
        d="M34 11.5L35.1 14.4L38 15.5L35.1 16.6L34 19.5L32.9 16.6L30 15.5L32.9 14.4L34 11.5Z"
        fill="#60a5fa"
      />
    </svg>

    <!-- Campus fallback: Refined cobalt compass tile -->
    <svg v-else viewBox="0 0 48 48" fill="none" class="sp-app-icon-svg">
      <defs>
        <linearGradient
          :id="`${uid}-bg`"
          x1="6"
          y1="4"
          x2="42"
          y2="46"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stop-color="#4f8ef7" />
          <stop offset="100%" stop-color="#1d5fd6" />
        </linearGradient>
      </defs>
      <rect width="48" height="48" rx="14" :fill="`url(#${uid}-bg)`" />
      <circle cx="24" cy="24" r="12.5" fill="rgba(255,255,255,0.22)" />
      <path d="M29.8 18.2L26.2 26.2L18.2 29.8L21.8 21.8L29.8 18.2Z" fill="#ffffff" />
      <circle cx="24" cy="24" r="2.1" fill="#2563eb" />
    </svg>
  </span>
</template>

<style scoped>
.sp-app-icon {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 29%;
  overflow: hidden;
  flex-shrink: 0;
  box-shadow:
    0 8px 18px -6px rgba(15, 23, 42, 0.22),
    0 2px 5px -1px rgba(15, 23, 42, 0.1),
    inset 0 1px 0.5px rgba(255, 255, 255, 0.38);
}
.sp-app-icon.is-porcelain {
  box-shadow:
    0 8px 18px -6px rgba(15, 23, 42, 0.14),
    0 2px 5px -1px rgba(15, 23, 42, 0.07),
    inset 0 0 0 1px rgba(15, 23, 42, 0.06);
}
.sp-app-icon-svg,
.sp-app-icon-img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.sp-svg-porcelain {
  fill: var(--sp-tile-porcelain, #ffffff);
}
</style>
