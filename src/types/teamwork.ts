/**
 * Team Work 插件的页面类型，字段以 ApiHub `team/service.rs` 的返回为准。
 * 组织 -> 项目 -> 实验记录 / 待办 / 文件 / 存储都由 `teamwork_*` 命令读取。
 */
export type TeamRole = 'leader' | 'editor' | 'viewer';
/** 紧急程度，顺序即严重程度：critical > high > medium > low。 */
export type TeamTodoLevel = 'critical' | 'high' | 'medium' | 'low';

export interface TeamOrganization {
  id: string;
  name: string;
  role: TeamRole;
  memberCount: number;
}

export interface TeamMember {
  id: string;
  name: string;
  role: TeamRole;
}

/** 组织成员列表的一条记录；`studentNo` 是唯一键，也是移除接口的路径参数。 */
export interface TeamOrgMember {
  studentNo: string;
  name: string;
  role: TeamRole;
  /** 加入时间，`YYYY-MM-DD HH:MM` 或仅日期，按服务端返回原样展示。 */
  joinedAt: string;
}

/** 创建团队的请求字段；`projectName` 留空时服务端让项目名与团队名相同。 */
export interface TeamCreateInput {
  name: string;
  projectName?: string;
}

/** 创建团队成功后只需拿到新组织标识，其余字段可能不完整。 */
export interface TeamCreateResult {
  id?: string;
  name?: string;
  role?: TeamRole;
  memberCount?: number;
}

export interface TeamProject {
  id: string;
  name: string;
  intro: string;
  /** 指导教师；没有时为空串。 */
  advisor: string;
  members: TeamMember[];
  progressSteps: string[];
  /** 当前所处阶段，0 起。 */
  currentStep: number;
  /** `YYYY-MM-DD HH:MM`（服务端按 UTC 存储，格式化后不带到时区后缀）。 */
  updatedAt: string;
}

export interface TeamExperiment {
  id: string;
  title: string;
  recorder: string;
  /** `YYYY-MM-DD`。 */
  date: string;
  summary: string;
  imageCount: number;
  /** `YYYY-MM-DD HH:MM`。 */
  updatedAt: string;
  /** Markdown 正文，仅详情接口返回。 */
  bodyMarkdown?: string;
}

export interface TeamTodo {
  id: string;
  title: string;
  detail: string;
  level: TeamTodoLevel;
  /** `YYYY-MM-DD`。 */
  dueDate: string;
  createdBy: string;
  /** `YYYY-MM-DD`。 */
  createdAt: string;
  /** 完成时间；未完成为空。 */
  doneAt: string | null;
  /** 逻辑删除时间；未删除为空。 */
  deletedAt: string | null;
}

export interface TeamFile {
  id: string;
  name: string;
  /** 字节数。 */
  size: number;
  contentType: string;
  /** `YYYY-MM-DD HH:MM`。 */
  modifiedAt: string;
  uploader: string;
  /** 思源网盘文件编号；迁移来的旧记录没有托管在网盘时为 null。 */
  uploadId: string | null;
}

/** 下载成功后的落地信息。 */
export interface TeamFileDownload {
  /** 界面展示用的 `~/...` 路径。 */
  path: string;
  name: string;
  size: number;
}

/** 组长思源会话状态：active 可用，expired 已失效，missing 还没授权。 */
export type TeamLeaderToken = 'active' | 'expired' | 'missing';

export interface TeamStorage {
  /** 存储来源，当前服务端默认 `syxt-media`。 */
  kind: string;
  fileCount: number;
  totalBytes: number;
  /** missing：组长还没有把思源网盘授权给服务端；其余以服务端实际校验结果为准。 */
  leaderToken: TeamLeaderToken;
  /** 令牌到期日，`YYYY-MM-DD`；没有令牌时为 null。 */
  expiresAt: string | null;
  /** 最近一次同步时间，`YYYY-MM-DD HH:MM`；从未同步为空。 */
  lastSyncAt: string | null;
}

/** 「测试连接」的返回；任一成员都可以调用。 */
export interface TeamStorageCheck {
  status: TeamLeaderToken;
}

/** 授权成功后服务端当场校验的结果；授权已经保存，不会是 missing。 */
export interface TeamStorageBindResult {
  status: Exclude<TeamLeaderToken, 'missing'>;
}

/** 新建 / 编辑实验记录的请求体，与 `ExperimentInput` 一致。 */
export interface TeamExperimentInput {
  orgId: string;
  title: string;
  /** `YYYY-MM-DD`。 */
  date: string;
  summary: string;
  bodyMarkdown?: string;
}

/** 新建待办的请求体，与 `TodoInput` 一致。 */
export interface TeamTodoInput {
  orgId: string;
  title: string;
  level: TeamTodoLevel;
  /** `YYYY-MM-DD`。 */
  dueDate: string;
  detail: string;
}

/** 待办的局部更新；只传要改的字段。 */
export interface TeamTodoPatch {
  orgId: string;
  title?: string;
  level?: TeamTodoLevel;
  dueDate?: string;
  detail?: string;
  done?: boolean;
  /** `true` 删除，`false` 恢复。 */
  deleted?: boolean;
}

/** 写接口只返回记录标识。 */
export interface TeamIdResult {
  id: string;
}
