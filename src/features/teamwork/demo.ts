/**
 * Team Work 的演示数据。
 *
 * `/api/team` 尚未上线，页面先用这份固定数据把版式与交互跑通。它不是用户的
 * 真实实验资料，界面上会显示「示例数据」标记；接口就绪后删掉本文件，改由
 * `src/shared/bridge.ts` 读取。
 */
import type {
  TeamExperiment,
  TeamFile,
  TeamOrganization,
  TeamProject,
  TeamStorage,
  TeamTodo,
} from '../../types';

export const organization: TeamOrganization = {
  id: 'org_jxt',
  name: '压敏电阻课题组',
  role: 'leader',
  memberCount: 5,
};

export const project: TeamProject = {
  id: 'proj_01',
  name: '高电位梯度压敏电阻配方与老化特性研究',
  intro:
    '围绕高电位梯度压敏电阻，记录配方设计、样片制备、电性能测试与直流老化实验。实验数据、图片与阶段结论都归档在这个项目里。',
  advisor: '王教授',
  members: [
    { id: 'm1', name: '林清', role: 'leader' },
    { id: 'm2', name: '周远', role: 'editor' },
    { id: 'm3', name: '陈默', role: 'editor' },
    { id: 'm4', name: '许知', role: 'editor' },
    { id: 'm5', name: '王教授', role: 'viewer' },
  ],
  progressSteps: ['试验', '试验记录'],
  currentStep: 1,
  updatedAt: '2026-11-18',
};

const bodyThirdGroup = `样片 B3-01 ~ B3-08，φ12 mm × 1.2 mm，两端面烧银电极，边缘倒角 0.3 mm。老化电源为 6210A 恒流源，恒温箱设定 85 ℃，箱内温度实测波动 ±0.8 ℃。

## 一、样片与设备

- 夹具：黄铜弹簧压接，接触面抛光后每次实验前用无水乙醇擦拭；
- 测量：U1mA 与 0.75 U1mA 下的泄漏电流，Keithley 2410 四线法；
- 温度记录：箱内 PT100 与样片表面热电偶各一支，每 10 min 采样。

## 二、测试条件

| 时间 | U1mA (V) | 泄漏电流 (µA) | 非线性系数 α | 表面温度 (℃) |
| --- | --- | --- | --- | --- |
| 0 h | 428 | 1.8 | 42 | 25 |
| 8 h | 426 | 2.1 | 40 | 85 |
| 24 h | 424 | 2.6 | 37 | 86 |
| 48 h | 423 | 3.1 | 35 | 86 |
| 72 h | 421 | 3.6 | 33 | 87 |

## 三、结果

72 h 内压敏电压下降 1.6%，泄漏电流上升约一倍，非线性系数由 42 降到 33。衰减速率在 24 h 后明显放缓，与前两批相比老化斜率接近，说明配方调整对长期稳定性尚未产生可见影响。

B3-05 与 B3-07 在 48 h 后泄漏电流高于其余样片，且表面电极边缘发黑，怀疑为压接不良导致的局部发热，已单独复测。

## 四、结论与下一步

本批样片的老化趋势与前两批一致，暂不支持「提高 Bi₂O₃ 含量可改善长期稳定性」的判断。下一步补测 120 h 数据，并把 B3-05、B3-07 排除后重新拟合老化斜率。`;

export const experiments: TeamExperiment[] = [
  {
    id: 'e12',
    title: '第 3 组样片直流老化实验记录',
    recorder: '林清',
    date: '2026-11-18',
    summary: '1 mA 恒流、85 ℃，0–72 h 电压漂移与泄漏电流，附伏安曲线',
    imageCount: 4,
    updatedAt: '2026-11-18 21:40',
    bodyMarkdown: bodyThirdGroup,
  },
  {
    id: 'e11',
    title: '不同烧结温度下的晶粒生长对比',
    recorder: '周远',
    date: '2026-11-12',
    summary: '1100 / 1150 / 1200 ℃ 三组样片的 SEM 形貌与平均粒径对比',
    imageCount: 6,
    updatedAt: '2026-11-12 18:05',
  },
  {
    id: 'e10',
    title: '第二批样片电性能复测',
    recorder: '陈默',
    date: '2026-11-04',
    summary: '复测压敏电压、非线性系数与漏电流，排除夹具接触误差',
    imageCount: 2,
    updatedAt: '2026-11-04 20:10',
  },
  {
    id: 'e9',
    title: 'Bi₂O₃ 含量对烧结致密度的影响',
    recorder: '林清',
    date: '2026-10-27',
    summary: '对比 0.5 / 0.8 / 1.1 mol% 配方，记录收缩率与气孔率',
    imageCount: 3,
    updatedAt: '2026-10-27 19:32',
  },
  {
    id: 'e8',
    title: '第一批样片电性能测试报告',
    recorder: '陈默',
    date: '2026-10-16',
    summary: '完成 8 个样片的 U–I 特性曲线与非线性系数计算',
    imageCount: 1,
    updatedAt: '2026-10-16 17:45',
  },
  {
    id: 'e7',
    title: '球磨时间对粉体粒度的影响',
    recorder: '周远',
    date: '2026-10-02',
    summary: '激光粒度仪测 4 / 8 / 12 h 球磨后的 D50 与粒度分布',
    imageCount: 0,
    updatedAt: '2026-10-02 16:20',
  },
  {
    id: 'e6',
    title: '第一批样片制备记录',
    recorder: '周远',
    date: '2026-09-27',
    summary: '压片、排胶、烧结参数与成品尺寸',
    imageCount: 3,
    updatedAt: '2026-09-27 15:08',
  },
  {
    id: 'e5',
    title: '配方设计与原料筛选',
    recorder: '林清',
    date: '2026-09-18',
    summary: 'ZnO 主相与 Bi/Sb/Co/Mn 添加体系',
    imageCount: 0,
    updatedAt: '2026-09-18 11:26',
  },
  {
    id: 'e4',
    title: '文献调研：ZnO 压敏电阻老化机理',
    recorder: '许知',
    date: '2026-09-11',
    summary: '晶界势垒、离子迁移与热失控',
    imageCount: 0,
    updatedAt: '2026-09-11 22:07',
  },
];

