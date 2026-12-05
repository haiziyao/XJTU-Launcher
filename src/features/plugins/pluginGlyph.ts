import {
  CalendarCheck,
  CalendarDays,
  Cat,
  Compass,
  GraduationCap,
  HardDrive,
  Library,
  Palette,
  Presentation,
  Route,
  Settings2,
  ShieldCheck,
  Terminal,
  Type,
  UserRound,
  UsersRound,
} from 'lucide-vue-next';
import type { Tone } from '../../components/ui/IconTile.vue';
import type { Plugin } from '../../types';

/**
 * Glyph for a plugin. `icon` in the manifest is the single source of truth, so
 * the sidebar, 插件中心 and 主页 tiles cannot drift apart; an unknown name falls
 * back to the page type, then to a neutral Compass.
 */
const GLYPHS: Record<string, typeof Compass> = {
  calendar: CalendarDays,
  'calendar-check': CalendarCheck,
  route: Route,
  'graduation-cap': GraduationCap,
  'user-round': UserRound,
  palette: Palette,
  presentation: Presentation,
  cat: Cat,
  type: Type,
  'settings-2': Settings2,
  library: Library,
  'hard-drive': HardDrive,
  terminal: Terminal,
  'users-round': UsersRound,
  'shield-check': ShieldCheck,
};

const BY_PAGE: Record<string, typeof Compass> = {
  timetable: CalendarDays,
  campus: Route,
  homeTheme: Palette,
  pptCapture: Presentation,
  desktopPet: Cat,
  fontBeautify: Type,
  agentSettings: Settings2,
  library: Library,
  httpPanel: Terminal,
  teamWork: UsersRound,
  lmsDrive: HardDrive,
  admin: ShieldCheck,
};

export function pluginGlyph(plugin: Plugin) {
  return GLYPHS[plugin.icon] ?? BY_PAGE[plugin.page.type] ?? Compass;
}

/**
 * Tile colour groups plugins by what the user does with them, so a column of
 * tiles reads as categories instead of one blue block: study (blue), booking
 * and reference (teal), self and the pet (violet), appearance (orange),
 * tools (green/gray).
 */
const TONES: Record<string, Tone> = {
  'cn.xjtu.timetable': 'blue',
  'cn.xjtu.campus': 'blue',
  'cn.xjtu.campus-reservations': 'teal',
  'cn.xjtu.library': 'teal',
  'cn.xjtu.campus-profile': 'violet',
  'cn.xjtu.desktop-pet': 'violet',
  'cn.xjtu.home-theme': 'orange',
  'cn.xjtu.font-beautify': 'orange',
  'cn.xjtu.ppt-capture': 'green',
  'cn.xjtu.team-work': 'green',
  'cn.xjtu.lms-drive': 'blue',
  'cn.xjtu.agent-settings': 'gray',
  'cn.xjtu.http-panel': 'gray',
  'cn.xjtu.admin': 'gray',
};

export function pluginTone(plugin: Plugin): Tone {
  return TONES[plugin.id] ?? 'gray';
}
