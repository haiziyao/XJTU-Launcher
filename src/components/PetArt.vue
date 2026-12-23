<script setup lang="ts">
import { computed, useId } from 'vue';
import type { PetId } from '../shared/pets';

const props = defineProps<{ variant: PetId }>();

interface PetPalette {
  hi: string;
  mid: string;
  lo: string;
  stroke: string;
  ink: string;
  blush: string;
  accent: string;
  accent2: string;
}

const PALETTES: Record<PetId, PetPalette> = {
  xixi: {
    hi: '#edfbf0',
    mid: '#c6eccf',
    lo: '#95d2a7',
    stroke: '#356c4a',
    ink: '#234231',
    blush: '#f69d9d',
    accent: '#4cb572',
    accent2: '#89d6a0',
  },
  anan: {
    hi: '#fff7e5',
    mid: '#f9deb0',
    lo: '#eab974',
    stroke: '#9b642c',
    ink: '#4c2f15',
    blush: '#f4998e',
    accent: '#f0a63a',
    accent2: '#ffd784',
  },
  jiaojiao: {
    hi: '#fff4f8',
    mid: '#fcd6e4',
    lo: '#f0acc5',
    stroke: '#ad4f72',
    ink: '#5b2239',
    blush: '#f584a8',
    accent: '#ec6b95',
    accent2: '#ffafc8',
  },
  tongtong: {
    hi: '#ffffff',
    mid: '#f6f2eb',
    lo: '#e4dacb',
    stroke: '#4d3e33',
    ink: '#2f2722',
    blush: '#f39d92',
    accent: '#58a35c',
    accent2: '#94cf7e',
  },
  dada: {
    hi: '#fffbe0',
    mid: '#fde48b',
    lo: '#f3c146',
    stroke: '#a87414',
    ink: '#573a0a',
    blush: '#f4977d',
    accent: '#f08a24',
    accent2: '#ffb84d',
  },
  xuexue: {
    hi: '#ffffff',
    mid: '#e2f2fb',
    lo: '#badcf1',
    stroke: '#3f728f',
    ink: '#24495d',
    blush: '#f49cad',
    accent: '#5aa0cb',
    accent2: '#8fc5e6',
  },
};

const BODY_PATH =
  'M32 17.5 C45.2 17.5 53.6 26.2 53.6 37.8 C53.6 48.2 44.8 53.8 32 53.8 C19.2 53.8 10.4 48.2 10.4 37.8 C10.4 26.2 18.8 17.5 32 17.5 Z';

// Unique per-instance gradient IDs avoid collisions when SettingsView mounts all six pets at once.
const uid = useId();
const bodyGradId = `pet-body-${uid}`;
const blushGradId = `pet-blush-${uid}`;

const palette = computed(() => PALETTES[props.variant]);
const closedEyeOffset = computed(() => (props.variant === 'xuexue' ? 0.8 : 0));
</script>

