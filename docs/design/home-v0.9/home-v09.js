/* ==========================================================================
   XJTU-Launcher v0.9.0 灵动白板工作坊
   - 动态高斯模糊柔光背景 <canvas>
   - 纯 SVG 7 段数码管实时电子钟
   - 15 个真实校园功能小组件：一键开关「要 / 不要」、白板自由拖拽、复制摆放方案
   ========================================================================== */
(function () {
  'use strict';

  /* ---------------- 1. Inline Icons ---------------- */
  const ICONS = {
    home: '<path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    route: '<circle cx="6" cy="19" r="3"/><path d="M9 19h8.5a3.5 3.5 0 0 0 0-7h-11a3.5 3.5 0 0 1 0-7H15"/><circle cx="18" cy="5" r="3"/>',
    calendarDays: '<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/><path d="M8 14h.01"/><path d="M12 14h.01"/><path d="M16 14h.01"/>',
    community: '<path d="M14 9a2 2 0 0 1-2 2H6l-4 4V4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2z"/><path d="M18 9h2a2 2 0 0 1 2 2v11l-4-4h-6a2 2 0 0 1-2-2v-1"/>',
    briefcase: '<path d="M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16"/><rect width="20" height="14" x="2" y="6" rx="2"/>',
    bookOpen: '<path d="M12 7v14"/><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"/>',
    hardDrive: '<line x1="22" x2="2" y1="12" y2="12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/><line x1="6" x2="6.01" y1="16" y2="16"/>',
    calendarCheck: '<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/><path d="m9 16 2 2 4-4"/>',
    library: '<path d="m16 6 4 14"/><path d="M12 6v14"/><path d="M8 8v12"/><path d="M4 4v16"/>',
    bot: '<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>',
    sparkles: '<path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/>',
    clock: '<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>',
    bell: '<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>',
    refresh: '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>',
    graduationCap: '<path d="M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z"/><path d="M22 10v6"/><path d="M6 12.5V16a6 3 0 0 0 12 0v-3.5"/>',
    clipboardList: '<rect width="8" height="4" x="8" y="2" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><path d="M12 11h4"/><path d="M12 16h4"/>',
    creditCard: '<rect width="20" height="14" x="2" y="5" rx="2"/><line x1="2" x2="22" y1="10" y2="10"/>',
    armchair: '<path d="M19 9V6a2 2 0 0 0-2-2H7a2 2 0 0 0-2 2v3"/><path d="M3 16a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-5a2 2 0 0 0-4 0v1.5a.5.5 0 0 1-.5.5h-9a.5.5 0 0 1-.5-.5V11a2 2 0 0 0-4 0z"/><path d="M5 18v2"/><path d="M19 18v2"/>',
    globe: '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>',
    sliders: '<line x1="4" x2="4" y1="21" y2="14"/><line x1="4" x2="4" y1="10" y2="3"/><line x1="12" x2="12" y1="21" y2="12"/><line x1="12" x2="12" y1="8" y2="3"/><line x1="20" x2="20" y1="21" y2="16"/><line x1="20" x2="20" y1="12" y2="3"/><line x1="2" x2="6" y1="14" y2="14"/><line x1="10" x2="14" y1="8" y2="8"/><line x1="18" x2="22" y1="16" y2="16"/>',
    image: '<rect width="18" height="18" x="3" y="3" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/>',
    user: '<circle cx="12" cy="8" r="5"/><path d="M20 21a8 8 0 0 0-16 0"/>',
    grid: '<rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/><rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/>',
    chevL: '<path d="m15 18-6-6 6-6"/>',
    chevR: '<path d="m9 18 6-6-6-6"/>',
  };

  function icon(name, size = 18, sw = 1.9) {
    return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name] || ICONS.sparkles}</svg>`;
  }

  /* ---------------- 2. Living Blurred Aura Canvas ---------------- */
  const AURA_PALETTES = {
    sky: ['#bbf7d0', '#bae6fd', '#fef3c7', '#e0e7ff'],
    mint: ['#86efac', '#99f6e4', '#fef08a', '#e0f2fe'],
    sakura: ['#fbcfe8', '#fde68a', '#e9d5ff', '#ffe4e6'],
    ginkgo: ['#fde68a', '#fed7aa', '#d9f99d', '#fef3c7'],
    dark: ['#1e3a8a', '#0f766e', '#312e81', '#1e293b'],
  };

  const auraOrbs = [
    { x: 0.14, y: 0.88, r: 0.38, vx: 0.00045, vy: -0.00032 },
    { x: 0.86, y: 0.86, r: 0.36, vx: -0.00038, vy: -0.00036 },
    { x: 0.62, y: 0.1, r: 0.28, vx: 0.00032, vy: 0.00038 },
    { x: 0.18, y: 0.14, r: 0.24, vx: -0.00028, vy: 0.0003 },
  ];

  function startAuraCanvas() {
    const canvas = document.getElementById('aura-canvas');
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    const reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    let cw = 0;
    let ch = 0;

    function resize() {
      cw = Math.max(320, Math.floor(window.innerWidth / 2));
      ch = Math.max(240, Math.floor(window.innerHeight / 2));
      canvas.width = cw;
      canvas.height = ch;
    }
    resize();
    window.addEventListener('resize', () => {
      resize();
      drawFrame(false);
    });

    function drawFrame(step) {
      const colors = AURA_PALETTES[state.palette] || AURA_PALETTES.sky;
      ctx.clearRect(0, 0, cw, ch);
      auraOrbs.forEach((o, i) => {
        if (step) {
          o.x += o.vx;
          o.y += o.vy;
          if (o.x < 0.06 || o.x > 0.94) o.vx *= -1;
          if (o.y < 0.06 || o.y > 0.94) o.vy *= -1;
        }
        const cx = o.x * cw;
        const cy = o.y * ch;
        const rad = o.r * Math.max(cw, ch);
        const grad = ctx.createRadialGradient(cx, cy, 0, cx, cy, rad);
        grad.addColorStop(0, colors[i % colors.length]);
        grad.addColorStop(1, 'transparent');
        ctx.globalAlpha = state.palette === 'dark' ? 0.52 : 0.62;
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.arc(cx, cy, rad, 0, Math.PI * 2);
        ctx.fill();
      });
    }

    drawFrame(false);
    window.__redrawAura = () => drawFrame(false);

    // Gentle living aura drift (~20fps); skip timer in headless ?clean=1 or reduced-motion
    if (!reduced && !state.clean) {
      setInterval(() => drawFrame(true), 50);
    }
  }

  /* ---------------- 3. True SVG 7-Segment Digital Clock ---------------- */
  const SEG_MAP = {
    0: [1, 1, 1, 1, 1, 1, 0],
    1: [0, 1, 1, 0, 0, 0, 0],
    2: [1, 1, 0, 1, 1, 0, 1],
    3: [1, 1, 1, 1, 0, 0, 1],
    4: [0, 1, 1, 0, 0, 1, 1],
    5: [1, 0, 1, 1, 0, 1, 1],
    6: [1, 0, 1, 1, 1, 1, 1],
    7: [1, 1, 1, 0, 0, 0, 0],
    8: [1, 1, 1, 1, 1, 1, 1],
    9: [1, 1, 1, 1, 0, 1, 1],
  };

  function segDigitSvg(digitChar, offsetX) {
    const bits = SEG_MAP[digitChar] || SEG_MAP[0];
    // Crisp beveled 7-segment coordinates inside 28x48 box
    const polys = [
      '4,2 24,2 20.5,5.5 7.5,5.5',           // a (top)
      '25,3.5 25,22.5 21.5,19.5 21.5,6.8',   // b (top-right)
      '25,25.5 25,44.5 21.5,41.2 21.5,28.5', // c (bottom-right)
      '4,46 24,46 20.5,42.5 7.5,42.5',       // d (bottom)
      '3,25.5 6.5,28.5 6.5,41.2 3,44.5',     // e (bottom-left)
      '3,3.5 6.5,6.8 6.5,19.5 3,22.5',       // f (top-left)
      '4.5,24 7.8,21.4 20.2,21.4 23.5,24 20.2,26.6 7.8,26.6', // g (middle)
    ];
    return `<g transform="translate(${offsetX}, 0)">
      ${polys.map((pts, i) => `<polygon class="seg ${bits[i] ? 'on' : ''}" points="${pts}"/>`).join('')}
    </g>`;
  }

  function renderSevenSegClock(hh, mm) {
    return `<svg class="seg-clock-svg" viewBox="0 0 156 48" aria-label="${hh}:${mm}">
      ${segDigitSvg(hh[0], 0)}
      ${segDigitSvg(hh[1], 36)}
      <circle class="seg-colon" cx="78" cy="15" r="2.7"/>
      <circle class="seg-colon" cx="78" cy="33" r="2.7"/>
      ${segDigitSvg(mm[0], 92)}
      ${segDigitSvg(mm[1], 128)}
    </svg>`;
  }

  /* ---------------- 4. Scenic & Minimalist Avatar SVGs ---------------- */
  function renderScenicSvg() {
    const isDark = state.palette === 'dark';
    const isSakura = state.palette === 'sakura';
    const isGinkgo = state.palette === 'ginkgo';
    const sky1 = isDark ? '#182442' : isSakura ? '#fce7f3' : isGinkgo ? '#fef3c7' : '#d8eeff';
    const sky2 = isDark ? '#27355d' : isSakura ? '#fff1f2' : isGinkgo ? '#fffbeb' : '#f0f7ff';
    const tower = isDark ? '#93c5fd' : isSakura ? '#db2777' : isGinkgo ? '#d97706' : '#2563eb';
    const foliage = isDark ? '#f472b6' : isGinkgo ? '#fbbf24' : '#f9a8d4';
    const hill1 = isDark ? '#1e2c4a' : isGinkgo ? '#fde68a' : '#cde4f7';
    const hill2 = isDark ? '#162038' : isGinkgo ? '#fcd34d' : '#b7d6f0';
    const cap = isDark ? '兴庆夜色 · 腾飞塔' : isGinkgo ? '彭康银杏 · 秋日暖阳' : '思源晴空 · 樱花道';

    return `<svg viewBox="0 0 320 140" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <defs>
        <linearGradient id="sc-sky" x1="0" y1="0" x2="0.3" y2="1">
          <stop offset="0%" stop-color="${sky1}"/>
          <stop offset="100%" stop-color="${sky2}"/>
        </linearGradient>
      </defs>
      <rect width="320" height="140" fill="url(#sc-sky)"/>
      <circle cx="244" cy="36" r="${isDark ? 14 : 22}" fill="${isDark ? '#fef08a' : '#ffffff'}" opacity="0.88"/>
      <path d="M0 108 Q84 82 166 100 T320 94 L320 140 L0 140 Z" fill="${hill1}" opacity="0.72"/>
      <path d="M0 118 Q106 98 206 112 T320 106 L320 140 L0 140 Z" fill="${hill2}" opacity="0.85"/>
      <g transform="translate(154, 34)">
        <path d="M6 0 L12 72 L0 72 Z" fill="${tower}" opacity="0.85"/>
        <path d="M-8 30 Q6 14 20 30 Q6 24 -8 30 Z" fill="${tower}" opacity="0.78"/>
        <circle cx="6" cy="4" r="3" fill="#fff7ed"/>
      </g>
      <circle cx="24" cy="24" r="22" fill="${foliage}" opacity="0.52"/>
      <circle cx="48" cy="18" r="15" fill="${foliage}" opacity="0.38"/>
      <circle cx="296" cy="22" r="20" fill="${foliage}" opacity="0.46"/>
      <ellipse cx="96" cy="62" rx="3" ry="1.7" transform="rotate(-22 96 62)" fill="${foliage}" opacity="0.82"/>
      <ellipse cx="218" cy="70" rx="2.8" ry="1.5" transform="rotate(18 218 70)" fill="${foliage}" opacity="0.76"/>
    </svg><span class="w-scenic-cap">${cap}</span>`;
  }

  function renderAvatarSvg() {
    return `<svg viewBox="0 0 100 100" aria-hidden="true">
      <defs>
        <linearGradient id="av-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stop-color="#dbeafe"/>
          <stop offset="100%" stop-color="#e0e7ff"/>
        </linearGradient>
      </defs>
      <rect width="100" height="100" fill="url(#av-g)"/>
      <path d="M18 100 C20 75 34 66 50 66 C66 66 80 75 82 100 Z" fill="#2563eb"/>
      <path d="M41 66 L50 75 L59 66" fill="#ffffff" opacity="0.9"/>
      <circle cx="50" cy="44" r="17" fill="#fde2cc"/>
      <path d="M32 42 C32 27 42 22 51 22 C62 22 68 29 68 42 C64 36 58 34 50 34 C42 34 36 36 32 42 Z" fill="#1e293b"/>
      <circle cx="44" cy="45" r="1.9" fill="#1e293b"/>
      <circle cx="56" cy="45" r="1.9" fill="#1e293b"/>
      <ellipse cx="39.5" cy="49" rx="2.5" ry="1.3" fill="#fca5a5" opacity="0.65"/>
      <ellipse cx="60.5" cy="49" rx="2.5" ry="1.3" fill="#fca5a5" opacity="0.65"/>
      <path d="M46.5 51.5 Q50 54.5 53.5 51.5" fill="none" stroke="#9a5b48" stroke-width="1.6" stroke-linecap="round"/>
    </svg>`;
  }

  /* ---------------- 5. Mock Data (Mirrors Repo Real Data) ---------------- */
  const pad2 = (n) => String(n).padStart(2, '0');
  const dateKeyOf = (d) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
  const shiftDate = (base, delta) => new Date(base.getFullYear(), base.getMonth(), base.getDate() + delta);

  const MOCK_COURSES = [
    { name: '操作系统原理', location: '中二-1201', day: 1, start: 1, end: 2, clock: '08:00' },
    { name: '概率论与数理统计', location: '主楼 B-204', day: 1, start: 5, end: 6, clock: '14:00' },
    { name: '计算机网络', location: '东一东-203', day: 2, start: 3, end: 4, clock: '10:10' },
    { name: '数据库系统实验', location: '软件楼 305', day: 2, start: 7, end: 8, clock: '16:10' },
    { name: '编译原理', location: '中三-1305', day: 3, start: 1, end: 2, clock: '08:00' },
    { name: '操作系统原理', location: '中二-1201', day: 4, start: 1, end: 2, clock: '08:00' },
    { name: '计算机网络', location: '东一东-203', day: 4, start: 5, end: 6, clock: '14:00' },
    { name: '软件工程实践', location: '教二西-201', day: 4, start: 9, end: 10, clock: '19:10' },
    { name: '编译原理', location: '中三-1305', day: 5, start: 3, end: 4, clock: '10:10' },
    { name: '体育（羽毛球）', location: '文体中心', day: 5, start: 7, end: 8, clock: '16:10' },
  ];

  function coursesForDay(d) {
    const wd = d.getDay() || 7;
    return MOCK_COURSES.filter((c) => c.day === wd).sort((a, b) => a.start - b.start);
  }

  function buildTodos(today) {
    return [
      { id: 1, course: '计算机网络', title: '实验四：TCP 拥塞控制报告', dateKey: dateKeyOf(shiftDate(today, -1)), time: '已逾期', state: 'overdue' },
      { id: 2, course: '操作系统原理', title: 'Lab 3：虚拟内存页表', dateKey: dateKeyOf(today), time: '今天 23:59', countdown: '还剩 7 小时', state: 'todo' },
      { id: 3, course: '编译原理', title: '语法分析器 LR(1) 作业', dateKey: dateKeyOf(shiftDate(today, 2)), time: '22:00', countdown: '还剩 2 天', state: 'todo' },
    ];
  }

  function buildExams(today) {
    return [
      { course: '操作系统原理', dateKey: dateKeyOf(shiftDate(today, 8)), time: '09:00', location: '主楼 B-204 · 18座', countdown: '8 天后' },
      { course: '计算机网络', dateKey: dateKeyOf(shiftDate(today, 12)), time: '14:30', location: '中二-1201 · 32座', countdown: '12 天后' },
    ];
  }

  /* ---------------- 6. 15 Modular Widgets Catalog (Default Positions) ---------------- */
  const DEFAULT_WIDGETS = [
    { id: 'nav', name: '悬浮导航卡', desc: '主页 / 畅行校园 / 课表 / 社区 / 工作台', icon: 'home', color: '#2563eb', on: true, x: -436, y: -252, stagger: 0 },
    { id: 'scenic', name: '校园氛围画框', desc: '思源晴空 / 腾飞塔明信片（可换自定义图）', icon: 'image', color: '#ec4899', on: true, x: -155, y: -332, stagger: 0 },
    { id: 'hero', name: '头像与问候主角', desc: '居中头像 + 随时段变化问候语', icon: 'user', color: '#3b82f6', on: true, x: -155, y: -168, stagger: 20 },
    { id: 'dock', name: '悬空彩色功能排', desc: 'B站/小红书风快捷图标（课程/思源/网盘…）', icon: 'grid', color: '#e11d48', on: true, x: -156, y: 74, stagger: 40 },
    { id: 'agentBtn', name: '问 Agent 胶囊', desc: '一键唤起校园 Agent 助手', icon: 'sparkles', color: '#26b5a0', on: true, x: 188, y: -268, stagger: 10 },
    { id: 'clock', name: '数码管电子钟', desc: 'SVG 7段数码管凹面表盘', icon: 'clock', color: '#334155', on: true, x: 188, y: -214, stagger: 25 },
    { id: 'calendar', name: '极简待办月历', desc: '微点/角标/底纹标注，点某天轻弹明细', icon: 'calendarDays', color: '#0ea5e9', on: true, x: 188, y: -92, stagger: 45 },
    { id: 'nextCourse', name: '下一节课小卡', desc: '仅展示即将开始的 1 节课', icon: 'calendarCheck', color: '#2563eb', on: true, x: -464, y: 100, stagger: 55 },
    { id: 'urgentDdl', name: '最近待办小卡', desc: '思源学堂最紧急的 1 项作业 DDL', icon: 'clipboardList', color: '#ea580c', on: true, x: -206, y: 158, stagger: 65 },
    { id: 'semesterBar', name: '学期进度条', desc: '第 14 周进度 + 距期末考倒计时', icon: 'graduationCap', color: '#0d9488', on: true, x: 120, y: 198, stagger: 75 },
    { id: 'noticeOrb', name: '教务通知浮球', desc: '教务处最新通知角标球', icon: 'bell', color: '#ef4444', on: true, x: 120, y: 266, stagger: 85 },
    // Extra optional widgets (OFF by default — user can toggle ON to try!)
    { id: 'campusLinks', name: '校内网页速达条', desc: '一网通办 / 教务 / 思源学堂 / 图书馆', icon: 'globe', color: '#6366f1', on: false, x: -158, y: 298, stagger: 0 },
    { id: 'examCard', name: '考试倒计时卡', desc: '最近一场考试时间与考场座位', icon: 'graduationCap', color: '#7c3aed', on: false, x: -464, y: 218, stagger: 0 },
    { id: 'campusCard', name: '校园卡余额卡', desc: '一卡通余额速览（需校园网直连）', icon: 'creditCard', color: '#059669', on: false, x: 408, y: 198, stagger: 0 },
    { id: 'librarySeat', name: '图书馆余座卡', desc: '钱学森图书馆 / 涵英楼实时空位', icon: 'armchair', color: '#d97706', on: false, x: -436, y: -368, stagger: 0 },
  ];

  const STORAGE_KEY = 'xjtu_home_v09_studio_v1';
  const params = new URLSearchParams(window.location.search);
  const now0 = new Date();

  function loadSaved() {
    if (params.get('clean') === '1' || params.get('reset') === '1') return null;
    try {
      return JSON.parse(localStorage.getItem(STORAGE_KEY) || 'null');
    } catch {
      return null;
    }
  }

  const saved = loadSaved();
  const state = {
    palette: params.get('palette') || (params.get('theme') === 'dark' ? 'dark' : saved?.palette) || 'sky',
    markStyle: params.get('mark') || saved?.markStyle || 'dots',
    studioOpen: params.get('studio') === '1',
    clean: params.get('clean') === '1',
    activeNav: 'home',
    viewYear: now0.getFullYear(),
    viewMonth: now0.getMonth() + 1,
    popoverDateKey: params.get('popover') === 'today' ? dateKeyOf(now0) : null,
    widgets: DEFAULT_WIDGETS.map((def) => {
      const s = saved?.widgets?.[def.id];
      return s ? { ...def, on: s.on, x: s.x, y: s.y } : { ...def };
    }),
  };

  function persistState() {
    if (state.clean) return;
    const widgetsMap = {};
    state.widgets.forEach((w) => {
      widgetsMap[w.id] = { on: w.on, x: Math.round(w.x), y: Math.round(w.y) };
    });
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({
        palette: state.palette,
        markStyle: state.markStyle,
        widgets: widgetsMap,
      }));
    } catch {}
  }

  let toastTimer = null;
  function showToast(msg) {
    const el = document.getElementById('wb-toast');
    el.textContent = msg;
    el.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove('show'), 2100);
  }

  /* ---------------- 7. Widget Content Builders ---------------- */
  function greetingText(hour) {
    if (hour < 5) return ['夜深了', '早点休息，明天见！'];
    if (hour < 11) return ['早上好', '祝你今天状态拉满！'];
    if (hour < 13) return ['中午好', '记得好好吃顿午饭！'];
    if (hour < 18) return ['下午好', '很高兴又见到你！'];
    return ['晚上好', '辛苦啦，慢慢收个尾！'];
  }

  function renderWidgetInner(w, ctx) {
    const { now, todayCourses, todos, exams } = ctx;
    switch (w.id) {
      case 'nav': {
        const items = [
          { id: 'home', label: '主页概览', icon: 'home' },
          { id: 'campus', label: '畅行校园', icon: 'route' },
          { id: 'timetable', label: '课程表', icon: 'calendarDays' },
          { id: 'community', label: '社区广场', icon: 'community' },
          { id: 'workbench', label: '工作台', icon: 'briefcase' },
        ];
        const activeIdx = Math.max(0, items.findIndex((it) => it.id === state.activeNav));
        return `<nav class="glass-card w-nav" aria-label="主导航">
          <div class="w-nav-head">
            <span class="w-nav-mark">X</span>
            <span class="w-nav-title">XJTU Launcher</span>
            <span class="w-nav-tag">v0.9</span>
          </div>
          <div class="w-nav-kicker">Campus</div>
          <div class="w-nav-list">
            <span class="w-nav-pill" id="w-nav-pill" style="transform:translateY(${activeIdx * 44}px)" aria-hidden="true"></span>
            ${items.map((it, idx) => `<button type="button" class="w-nav-btn ${state.activeNav === it.id ? 'active' : ''}" data-nav="${it.id}" data-nav-idx="${idx}" data-title="${it.label}">${icon(it.icon, 17, 1.9)}<span>${it.label}</span></button>`).join('')}
          </div>
        </nav>`;
      }

      case 'scenic':
        return `<div class="glass-card w-scenic"><div class="w-scenic-inner">${renderScenicSvg()}</div></div>`;

      case 'hero': {
        const h = params.get('time') === 'afternoon' ? 16 : now.getHours();
        const [l1, l3] = greetingText(h);
        return `<div class="glass-card w-hero">
          <button type="button" class="w-hero-avatar" data-toast="打开个人资料" aria-label="用户头像">${renderAvatarSvg()}</button>
          <div class="w-hero-l1">${l1}</div>
          <div class="w-hero-l2">你好，<span class="w-hero-name">林知夏</span></div>
          <div class="w-hero-l3">${l3}</div>
        </div>`;
      }

      case 'dock': {
        const apps = [
          { label: '课程表', icon: 'calendarDays', tone: 't-blue', badge: todayCourses.length, bCls: 'blue' },
          { label: '思源学堂', icon: 'bookOpen', tone: 't-coral', badge: todos.length, bCls: '' },
          { label: '思源网盘', icon: 'hardDrive', tone: 't-pink' },
          { label: '预约中心', icon: 'calendarCheck', tone: 't-teal' },
          { label: '资料库', icon: 'library', tone: 't-amber' },
          { label: 'Agent', icon: 'bot', tone: 't-ink' },
        ];
        return `<div class="w-dock" role="navigation" aria-label="快捷功能">
          ${apps.map((a) => `<button type="button" class="dock-btn ${a.tone}" data-toast="前往 → ${a.label}" aria-label="${a.label}">
            ${icon(a.icon, 20, 1.9)}
            ${a.badge ? `<span class="dock-badge ${a.bCls}">${a.badge}</span>` : ''}
            <span class="dock-tip">${a.label}${a.badge ? ` · ${a.badge}` : ''}</span>
          </button>`).join('')}
        </div>`;
      }

      case 'agentBtn':
        return `<div class="w-agent-row">
          <button type="button" class="w-brand-btn" data-toast="唤起校园 Agent 助手">${icon('sparkles', 15, 2)}<span>问 Agent</span></button>
        </div>`;

      case 'clock': {
        const fixed = params.get('time') === 'afternoon';
        const hh = pad2(fixed ? 16 : now.getHours());
        const mm = pad2(fixed ? 26 : now.getMinutes());
        return `<div class="glass-card w-clock"><div class="w-clock-screen" id="clock-screen-slot">${renderSevenSegClock(hh, mm)}</div></div>`;
      }

      case 'calendar':
        return renderCalendarHtml(now, todos, exams);

      case 'nextCourse': {
        const next = todayCourses[1] || todayCourses[0];
        return `<div class="glass-card compact-radius w-mini">
          <div class="w-mini-kicker">下一节课</div>
          <button type="button" class="w-mini-row" data-toast="打开课程表 → ${next ? next.name : '今日无课'}">
            <span class="w-mini-icon" style="background:linear-gradient(145deg,#3b82f6,#1d4ed8)">${icon('calendarDays', 19, 1.9)}</span>
            <span class="w-mini-copy">
              <div class="w-mini-title">${next ? next.name : '今日无课'}</div>
              <div class="w-mini-sub">${next ? `${next.location} · 第 ${next.start}–${next.end} 节` : '自由安排今天的时间'}</div>
              ${next ? `<div class="w-mini-meta">今天 ${next.clock}</div>` : ''}
            </span>
          </button>
        </div>`;
      }

      case 'urgentDdl': {
        const item = todos.find((t) => t.state === 'todo') || todos[0];
        return `<div class="glass-card compact-radius w-mini" style="width:236px">
          <div class="w-mini-kicker">最近待办</div>
          <button type="button" class="w-mini-row" data-toast="前往畅行校园 → 待办">
            <span class="w-mini-icon" style="background:linear-gradient(145deg,#fb923c,#ea580c)">${icon('clipboardList', 19, 1.9)}</span>
            <span class="w-mini-copy">
              <div class="w-mini-title">${item.title}</div>
              <div class="w-mini-sub">${item.course} · ${item.time}</div>
              <div class="w-mini-meta urgent">${item.countdown || '已逾期'}</div>
            </span>
          </button>
        </div>`;
      }

      case 'semesterBar':
        return `<div class="glass-card pill-radius w-strip">
          <span class="w-strip-icon">${icon('graduationCap', 18, 1.9)}</span>
          <div class="w-strip-mid">
            <div class="w-strip-label">第 14 周 · 距期末考试 8 天</div>
            <div class="w-strip-track"><div class="w-strip-fill" style="width:78%"></div></div>
          </div>
          <button type="button" class="w-strip-btn" data-toast="已刷新学期日程" aria-label="刷新">${icon('refresh', 15, 2)}</button>
        </div>`;

      case 'noticeOrb':
        return `<button type="button" class="glass-card w-orb" data-orb-click data-toast="教务处通知：期末考试考务安排与缓考申请通知" aria-label="教务处通知">
          ${icon('bell', 18, 1.9)}<span class="w-orb-badge">4</span>
        </button>`;

      case 'campusLinks':
        return `<div class="glass-card pill-radius w-links-bar">
          ${['一网通办', '教务系统', '思源学堂', '图书馆'].map((t) => `<button type="button" class="w-link-chip" data-toast="外部打开 → ${t}">${t}</button>`).join('')}
        </div>`;

      case 'examCard': {
        const ex = exams[0];
        return `<div class="glass-card compact-radius w-mini">
          <div class="w-mini-kicker">最近考试</div>
          <button type="button" class="w-mini-row" data-toast="打开畅行校园 → 考试安排">
            <span class="w-mini-icon" style="background:linear-gradient(145deg,#a78bfa,#7c3aed)">${icon('graduationCap', 19, 1.9)}</span>
            <span class="w-mini-copy">
              <div class="w-mini-title">${ex.course}</div>
              <div class="w-mini-sub">${ex.location}</div>
              <div class="w-mini-meta">${ex.countdown} · ${ex.time}</div>
            </span>
          </button>
        </div>`;
      }

      case 'campusCard':
        return `<div class="glass-card compact-radius w-mini">
          <div class="w-mini-kicker">校园卡余额</div>
          <button type="button" class="w-mini-row" data-toast="打开个人画像 → 校园卡">
            <span class="w-mini-icon" style="background:linear-gradient(145deg,#34d399,#059669)">${icon('creditCard', 19, 1.9)}</span>
            <span class="w-mini-copy">
              <div class="w-mini-title">¥ 86.40</div>
              <div class="w-mini-sub">昨日消费 ¥ 24.50</div>
              <div class="w-mini-meta">兴庆校园网直连</div>
            </span>
          </button>
        </div>`;

      case 'librarySeat':
        return `<div class="glass-card compact-radius w-mini">
          <div class="w-mini-kicker">图书馆余座</div>
          <button type="button" class="w-mini-row" data-toast="打开预约中心 → 图书馆">
            <span class="w-mini-icon" style="background:linear-gradient(145deg,#fbbf24,#d97706)">${icon('armchair', 19, 1.9)}</span>
            <span class="w-mini-copy">
              <div class="w-mini-title">钱学森馆 326 空座</div>
              <div class="w-mini-sub">二层北阅览室较宽松</div>
              <div class="w-mini-meta">实时余座</div>
            </span>
          </button>
        </div>`;

      default:
        return '';
    }
  }

  function renderCalendarHtml(now, todos, exams) {
    const todayKey = dateKeyOf(now);
    const todayWdMon = (now.getDay() + 6) % 7;
    const wdShort = ['一', '二', '三', '四', '五', '六', '日'];
    const wdFull = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];
    const isCur = state.viewYear === now.getFullYear() && state.viewMonth === now.getMonth() + 1;
    const title = isCur
      ? `${now.getFullYear()}/${pad2(now.getMonth() + 1)}/${pad2(now.getDate())} ${wdFull[now.getDay()]}`
      : `${state.viewYear}/${pad2(state.viewMonth)}`;

    const todosMap = new Map();
    todos.forEach((t) => { const a = todosMap.get(t.dateKey) || []; a.push(t); todosMap.set(t.dateKey, a); });
    const examsMap = new Map();
    exams.forEach((e) => { const a = examsMap.get(e.dateKey) || []; a.push(e); examsMap.set(e.dateKey, a); });

    const first = new Date(state.viewYear, state.viewMonth - 1, 1);
    const lead = (first.getDay() + 6) % 7;
    const days = new Date(state.viewYear, state.viewMonth, 0).getDate();

    const cells = [];
    for (let i = 0; i < lead; i++) cells.push('<span class="w-day blank"></span>');

    let popData = null;
    for (let day = 1; day <= days; day++) {
      const d = new Date(state.viewYear, state.viewMonth - 1, day);
      const key = dateKeyOf(d);
      const isToday = key === todayKey;
      const isSel = key === state.popoverDateKey;
      const cs = coursesForDay(d);
      const ts = todosMap.get(key) || [];
      const es = examsMap.get(key) || [];
      const hasOverdue = ts.some((t) => t.state === 'overdue');
      const total = cs.length + ts.length + es.length;
      if (isSel) popData = { d, isToday, cs, ts, es };

      const cls = ['w-day'];
      if (isToday) cls.push('today');
      if (isSel) cls.push('selected');
      if (state.markStyle === 'tint' && total > 0) {
        cls.push(hasOverdue ? 'tint-overdue' : (ts.length || es.length) ? 'tint-todo' : 'tint-course');
      }

      let mark = '';
      if (state.markStyle === 'dots') {
        const ds = [];
        if (cs.length) ds.push('<i class="w-dot course"></i>');
        if (hasOverdue) ds.push('<i class="w-dot overdue"></i>');
        else if (ts.length) ds.push('<i class="w-dot todo"></i>');
        if (es.length) ds.push('<i class="w-dot exam"></i>');
        mark = `<span class="w-dots">${ds.join('')}</span>`;
      } else if (state.markStyle === 'count' && total > 0) {
        const cCls = hasOverdue ? 'overdue' : (ts.length || es.length) ? 'todo' : '';
        mark = `<span class="w-cnt ${cCls}">${total > 9 ? '9+' : total}</span>`;
      }
      cells.push(`<button type="button" class="${cls.join(' ')}" data-pick-day="${key}">${day}${mark}</button>`);
    }

    let popHtml = '';
    if (popData) {
      const rows = [
        ...popData.ts.map((t) => `<button type="button" class="cal-pop-row" data-toast="打开待办 → ${t.title}"><i class="cal-pop-dot" style="background:${t.state === 'overdue' ? 'var(--dot-overdue)' : 'var(--dot-todo)'}"></i><span class="cal-pop-name">${t.title}</span><span class="cal-pop-time">${t.time}</span></button>`),
        ...popData.es.map((e) => `<button type="button" class="cal-pop-row" data-toast="查看考试 → ${e.course}"><i class="cal-pop-dot" style="background:var(--dot-exam)"></i><span class="cal-pop-name">${e.course}（考试）</span><span class="cal-pop-time">${e.time}</span></button>`),
        ...popData.cs.map((c) => `<button type="button" class="cal-pop-row" data-toast="查看课程 → ${c.name}"><i class="cal-pop-dot" style="background:var(--dot-course)"></i><span class="cal-pop-name">${c.name}</span><span class="cal-pop-time">${c.start}–${c.end}节</span></button>`),
      ];
      popHtml = `<div class="cal-pop">
        <div class="cal-pop-head">
          <span>${popData.d.getMonth() + 1}月${popData.d.getDate()}日 ${popData.isToday ? '· 今天' : wdFull[popData.d.getDay()]}</span>
          <button type="button" class="cal-pop-close" data-close-pop>×</button>
        </div>
        <div class="cal-pop-list">${rows.length ? rows.join('') : '<div style="padding:8px 0;text-align:center;color:var(--ink-3);font-size:12px">这一天没有排课和截止项</div>'}</div>
      </div>`;
    }

    return `<div class="glass-card w-cal">
      <div class="w-cal-head">
        <span class="w-cal-title">${title}</span>
        <div class="w-cal-nav">
          <button type="button" data-cal-step="-1" aria-label="上月">${icon('chevL', 13, 2)}</button>
          <button type="button" data-cal-step="0">今</button>
          <button type="button" data-cal-step="1" aria-label="下月">${icon('chevR', 13, 2)}</button>
        </div>
      </div>
      <div class="w-cal-wds">${wdShort.map((w, i) => `<span class="w-cal-wd ${isCur && i === todayWdMon ? 'today' : ''}">${w}</span>`).join('')}</div>
      <div class="w-cal-grid">${cells.join('')}</div>
      ${popHtml}
    </div>`;
  }

  /* ---------------- 8. Persistent Keyed Stage Rendering (Zero Global Jitter!) ---------------- */
  const widgetNodes = new Map();

  function buildCtx() {
    const now = new Date();
    return {
      now,
      todayCourses: coursesForDay(now),
      todos: buildTodos(now),
      exams: buildExams(now),
    };
  }

  function createWidgetNode(w, ctx, animateEntrance) {
    const el = document.createElement('div');
    el.className = `wb-widget${animateEntrance ? ' is-entering' : ''}`;
    el.dataset.widgetId = w.id;
    el.style.setProperty('--wx', `${w.x}px`);
    el.style.setProperty('--wy', `${w.y}px`);
    el.style.setProperty('--stagger', `${w.stagger}ms`);
    el.innerHTML = `<div class="widget-spring-body">
      <button type="button" class="widget-remove-btn" data-remove-widget="${w.id}" title="从白板移除「${w.name}」">×</button>
      <div class="widget-content">${renderWidgetInner(w, ctx)}</div>
    </div>`;
    if (animateEntrance) {
      el.addEventListener('animationend', () => el.classList.remove('is-entering'), { once: true });
    }
    return el;
  }

  function patchSingleWidget(id) {
    const node = widgetNodes.get(id);
    const w = state.widgets.find((item) => item.id === id);
    if (!node || !w) return;
    const slot = node.querySelector('.widget-content');
    if (slot) slot.innerHTML = renderWidgetInner(w, buildCtx());
    if (id === 'calendar') {
      node.classList.toggle('has-popover', !!state.popoverDateKey);
    }
  }

  function syncChromeState() {
    document.documentElement.setAttribute('data-palette', state.palette);
    if (window.__redrawAura) window.__redrawAura();

    const viewport = document.getElementById('board-viewport');
    viewport.classList.toggle('drawer-open', state.studioOpen);
    viewport.classList.toggle('arrange-mode', state.studioOpen);

    const fab = document.getElementById('studio-fab');
    fab.classList.toggle('active', state.studioOpen);
    fab.classList.toggle('is-hidden', state.clean);
  }

  function syncWidgets(animateNew) {
    const stage = document.getElementById('board-stage');
    const ctx = buildCtx();

    state.widgets.forEach((w) => {
      const existing = widgetNodes.get(w.id);
      if (w.on && !existing) {
        const node = createWidgetNode(w, ctx, animateNew);
        if (w.id === 'calendar' && state.popoverDateKey) node.classList.add('has-popover');
        stage.appendChild(node);
        widgetNodes.set(w.id, node);
      } else if (!w.on && existing) {
        widgetNodes.delete(w.id);
        existing.classList.add('is-leaving');
        setTimeout(() => existing.remove(), 210);
      } else if (w.on && existing) {
        existing.style.setProperty('--wx', `${w.x}px`);
        existing.style.setProperty('--wy', `${w.y}px`);
        if (w.id === 'calendar') {
          existing.classList.toggle('has-popover', !!state.popoverDateKey);
        }
      }
    });
  }

  function renderStudio() {
    const drawer = document.getElementById('studio-drawer');
    drawer.classList.toggle('open', state.studioOpen);

    const palettes = [
      { id: 'sky', label: '晴空', bg: '#2563eb' },
      { id: 'mint', label: '薄荷', bg: '#26b5a0' },
      { id: 'sakura', label: '樱花', bg: '#df5b86' },
      { id: 'ginkgo', label: '银杏', bg: '#d98218' },
      { id: 'dark', label: '暗夜', bg: '#1e293b' },
    ];

    const onCount = state.widgets.filter((w) => w.on).length;
    document.getElementById('studio-body').innerHTML = `
      <div class="studio-sec-label">画布氛围配色</div>
      <div class="palette-row">
        ${palettes.map((p) => `<button type="button" class="palette-dot ${state.palette === p.id ? 'active' : ''}" style="background:${p.bg}" data-set-palette="${p.id}">${p.label}</button>`).join('')}
      </div>

      <div class="studio-sec-label">日历待办标注</div>
      <div class="seg-row">
        <button type="button" class="seg-btn ${state.markStyle === 'dots' ? 'active' : ''}" data-set-mark="dots">底部微点</button>
        <button type="button" class="seg-btn ${state.markStyle === 'count' ? 'active' : ''}" data-set-mark="count">角标数字</button>
        <button type="button" class="seg-btn ${state.markStyle === 'tint' ? 'active' : ''}" data-set-mark="tint">柔光底纹</button>
      </div>

      <div class="studio-sec-label">校园小组件挑选（已摆 ${onCount} / ${state.widgets.length} 个 · 直接在左侧拖拽位置）</div>
      <div class="catalog-list">
        ${state.widgets.map((w) => `<div class="cat-item ${w.on ? 'on' : ''}">
          <span class="cat-icon" style="background:${w.color}">${icon(w.icon, 16, 2)}</span>
          <div class="cat-info">
            <strong>${w.name}</strong>
            <small>${w.desc}</small>
          </div>
          <button type="button" class="cat-toggle" data-toggle-widget="${w.id}">${w.on ? '已摆' : '加上'}</button>
        </div>`).join('')}
      </div>
    `;
  }

  function bootRender() {
    syncChromeState();
    syncWidgets(!state.clean);
    renderStudio();
  }

  /* ---------------- 9. Free Whiteboard Drag & Drop ---------------- */
  let dragState = null;

  document.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    const widgetEl = e.target.closest('.wb-widget');
    if (!widgetEl) return;
    // Allow clicking buttons normally unless studio arrange mode is open
    const isInteractive = !!e.target.closest('button');
    if (isInteractive && !state.studioOpen) return;
    if (e.target.closest('.widget-remove-btn')) return;

    const id = widgetEl.dataset.widgetId;
    const widget = state.widgets.find((w) => w.id === id);
    if (!widget) return;

    dragState = {
      id,
      el: widgetEl,
      widget,
      startX: e.clientX,
      startY: e.clientY,
      origX: widget.x,
      origY: widget.y,
      moved: false,
      pointerId: e.pointerId,
    };
  });

  window.addEventListener('pointermove', (e) => {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    const dx = e.clientX - dragState.startX;
    const dy = e.clientY - dragState.startY;
    if (!dragState.moved && Math.hypot(dx, dy) < 5) return;
    dragState.moved = true;
    dragState.el.classList.add('is-dragging');
    dragState.widget.x = dragState.origX + dx;
    dragState.widget.y = dragState.origY + dy;
    dragState.el.style.setProperty('--wx', `${dragState.widget.x}px`);
    dragState.el.style.setProperty('--wy', `${dragState.widget.y}px`);
  });

  window.addEventListener('pointerup', (e) => {
    if (!dragState || e.pointerId !== dragState.pointerId) return;
    if (dragState.moved) {
      dragState.el.classList.remove('is-dragging');
      persistState();
      // Suppress the click immediately following a drag
      const suppress = (ev) => { ev.stopPropagation(); ev.preventDefault(); };
      window.addEventListener('click', suppress, { capture: true, once: true });
      setTimeout(() => window.removeEventListener('click', suppress, { capture: true }), 0);
    }
    dragState = null;
  });

  /* ---------------- 10. Click Handlers (Targeted Patching — Zero Whole-Board Repaint!) ---------------- */
  document.addEventListener('click', (e) => {
    const btn = e.target.closest('button');
    if (!btn) {
      if (state.popoverDateKey && !e.target.closest('[data-widget-id="calendar"]')) {
        state.popoverDateKey = null;
        patchSingleWidget('calendar');
      }
      return;
    }

    if (btn.id === 'studio-fab') {
      state.studioOpen = !state.studioOpen;
      syncChromeState();
      renderStudio();
      return;
    }
    if (btn.dataset.setPalette) {
      state.palette = btn.dataset.setPalette;
      persistState();
      syncChromeState();
      patchSingleWidget('scenic'); // only the scenic illustration colors change
      renderStudio();
      return;
    }
    if (btn.dataset.setMark) {
      state.markStyle = btn.dataset.setMark;
      persistState();
      patchSingleWidget('calendar'); // only the calendar updates
      renderStudio();
      return;
    }
    if (btn.dataset.toggleWidget) {
      const w = state.widgets.find((item) => item.id === btn.dataset.toggleWidget);
      if (w) {
        w.on = !w.on;
        persistState();
        syncWidgets(true); // animates ONLY the toggled widget
        renderStudio();
        showToast(w.on ? `已摆上「${w.name}」，可拖动位置` : `已收起「${w.name}」`);
      }
      return;
    }
    if (btn.dataset.removeWidget) {
      const w = state.widgets.find((item) => item.id === btn.dataset.removeWidget);
      if (w) {
        w.on = false;
        persistState();
        syncWidgets(true);
        renderStudio();
        showToast(`已移除「${w.name}」`);
      }
      return;
    }
    if (btn.id === 'btn-reset-layout') {
      state.widgets = DEFAULT_WIDGETS.map((d) => ({ ...d }));
      state.palette = 'sky';
      state.markStyle = 'dots';
      localStorage.removeItem(STORAGE_KEY);
      syncChromeState();
      syncWidgets(true);
      patchSingleWidget('scenic');
      patchSingleWidget('calendar');
      renderStudio();
      showToast('已恢复默认推荐排布');
      return;
    }
    if (btn.id === 'btn-copy-layout') {
      const kept = state.widgets.filter((w) => w.on).map((w) => `${w.name}(${Math.round(w.x)},${Math.round(w.y)})`);
      const text = `配色:${state.palette} | 日历:${state.markStyle} | 摆件(${kept.length}): ${kept.join('、')}`;
      if (navigator.clipboard) navigator.clipboard.writeText(text).catch(() => {});
      showToast('已复制当前白板方案，可直接发给我');
      return;
    }
    if (btn.dataset.nav) {
      state.activeNav = btn.dataset.nav;
      const idx = Number(btn.dataset.navIdx || 0);
      const navNode = widgetNodes.get('nav');
      if (navNode) {
        navNode.querySelectorAll('.w-nav-btn').forEach((b) => {
          b.classList.toggle('active', b.dataset.nav === state.activeNav);
        });
        const pill = navNode.querySelector('#w-nav-pill');
        if (pill) pill.style.transform = `translateY(${idx * 44}px)`;
      }
      showToast(`切换 → ${btn.dataset.title}`);
      return;
    }
    if (btn.dataset.pickDay) {
      state.popoverDateKey = state.popoverDateKey === btn.dataset.pickDay ? null : btn.dataset.pickDay;
      patchSingleWidget('calendar');
      return;
    }
    if (btn.dataset.closePop !== undefined) {
      state.popoverDateKey = null;
      patchSingleWidget('calendar');
      return;
    }
    if (btn.dataset.calStep !== undefined) {
      const delta = Number(btn.dataset.calStep);
      const now = new Date();
      if (delta === 0) {
        state.viewYear = now.getFullYear();
        state.viewMonth = now.getMonth() + 1;
      } else {
        const next = new Date(state.viewYear, state.viewMonth - 1 + delta, 1);
        state.viewYear = next.getFullYear();
        state.viewMonth = next.getMonth() + 1;
      }
      state.popoverDateKey = null;
      patchSingleWidget('calendar');
      return;
    }
    if (btn.dataset.orbClick !== undefined) {
      btn.classList.remove('pop-pulse');
      void btn.offsetWidth;
      btn.classList.add('pop-pulse');
    }
    if (btn.dataset.toast) {
      showToast(btn.dataset.toast);
    }
  });

  document.addEventListener('DOMContentLoaded', () => {
    document.getElementById('fab-icon').innerHTML = icon('sliders', 15, 2);
    startAuraCanvas();
    bootRender();
    setInterval(() => {
      const slot = document.getElementById('clock-screen-slot');
      if (!slot || params.get('time') === 'afternoon') return;
      const d = new Date();
      slot.innerHTML = renderSevenSegClock(pad2(d.getHours()), pad2(d.getMinutes()));
    }, 1000);
  });
})();