export const todos: TeamTodo[] = [
  {
    id: 't3',
    title: '补测 B3-05 ~ B3-08 的 120 h 老化数据',
    detail:
      '72 h 数据中这两片泄漏电流偏高，怀疑压接不良；复测时换新夹具，并在 48 h 与 96 h 各停一次记录表面温度。',
    level: 'critical',
    dueDate: '2026-11-30',
    createdBy: '林清',
    createdAt: '2026-11-18',
    doneAt: null,
    deletedAt: null,
  },
  {
    id: 't2',
    title: '整理 11 月组会汇报用的老化曲线',
    detail: '从 B1 / B2 / B3 三组里各取一条代表曲线，统一坐标轴后导出 PNG。',
    level: 'medium',
    dueDate: '2026-12-06',
    createdBy: '许知',
    createdAt: '2026-11-20',
    doneAt: null,
    deletedAt: null,
  },
  {
    id: 't1',
    title: '给第二批样片拍照存档',
    detail: '',
    level: 'low',
    dueDate: '2026-11-08',
    createdBy: '林清',
    createdAt: '2026-11-01',
    doneAt: null,
    deletedAt: '2026-11-06',
  },
  {
    id: 't0',
    title: '联系材料学院借用 SEM 机时',
    detail: '',
    level: 'high',
    dueDate: '2026-10-31',
    createdBy: '周远',
    createdAt: '2026-10-24',
    doneAt: null,
    deletedAt: '2026-10-30',
  },
];

export const files: TeamFile[] = [
  {
    id: 'f1',
    name: '高压压敏电阻实验方案_v3.pdf',
    size: 2516582,
    contentType: 'application/pdf',
    modifiedAt: '2026-11-18 21:12',
    uploader: '林清',
  },
  {
    id: 'f2',
    name: '2026-11-18_第三组样片原始数据.xlsx',
    size: 880640,
    contentType: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    modifiedAt: '2026-11-18 20:48',
    uploader: '林清',
  },
  {
    id: 'f3',
    name: 'SEM_B3-02_5000x.jpg',
    size: 3250586,
    contentType: 'image/jpeg',
    modifiedAt: '2026-11-12 16:20',
    uploader: '周远',
  },
  {
    id: 'f4',
    name: 'SEM_B3-04_5000x.jpg',
    size: 3040870,
    contentType: 'image/jpeg',
    modifiedAt: '2026-11-12 16:18',
    uploader: '周远',
  },
  {
    id: 'f5',
    name: '压敏电阻老化数据汇总.xlsx',
    size: 1258291,
    contentType: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    modifiedAt: '2026-11-04 15:02',
    uploader: '陈默',
  },
  {
    id: 'f6',
    name: '第三批样片测试安排.docx',
    size: 98304,
    contentType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    modifiedAt: '2026-10-27 10:35',
    uploader: '林清',
  },
  {
    id: 'f7',
    name: '老化平台接线示意图.png',
    size: 655360,
    contentType: 'image/png',
    modifiedAt: '2026-10-16 09:50',
    uploader: '陈默',
  },
  {
    id: 'f8',
    name: '配方计算表_2026.xlsx',
    size: 184320,
    contentType: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    modifiedAt: '2026-09-18 14:26',
    uploader: '林清',
  },
  {
    id: 'f9',
    name: 'ZnO压敏电阻老化机理综述.pdf',
    size: 6081741,
    contentType: 'application/pdf',
    modifiedAt: '2026-09-11 22:07',
    uploader: '许知',
  },
  {
    id: 'f10',
    name: '实验安全须知.docx',
    size: 122880,
    contentType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    modifiedAt: '2026-04-12 09:00',
    uploader: '林清',
  },
];

export const storage: TeamStorage = {
  kind: 'syxt-media',
  fileCount: 49,
  totalBytes: 44_140_134,
  leaderToken: 'active',
  expiresAt: '2026-12-20',
};