<template>
  <svg class="pet-art" :data-pet="variant" viewBox="2 2 60 58" aria-hidden="true">
    <defs>
      <radialGradient :id="bodyGradId" cx="38%" cy="28%" r="72%">
        <stop offset="0%" :stop-color="palette.hi" />
        <stop offset="56%" :stop-color="palette.mid" />
        <stop offset="100%" :stop-color="palette.lo" />
      </radialGradient>
      <radialGradient :id="blushGradId" cx="50%" cy="50%" r="50%">
        <stop offset="0%" :stop-color="palette.blush" stop-opacity="0.72" />
        <stop offset="100%" :stop-color="palette.blush" stop-opacity="0" />
      </radialGradient>
    </defs>

    <ellipse class="pet-shadow" cx="32" cy="56.6" rx="14" ry="2.9" />

    <g class="pet-body">
      <!-- Back silhouettes: sprout, ears, cowlick, snowflake. -->
      <g v-if="variant === 'xixi'" class="pet-sprout">
        <path
          d="M32 21.5 C31.8 15.5 33.4 11.4 36.6 8.8"
          fill="none"
          :stroke="palette.stroke"
          stroke-width="2"
          stroke-linecap="round"
        />
        <path
          d="M36.3 9.2 C41.6 5.2 47.4 6.6 48.2 11.2 C43.4 13.6 38.6 12.6 36.3 9.2 Z"
          :fill="palette.accent"
          :stroke="palette.stroke"
          stroke-width="1.2"
          stroke-linejoin="round"
        />
        <path
          d="M38.2 9.4 C41.4 8.2 44.2 8.7 45.6 10.2"
          fill="none"
          stroke="#c8f5d5"
          stroke-width="1"
          stroke-linecap="round"
          opacity="0.8"
        />
        <path
          d="M33 14.5 C28.6 10.6 24.4 11.4 23.6 15.1 C27.4 17.2 31.2 16.5 33 14.5 Z"
          :fill="palette.accent2"
          :stroke="palette.stroke"
          stroke-width="1.2"
          stroke-linejoin="round"
        />
      </g>

      <template v-else-if="variant === 'anan'">
        <path
          d="M18.2 26.5 C15.2 17.8 15.8 11.5 18.6 10.4 C21.5 9.3 26.8 13.2 29.8 18.5 Z"
          :fill="`url(#${bodyGradId})`"
          :stroke="palette.stroke"
          stroke-width="1.5"
          stroke-linejoin="round"
        />
        <path
          d="M45.8 26.5 C48.8 17.8 48.2 11.5 45.4 10.4 C42.5 9.3 37.2 13.2 34.2 18.5 Z"
          :fill="`url(#${bodyGradId})`"
          :stroke="palette.stroke"
          stroke-width="1.5"
          stroke-linejoin="round"
        />
        <path
          d="M19.8 22.8 C18.2 17.5 18.5 13.8 20.1 13.2 C21.8 12.7 25 15.3 26.8 18.5 Z"
          fill="#f5b3a6"
        />
        <path
          d="M44.2 22.8 C45.8 17.5 45.5 13.8 43.9 13.2 C42.2 12.7 39 15.3 37.2 18.5 Z"
          fill="#f5b3a6"
        />
      </template>

      <g v-else-if="variant === 'jiaojiao'">
        <path
          d="M23.5 22.5 C19.5 13.5 19.8 5.2 23.8 4.4 C27.8 3.6 29.8 11.5 29.2 21 Z"
          :fill="`url(#${bodyGradId})`"
          :stroke="palette.stroke"
          stroke-width="1.45"
          stroke-linejoin="round"
        />
        <path d="M24.2 19.2 C21.8 13 22 7.8 24.2 7.4 C26.4 7 27.4 12.4 27 18.5 Z" fill="#f7b2ca" />
        <path
          d="M35.2 21 C34.8 11.5 37.2 4.2 41.2 4.8 C45.4 5.5 46.2 12.4 42.4 20.6 Z"
          :fill="`url(#${bodyGradId})`"
          :stroke="palette.stroke"
          stroke-width="1.45"
          stroke-linejoin="round"
        />
        <path
          d="M37.4 18.5 C37.2 12.2 38.8 7.6 40.8 8 C42.8 8.4 43 13 40.8 18.4 Z"
          fill="#f7b2ca"
        />
        <path
          d="M41.5 17.2 L47.2 14.2 C48.2 15.8 48.2 18.8 47.2 20.2 Z"
          :fill="palette.accent"
          :stroke="palette.stroke"
          stroke-width="1"
          stroke-linejoin="round"
        />
        <path
          d="M41.5 17.2 L36.2 14.6 C35.4 16 35.4 18.6 36.2 20 Z"
          :fill="palette.accent"
          :stroke="palette.stroke"
          stroke-width="1"
          stroke-linejoin="round"
        />
        <circle
          cx="41.5"
          cy="17.2"
          r="2"
          fill="#ffe0ea"
          :stroke="palette.stroke"
          stroke-width="1"
        />
      </g>

      <template v-else-if="variant === 'tongtong'">
        <circle cx="18.2" cy="18.6" r="6.4" :fill="palette.ink" />
        <circle cx="17.2" cy="17.2" r="2.2" fill="#52463d" opacity="0.45" />
        <circle cx="45.8" cy="18.6" r="6.4" :fill="palette.ink" />
        <circle cx="44.8" cy="17.2" r="2.2" fill="#52463d" opacity="0.45" />
      </template>

      <path
        v-else-if="variant === 'dada'"
        d="M31.2 19.6 C29 13.4 26 11.4 27.6 9.8 C29.4 8 32 11.2 32.4 14.2 C33.4 9.6 36.8 8.4 37.8 10.6 C38.7 12.6 35.6 15.2 33.8 19.6 Z"
        :fill="`url(#${bodyGradId})`"
        :stroke="palette.stroke"
        stroke-width="1.4"
        stroke-linejoin="round"
      />

      <g v-else opacity="0.88" transform="translate(15, 13)">
        <path
          d="M0 -4 V4 M-3.5 -2 L3.5 2 M3.5 -2 L-3.5 2"
          :stroke="palette.accent"
          stroke-width="1.5"
          stroke-linecap="round"
        />
        <circle cx="0" cy="0" r="1.3" fill="#ffffff" :stroke="palette.accent" stroke-width="0.9" />
      </g>

      <!-- Plush mochi body + glossy top highlight. -->
      <path
        :d="BODY_PATH"
        :fill="`url(#${bodyGradId})`"
        :stroke="palette.stroke"
        stroke-width="1.55"
        stroke-linejoin="round"
      />
      <ellipse
        cx="26"
        cy="24.2"
        rx="7.5"
        ry="3.2"
        transform="rotate(-14 26 24.2)"
        fill="#ffffff"
        opacity="0.48"
      />

      <!-- Front details & accessories. -->
      <template v-if="variant === 'anan'">
        <path
          d="M27.6 19.2 V22.4 M32 18.4 V23.2 M36.4 19.2 V22.4"
          stroke="#c9853b"
          stroke-width="2"
          stroke-linecap="round"
          opacity="0.65"
        />
        <path
          d="M13 36.2 Q16.4 35.5 18.6 36.4 M13.4 39.6 Q16.6 39.4 18.6 39.8"
          :stroke="palette.stroke"
          stroke-width="1.25"
          stroke-linecap="round"
          opacity="0.55"
        />
        <path
          d="M51 36.2 Q47.6 35.5 45.4 36.4 M50.6 39.6 Q47.4 39.4 45.4 39.8"
          :stroke="palette.stroke"
          stroke-width="1.25"
          stroke-linecap="round"
          opacity="0.55"
        />
        <path
          d="M21 50.4 Q32 54.4 43 50.4"
          fill="none"
          stroke="#d95b4e"
          stroke-width="2.6"
          stroke-linecap="round"
        />
        <circle
          cx="32"
          cy="52.8"
          r="3"
          :fill="palette.accent"
          :stroke="palette.stroke"
          stroke-width="1.1"
        />
        <circle cx="31.1" cy="51.9" r="0.9" fill="#fff5cc" />
      </template>

      <template v-else-if="variant === 'tongtong'">
        <path
          d="M15.4 25.5 C9.2 21.6 8.4 15.2 12.6 13.4 C16.2 16.4 16.8 21.4 15.4 25.5 Z"
          :fill="palette.accent"
          stroke="#2f6632"
          stroke-width="1.15"
          stroke-linejoin="round"
        />
        <path
          d="M12.6 16.2 C13.8 18.8 14.5 21.5 14.8 24"
          fill="none"
          stroke="#bfe8be"
          stroke-width="0.9"
          stroke-linecap="round"
        />
      </template>

      <template v-else-if="variant === 'dada'">
        <path
          d="M12.2 36.5 C8.8 39.2 9.4 45.4 13.8 46.2 C14.6 43.2 14.2 39.4 12.2 36.5 Z"
          :fill="`url(#${bodyGradId})`"
          :stroke="palette.stroke"
          stroke-width="1.35"
          stroke-linejoin="round"
        />
        <path
          d="M51.8 36.5 C55.2 39.2 54.6 45.4 50.2 46.2 C49.4 43.2 49.8 39.4 51.8 36.5 Z"
          :fill="`url(#${bodyGradId})`"
          :stroke="palette.stroke"
          stroke-width="1.35"
          stroke-linejoin="round"
        />
      </template>

      <template v-else-if="variant === 'xuexue'">
        <path
          d="M13.6 44.6 C20.5 48.6 43.5 48.6 50.4 44.6 L49.6 50.2 C42.8 53.8 21.2 53.8 14.4 50.2 Z"
          :fill="palette.accent"
          :stroke="palette.stroke"
          stroke-width="1.25"
          stroke-linejoin="round"
        />
        <path
          d="M18 47.4 C24 49.4 40 49.4 46 47.4"
          fill="none"
          stroke="#cde8f8"
          stroke-width="1.2"
          stroke-linecap="round"
          opacity="0.7"
        />
        <path
          d="M39.5 49.2 L44.4 48.6 L45.6 56.6 L42.2 55.2 L39.8 57.6 Z"
          :fill="palette.accent2"
          :stroke="palette.stroke"
          stroke-width="1.2"
          stroke-linejoin="round"
        />
      </template>

      <!-- Soft radial rosy cheeks. -->
      <ellipse
        class="pet-blush"
        cx="18.2"
        cy="39.4"
        rx="4.4"
        ry="2.6"
        :fill="`url(#${blushGradId})`"
      />
      <ellipse
        class="pet-blush"
        cx="45.8"
        cy="39.4"
        rx="4.4"
        ry="2.6"
        :fill="`url(#${blushGradId})`"
      />

      <!-- Default faces. -->
      <template v-if="variant === 'tongtong'">
        <g class="pet-eyes-static">
          <ellipse
            cx="23.4"
            cy="34.2"
            rx="5.6"
            ry="6.4"
            transform="rotate(-14 23.4 34.2)"
            :fill="palette.ink"
          />
          <ellipse
            cx="40.6"
            cy="34.2"
            rx="5.6"
            ry="6.4"
            transform="rotate(14 40.6 34.2)"
            :fill="palette.ink"
          />
          <g class="pet-eyes">
            <circle cx="24.2" cy="33.8" r="2.2" fill="#ffffff" />
            <circle cx="39.8" cy="33.8" r="2.2" fill="#ffffff" />
            <circle cx="24.5" cy="34.1" r="1.25" :fill="palette.ink" />
            <circle cx="39.5" cy="34.1" r="1.25" :fill="palette.ink" />
            <circle cx="25.1" cy="33.1" r="0.65" fill="#ffffff" />
            <circle cx="40.1" cy="33.1" r="0.65" fill="#ffffff" />
          </g>
        </g>
        <ellipse cx="32" cy="39.2" rx="2.4" ry="1.6" :fill="palette.ink" />
        <ellipse cx="31.3" cy="38.7" rx="0.8" ry="0.45" fill="#ffffff" opacity="0.5" />
        <path
          class="pet-mouth"
          d="M29.2 42.4 Q30.6 44 32 42.2 Q33.4 44 34.8 42.4"
          fill="none"
          :stroke="palette.ink"
          stroke-width="1.65"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </template>

      <template v-else-if="variant === 'anan' || variant === 'xuexue'">
        <g class="pet-eyes">
          <path
            :d="`M20.4 ${34.8 + closedEyeOffset} Q24 ${31.6 + closedEyeOffset} 27.6 ${34.8 + closedEyeOffset}`"
            fill="none"
            :stroke="palette.ink"
            stroke-width="2.1"
            stroke-linecap="round"
          />
          <path
            :d="`M36.4 ${34.8 + closedEyeOffset} Q40 ${31.6 + closedEyeOffset} 43.6 ${34.8 + closedEyeOffset}`"
            fill="none"
            :stroke="palette.ink"
            stroke-width="2.1"
            stroke-linecap="round"
          />
        </g>
        <template v-if="variant === 'anan'">
          <path d="M30.6 37.8 Q32 37.4 33.4 37.8 L32 39.6 Z" fill="#e5867d" />
          <path
            class="pet-mouth"
            d="M28.8 41.4 Q30.4 43.2 32 41.2 Q33.6 43.2 35.2 41.4"
            fill="none"
            :stroke="palette.ink"
            stroke-width="1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </template>
        <path
          v-else
          class="pet-mouth"
          d="M29.2 40.4 Q32 43 34.8 40.4"
          fill="none"
          :stroke="palette.ink"
          stroke-width="1.75"
          stroke-linecap="round"
        />
      </template>

      <template v-else-if="variant === 'dada'">
        <g class="pet-eyes">
          <circle cx="23.6" cy="34.2" r="2.9" :fill="palette.ink" />
          <circle cx="40.4" cy="34.2" r="2.9" :fill="palette.ink" />
          <circle cx="24.6" cy="33.1" r="1.05" fill="#ffffff" />
          <circle cx="41.4" cy="33.1" r="1.05" fill="#ffffff" />
          <circle cx="22.8" cy="35.3" r="0.5" fill="#ffffff" opacity="0.7" />
          <circle cx="39.6" cy="35.3" r="0.5" fill="#ffffff" opacity="0.7" />
        </g>
        <path
          class="pet-mouth"
          d="M28.6 38.4 Q32 36.2 35.4 38.4 Q32 42.4 28.6 38.4 Z"
          :fill="palette.accent"
          :stroke="palette.stroke"
          stroke-width="1.15"
          stroke-linejoin="round"
        />
        <path
          class="pet-mouth"
          d="M29.8 38.5 Q32 39.6 34.2 38.5"
          fill="none"
          :stroke="palette.stroke"
          stroke-width="0.9"
          stroke-linecap="round"
          opacity="0.6"
        />
      </template>

      <template v-else>
        <g class="pet-eyes">
          <ellipse
            cx="23.8"
            cy="34.8"
            :rx="variant === 'jiaojiao' ? 2.5 : 2.9"
            :ry="variant === 'jiaojiao' ? 3.2 : 3"
            :fill="palette.ink"
          />
          <ellipse
            cx="40.2"
            cy="34.8"
            :rx="variant === 'jiaojiao' ? 2.5 : 2.9"
            :ry="variant === 'jiaojiao' ? 3.2 : 3"
            :fill="palette.ink"
          />
          <circle cx="24.8" cy="33.5" r="1.1" fill="#ffffff" />
          <circle cx="41.2" cy="33.5" r="1.1" fill="#ffffff" />
          <circle cx="23" cy="35.9" r="0.55" fill="#ffffff" opacity="0.75" />
          <circle cx="39.4" cy="35.9" r="0.55" fill="#ffffff" opacity="0.75" />
        </g>
        <path
          v-if="variant === 'xixi'"
          class="pet-mouth"
          d="M29.4 39.6 Q32 43.2 34.6 39.6 Z"
          fill="#e57878"
          :stroke="palette.ink"
          stroke-width="1.35"
          stroke-linejoin="round"
        />
        <path
          v-else
          class="pet-mouth"
          d="M29.2 40.6 Q30.6 42.3 32 40.5 Q33.4 42.3 34.8 40.6"
          fill="none"
          :stroke="palette.ink"
          stroke-width="1.65"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </template>

      <!-- Alternate expressions: warn (> <), sleepy (◡ ◡), happy (^ ^). -->
      <g class="pet-eyes-warn">
        <path
          d="M21 32.2 L26.4 35 L21 37.6"
          fill="none"
          :stroke="palette.ink"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <path
          d="M43 32.2 L37.6 35 L43 37.6"
          fill="none"
          :stroke="palette.ink"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </g>
      <path
        class="pet-mouth-warn"
        d="M28.8 41.6 Q30.4 40 32 41.6 Q33.6 43.2 35.2 41.6"
        fill="none"
        :stroke="palette.ink"
        stroke-width="1.65"
        stroke-linecap="round"
      />
      <path
        class="pet-sweat"
        d="M47.8 25.4 C47.8 25.4 51 29.4 51 31.4 C51 33.1 49.6 34.4 47.8 34.4 C46 34.4 44.6 33.1 44.6 31.4 C44.6 29.4 47.8 25.4 47.8 25.4 Z"
        fill="#60b5f7"
        stroke="#2563eb"
        stroke-width="1"
      />

      <g class="pet-eyes-sleep">
        <path
          d="M20.4 34.2 Q24 37.4 27.6 34.2"
          fill="none"
          :stroke="palette.ink"
          stroke-width="2"
          stroke-linecap="round"
        />
        <path
          d="M36.4 34.2 Q40 37.4 43.6 34.2"
          fill="none"
          :stroke="palette.ink"
          stroke-width="2"
          stroke-linecap="round"
        />
      </g>
      <ellipse
        class="pet-mouth-sleep"
        cx="32"
        cy="40.8"
        rx="1.8"
        ry="2.1"
        :fill="palette.ink"
        opacity="0.72"
      />

      <g class="pet-eyes-happy">
        <path
          d="M20.2 35.4 Q24 31.2 27.8 35.4"
          fill="none"
          :stroke="palette.ink"
          stroke-width="2.2"
          stroke-linecap="round"
        />
        <path
          d="M36.2 35.4 Q40 31.2 43.8 35.4"
          fill="none"
          :stroke="palette.ink"
          stroke-width="2.2"
          stroke-linecap="round"
        />
      </g>
    </g>

    <!-- Status micro-badges & ambient particles. -->
    <path
      class="pet-spark pet-spark-a"
      d="M51 9 L52.6 13.4 L57 15 L52.6 16.6 L51 21 L49.4 16.6 L45 15 L49.4 13.4 Z"
      :fill="palette.accent"
    />
    <path
      class="pet-spark pet-spark-b"
      d="M12 16 L13.1 18.9 L16 20 L13.1 21.1 L12 24 L10.9 21.1 L8 20 L10.9 18.9 Z"
      :fill="palette.accent"
    />

    <g class="pet-zzz" fill="#6366f1" font-weight="800">
      <text class="pet-z1" x="45.5" y="20" font-size="8.5">z</text>
      <text class="pet-z2" x="51.5" y="13.5" font-size="10.5">Z</text>
    </g>

    <g class="pet-hearts">
      <path
        class="pet-heart-1"
        d="M50 16.5 C50 14.3 52.8 13.5 53.8 15.3 C54.8 13.5 57.6 14.3 57.6 16.5 C57.6 19 53.8 21.6 53.8 21.6 C53.8 21.6 50 19 50 16.5 Z"
        fill="#f43f5e"
      />
      <path
        class="pet-heart-2"
        d="M8.5 18.5 C8.5 16.9 10.6 16.3 11.4 17.6 C12.2 16.3 14.3 16.9 14.3 18.5 C14.3 20.4 11.4 22.3 11.4 22.3 C11.4 22.3 8.5 20.4 8.5 18.5 Z"
        fill="#fb7185"
      />
    </g>

    <g class="pet-badge-vpn" transform="translate(49.5, 13)">
      <circle cx="0" cy="0" r="8" fill="#ffffff" stroke="#0ea5e9" stroke-width="1.35" />
      <path
        class="vpn-wave-2"
        d="M-4.2 -1.2 Q0 -4.8 4.2 -1.2"
        fill="none"
        stroke="#38bdf8"
        stroke-width="1.5"
        stroke-linecap="round"
      />
      <path
        class="vpn-wave-1"
        d="M-2.5 1.1 Q0 -1.3 2.5 1.1"
        fill="none"
        stroke="#0284c7"
        stroke-width="1.5"
        stroke-linecap="round"
      />
      <circle cx="0" cy="3.1" r="1.25" fill="#0284c7" />
    </g>

    <g class="pet-badge-class" transform="translate(50, 12.5)">
      <circle cx="0" cy="0" r="8" fill="#fffbeb" stroke="#f59e0b" stroke-width="1.35" />
      <path
        d="M0 -4.2 C-2.4 -4.2 -3.4 -2.2 -3.4 0.5 L-4.5 2.4 H4.5 L3.4 0.5 C3.4 -2.2 2.4 -4.2 0 -4.2 Z"
        fill="#f59e0b"
        stroke="#b45309"
        stroke-width="0.9"
        stroke-linejoin="round"
      />
      <circle cx="0" cy="3.5" r="1.2" fill="#b45309" />
    </g>

    <g class="pet-badge-update" transform="translate(50, 12.5)">
      <circle cx="0" cy="0" r="8" fill="#eff6ff" stroke="#1f6fe5" stroke-width="1.35" />
      <path
        d="M0 3.6 V-3.4 M-3 -0.5 L0 -3.5 L3 -0.5"
        fill="none"
        stroke="#1f6fe5"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </g>
  </svg>
</template>
