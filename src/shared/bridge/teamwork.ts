import { invoke } from '@tauri-apps/api/core';
import type {
  TeamCreateResult,
  TeamExperiment,
  TeamExperimentInput,
  TeamFile,
  TeamFileDownload,
  TeamIdResult,
  TeamOrgMember,
  TeamOrganization,
  TeamProject,
  TeamStorage,
  TeamStorageBindResult,
  TeamStorageCheck,
  TeamTodo,
  TeamTodoInput,
  TeamTodoPatch,
} from '../../types';
import { requireNative } from './core';

export const teamworkBridge = {
  // Team Work: same community accessToken and route chain as the admin page.
  // The backend unwraps the `{"code":200,"data":...}` envelope before returning.
  async teamworkOrganizations(): Promise<TeamOrganization[]> {
    requireNative();
    return invoke('teamwork_organizations');
  },
  /** Leader-only: creates the team and its default project. */
  async teamworkCreateOrg(name: string, projectName = ''): Promise<TeamCreateResult> {
    requireNative();
    return invoke('teamwork_create_org', { name, projectName: projectName || null });
  },
  /** Leader-only: dissolves the team; the server deletes its records. */
  async teamworkDeleteOrg(orgId: string): Promise<void> {
    requireNative();
    return invoke('teamwork_delete_org', { orgId });
  },
  async teamworkMembers(orgId: string): Promise<TeamOrgMember[]> {
    requireNative();
    return invoke('teamwork_members', { orgId });
  },
  /** Leader-only: adds one student by number. */
  async teamworkAddMember(orgId: string, studentNo: string): Promise<void> {
    requireNative();
    return invoke('teamwork_add_member', { orgId, studentNo });
  },
  /** Leader-only: removes one member; the server rejects removing the leader. */
  async teamworkRemoveMember(orgId: string, stuId: string): Promise<void> {
    requireNative();
    return invoke('teamwork_remove_member', { orgId, stuId });
  },
  /** The team opened last, reused on the next launch. */
  async teamworkLastOrg(): Promise<string | null> {
    requireNative();
    return invoke('teamwork_last_org');
  },
  async teamworkSetLastOrg(orgId: string): Promise<void> {
    requireNative();
    return invoke('teamwork_set_last_org', { orgId });
  },
  async teamworkProject(orgId: string): Promise<TeamProject> {
    requireNative();
    return invoke('teamwork_project', { orgId });
  },
  async teamworkExperiments(orgId: string, q = ''): Promise<TeamExperiment[]> {
    requireNative();
    return invoke('teamwork_experiments', { orgId, q: q || null });
  },
  async teamworkExperiment(orgId: string, id: string): Promise<TeamExperiment> {
    requireNative();
    return invoke('teamwork_experiment', { orgId, id });
  },
  async teamworkCreateExperiment(input: TeamExperimentInput): Promise<TeamIdResult> {
    requireNative();
    return invoke('teamwork_create_experiment', { input });
  },
  async teamworkUpdateExperiment(id: string, input: TeamExperimentInput): Promise<TeamIdResult> {
    requireNative();
    return invoke('teamwork_update_experiment', { id, input });
  },
  async teamworkDeleteExperiment(orgId: string, id: string): Promise<TeamIdResult> {
    requireNative();
    return invoke('teamwork_delete_experiment', { orgId, id });
  },
  async teamworkTodos(orgId: string): Promise<TeamTodo[]> {
    requireNative();
    return invoke('teamwork_todos', { orgId });
  },
  async teamworkCreateTodo(input: TeamTodoInput): Promise<TeamIdResult> {
    requireNative();
    return invoke('teamwork_create_todo', { input });
  },
  async teamworkPatchTodo(id: string, patch: TeamTodoPatch): Promise<TeamIdResult> {
    requireNative();
    return invoke('teamwork_patch_todo', { id, patch });
  },
  async teamworkFiles(orgId: string, q = '', kind = ''): Promise<TeamFile[]> {
    requireNative();
    return invoke('teamwork_files', { orgId, q: q || null, kind: kind || null });
  },
  async teamworkStorage(orgId: string): Promise<TeamStorage> {
    requireNative();
    return invoke('teamwork_storage', { orgId });
  },
  /** Multipart upload; the server stores it in the leader's 思源网盘. */
  async teamworkUploadFile(orgId: string, path: string): Promise<TeamFile> {
    requireNative();
    return invoke('teamwork_upload_file', { orgId, path });
  },
  /** Download into the visible download folder and return its displayed path. */
  async teamworkDownloadFile(
    orgId: string,
    fileId: string,
    name: string,
  ): Promise<TeamFileDownload> {
    requireNative();
    return invoke('teamwork_download_file', { orgId, fileId, name });
  },
  async teamworkDeleteFile(orgId: string, fileId: string): Promise<TeamIdResult> {
    requireNative();
    return invoke('teamwork_delete_file', { orgId, fileId });
  },
  /** Any member: ask ApiHub to test the leader's stored 思源 session now. */
  async teamworkCheckStorage(orgId: string): Promise<TeamStorageCheck> {
    requireNative();
    return invoke('teamwork_check_storage', { orgId });
  },
  /**
   * Leader-only: hand the saved 思源学堂 session to ApiHub. ApiHub verifies it
   * immediately; when it is missing or stale the native side renews the LMS
   * login first. Never returns the cookie.
   */
  async teamworkBindStorage(orgId: string): Promise<TeamStorageBindResult> {
    requireNative();
    return invoke('teamwork_bind_storage', { orgId });
  },
};
