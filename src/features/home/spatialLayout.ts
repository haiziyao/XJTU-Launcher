import {
  DEFAULT_SPATIAL_WIDGETS,
  type SpatialWidgetConfig,
  type SpatialWidgetId,
} from './useHomeLayout';

type Point = Pick<SpatialWidgetConfig, 'x' | 'y'>;
const original = new Map(DEFAULT_SPATIAL_WIDGETS.map((widget) => [widget.id, widget]));

/** All offsets are from the full board's centre, including while its editor is open. */
export function spatialPositions(
  width: number,
  height: number,
  calendarHeight: number,
  dockWidth: number,
  deadlineHeight: number,
): Record<SpatialWidgetId, Point> {
  const narrow = width <= 1000;
  const short = height <= 735;
  const middle = narrow ? -22 : 0;
  const right = narrow ? 160 : 186;
  const lower = narrow ? -184 : -214;
  const calendarY = short ? -152 : -136;
  // Reserve the 56px progress bar and a 16px bottom inset at intermediate heights.
  const progressY = short ? 244 : Math.min(308, height / 2 - 56 - 16);
  return {
    nav: { x: narrow ? -430 : -446, y: -270 },
    art: { x: middle - 156, y: short ? -304 : -332 },
    hero: { x: middle - 156, y: short ? -180 : -172 },
    dock: { x: middle - dockWidth / 2, y: short ? 38 : 98 },
    actions: { x: right, y: short ? -304 : -312 },
    clock: { x: right, y: short ? -256 : -258 },
    calendar: { x: right, y: calendarY },
    todayAgenda: { x: right, y: calendarY + (calendarHeight || (short ? 268 : 303)) + 12 },
    nextCourse: { x: narrow ? -430 : -468, y: short ? 108 : 122 },
    urgentDdl: {
      x: lower,
      y: short ? 108 : Math.min(172, progressY - (deadlineHeight || 120) - 12),
    },
    semesterBar: { x: lower, y: progressY },
    noticeOrb: { x: lower + 280, y: progressY + 5 },
  };
}

// Keep the v2 storage defaults stable. The app also persisted them for people who
// only changed their palette. Resizing must never write a projected position back.
export function placeSpatialWidget(
  widget: SpatialWidgetConfig,
  position: Point,
): SpatialWidgetConfig {
  const savedDefault = original.get(widget.id)!;
  return widget.x === savedDefault.x && widget.y === savedDefault.y
    ? { ...widget, ...position }
    : widget;
}
