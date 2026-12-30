// Classic script in a sandbox without same-origin privileges. No Tauri APIs,
// storage, network access, reservations, credentials, or arbitrary URLs.
(() => {
  const L = globalThis.Library3D;
  const app = document.getElementById('app');
  const rooms = Object.values(L.rooms);
  const address = (r) => {
    const [campus, floor, area] = r.area.split('/');
    return { floor: campus + floor + 'floor', area };
  };
  const roomOf = (q) =>
    rooms.find((r) => address(r).area === q.area && address(r).floor === q.floor);
  const metadata = rooms.map((r) => ({
    ...address(r),
    name: r.name,
    number: r.floor,
    seats: r.seats.map((s) => {
      const peers = L.relations(s);
      return {
        id: s.code,
        description: L.describe(s),
        alongside: peers.alongside.map((p) => p.code),
        opposite: peers.opposite?.code,
      };
    }),
  }));
  let port;
  const emit = (type, data = {}) => port?.postMessage({ type, ...data });
  const snapshots = new Map();
  L.pending = (s) => !snapshots.has(s.room);
  L.busy = (s) => !snapshots.get(s.room)?.has(s.code);
  L.icon = (name, cls = '') =>
    '<svg viewBox="0 0 24 24" class="glyph ' +
    cls +
    '" aria-hidden="true">' +
    (L.icons[name] || '') +
    '</svg>';
  function pick(action) {
    if (!action) return;
    const { kind, key } = action;
    if (kind === 'magnify') stage.zoom(2.4, action.x, action.y, true);
    if (kind === 'floor') emit('floor', { number: Number(key) });
    if (kind === 'area') emit('area', address(L.rooms[key]));
    if (kind === 'seat') {
      const s = L.bySeat.get(key);
      if (s) emit('seat', { ...address(L.rooms[s.room]), id: s.code });
    }
  }
  // Pending seats have no status glyphs. Skip the highlight until the
  // room has been rebuilt with the school's first availability snapshot.
  const effects = L.effects;
  L.effects = (model, state, k) =>
    effects(
      model,
      state.seat && L.pending(state.seat) ? { ...state, seat: null, mate: null } : state,
      k,
    );
  const stage = new L.Stage({
    notify: () => emit('no3d'),
    blur: () => emit('blur'),
    interrupt: () => {},
    pick,
  });
  const view = stage.view.bind(stage);
  stage.view = (st = stage.state, opts = {}) => {
    const pose = view(st, opts);
    if (st.mode === 'seat') {
      const u = L.rooms[st.room].unit;
      pose.k = Math.min(
        pose.k,
        Math.max(1.48, Math.min(stage.frame.w / 310, stage.frame.h / 205)) / u,
      );
    }
    return pose;
  };
  function update(room, free) {
    const old = snapshots.get(room.id);
    if (free && old?.size === free.length && free.every((id) => old.has(id))) return;
    if (!free && !old) return;
    if (free) snapshots.set(room.id, new Set(free));
    else snapshots.delete(room.id);
    const model = stage.roomModels[room.id];
    if (model) {
      model.group.traverse((m) => {
        if (m.isInstancedMesh) m.dispose();
      });
      delete stage.roomModels[room.id];
    }
  }
  function render(q) {
    const flat = q.view === '2d';
    const change = flat !== stage.flat;
    if (!flat) {
      try {
        stage.initGL();
      } catch {
        emit('no3d');
        return;
      }
    }
    if (change) {
      stage.cancel();
      stage.flat = flat;
      stage.w = 0;
      stage.history.clear();
    }
    stage.reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const room = roomOf(q);
    if (room) update(room, q.free);
    const seat = room?.seats.find((s) => s.code === q.id);
    const mate = room?.seats.find((s) => s.code === q.mate);
    const state = {
      floor: q.number,
      start: L.southGate,
      room: room?.id || null,
      seat,
      mate,
      mode: q.all ? 'stack' : seat && !q.whole ? 'seat' : room ? 'area' : 'floor',
    };
    const prev = stage.state;
    const keep =
      !change &&
      prev &&
      prev.mode === state.mode &&
      prev.room === state.room &&
      prev.floor === state.floor &&
      prev.seat === seat &&
      prev.mate === mate;
    app.dataset.view = q.view;
    app.dataset.room = state.room || '';
    app.dataset.mode = state.mode;
    stage.show(state, { immediate: change || keep, keep });
  }
  function rank(q) {
    const state = { start: L.southGate },
      partySize = q.size,
      saved = { mode: q.mode };
    /* mobile-ranking */
    const ids = [];
    for (const entry of q.entries) {
      const r = roomOf(entry);
      if (r) {
        update(r, entry.free);
        ids.push(r.id);
      }
    }
    const list = rank24(ids)
      .slice(0, 60)
      .map((item) => ({
        ...address(L.rooms[item.seats[0].room]),
        id: item.seats[0].code,
        mate: item.seats[1]?.code,
        detail: item.detail,
      }));
    emit('ranked', { seq: q.seq, list });
  }
  function command({ data: q }) {
    try {
      switch (q.type) {
        case 'show':
          render(q);
          break;
        case 'rank':
          rank(q);
          break;
        case 'clear':
          for (const r of rooms) update(r, null);
          break;
        case 'plus':
        case 'minus':
          stage.stop();
          stage.zoom(q.type === 'plus' ? 1.36 : 1 / 1.36, undefined, undefined, true);
          break;
        case 'reset':
          stage.stop();
          stage.reframe(false);
          break;
        case 'overhead':
          stage.reframe(stage.pose.pitch < 1.54);
          break;
      }
    } catch {
      emit('error');
    }
  }
  window.addEventListener('message', (ev) => {
    if (port || ev.source !== parent || ev.data !== 'seat-map-init' || !ev.ports[0]) return;
    port = ev.ports[0];
    port.onmessage = command;
    emit('ready', { rooms: metadata });
  });
  document.addEventListener('keydown', (ev) => {
    if (ev.key === 'Escape') emit('back');
  });
  new ResizeObserver(() => {
    if (stage.state && stage.space.clientWidth && stage.space.clientHeight) stage.refresh();
  }).observe(stage.space);
})();
