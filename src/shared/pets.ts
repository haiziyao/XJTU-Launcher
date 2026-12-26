import type { Course, NetworkCheck, PetState } from '../types';

// The six pets are homophones of 西安交大同学: 嘻嘻 安安 娇娇 彤彤 哒哒 雪雪.
export type PetId = 'xixi' | 'anan' | 'jiaojiao' | 'tongtong' | 'dada' | 'xuexue';

export interface PetOption {
  id: PetId;
  name: string;
}

export const PETS: PetOption[] = [
  { id: 'xixi', name: '嘻嘻' },
  { id: 'anan', name: '安安' },
  { id: 'jiaojiao', name: '娇娇' },
  { id: 'tongtong', name: '彤彤' },
  { id: 'dada', name: '哒哒' },
  { id: 'xuexue', name: '雪雪' },
];

export const DEFAULT_PET: PetId = 'xixi';

export function normalizePet(value: unknown): PetId {
  return PETS.some((pet) => pet.id === value) ? (value as PetId) : DEFAULT_PET;
}

export function petDisplayName(id: PetId): string {
  return PETS.find((pet) => pet.id === id)?.name ?? '嘻嘻';
}

export interface AmbientPetInput {
  hour: number;
  updateReady: boolean;
  todayCourses: Course[];
  lastNetworkTone: NetworkCheck['tone'] | null;
}

export interface AmbientPetResult {
  state: PetState;
  message: string;
}

function formatCourseSection(course: Course): string {
  return course.start === course.end ? `第${course.start}节` : `第${course.start}-${course.end}节`;
}

/**
 * Derive the pet's passive ambient state from real app signals only.
 * Never invents clock countdowns when the timetable has no period table.
 */
export function resolveAmbientPetState(input: AmbientPetInput): AmbientPetResult {
  if (input.updateReady) {
    return { state: 'update', message: '发现新版本可更新' };
  }
  if (input.hour >= 23 || input.hour < 6) {
    return { state: 'sleepy', message: '夜深了，打盹中' };
  }
  if (input.todayCourses.length > 0 && input.hour >= 7 && input.hour < 22) {
    const first = input.todayCourses[0];
    const message =
      input.todayCourses.length === 1
        ? `今日有课 · ${first.name}（${formatCourseSection(first)}）`
        : `今日 ${input.todayCourses.length} 节课 · ${first.name}等`;
    return { state: 'classSoon', message };
  }
  if (input.lastNetworkTone === 'vpn') {
    return { state: 'vpn', message: '已通过 WebVPN 连通' };
  }
  return { state: 'idle', message: '' };
}
