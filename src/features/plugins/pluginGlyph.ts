import {
  CalendarCheck,
  CalendarDays,
  Cat,
  Compass,
  FlaskConical,
  Library,
  Palette,
  Presentation,
  Route,
  Settings2,
  Terminal,
  Type,
  UserRound,
} from 'lucide-vue-next';
import type { Plugin } from '../../types';

/** Built-in glyph per page type; a plugin cannot ship its own icon file. */
export function pluginGlyph(plugin: Plugin) {
  switch (plugin.page.type) {
    case 'timetable':
      return CalendarDays;
    case 'campus':
      if (plugin.page.preset === 'reservations') return CalendarCheck;
      if (plugin.page.preset === 'profile') return UserRound;
      return Route;
    case 'homeTheme':
      return Palette;
    case 'pptCapture':
      return Presentation;
    case 'desktopPet':
      return Cat;
    case 'fontBeautify':
      return Type;
    case 'agentSettings':
      return Settings2;
    case 'library':
      return Library;
    case 'httpPanel':
      return Terminal;
    case 'teamWork':
      return FlaskConical;
    default:
      return Compass;
  }
}
