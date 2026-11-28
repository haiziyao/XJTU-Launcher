/**
 * Team Work 插件的页面类型。字段按 `docs/design/team-work-v1/API.md` 的契约
 * 定义；接口尚未上线，页面先用 `src/features/teamwork/demo.ts` 的数据渲染。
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
  /** ISO 日期。 */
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
  updatedAt: string;
  /** Markdown 正文，仅在详情里返回。 */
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
  /** `YYYY-MM-DD HH:mm`。 */
  modifiedAt: string;
  uploader: string;
}

export interface TeamStorage {
  /** 当前固定为思源 media。 */
  kind: 'syxt-media';
  fileCount: number;
  totalBytes: number;
  leaderToken: 'active' | 'expired';
  /** 令牌到期日，`YYYY-MM-DD`；没有令牌时为空串。 */
  expiresAt: string;
}
