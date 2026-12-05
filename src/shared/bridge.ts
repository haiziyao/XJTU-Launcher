import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';
import type {
  ImageCrop,
  AgentConversation,
  AgentWorkspace,
  AgentEvent,
  AgentMemory,
  AgentPresetInput,
  AgentPresetKind,
  AgentPresets,
  AgentSearchAnswer,
  AgentSearchStatus,
  AgentSummary,
  AgentToolInfo,
  EntryIconSet,
  ExposeStatus,
  ExposeTool,
  McpServer,
  McpTool,
  McpTransport,
  ModelListInput,
  PersonalImageKind,
  SchoolFeature,
  SchoolQuery,
  EvaluationPrepare,
  EvaluationPreview,
  EvaluationOutcome,
  UpdateStatus,
  ModelProviders,
  ProviderBalance,
  ProviderInput,
  CampusAccount,
  CampusAccountList,
  CommunityAuthStatus,
  ForumMeta,
  ForumPost,
  ForumPostPage,
  ForumPostQuery,
  CampusDegree,
  CampusLogin,
  CampusLoginAction,
  AccountStatus,
  NetworkCheck,
  AppConfig,
  CampusNoticeBoard,
  PetDesktopView,
  AuthEvent,
  PluginList,
  Timetable,
  TimetableEdit,
  WorkbenchBindingInput,
  WorkbenchFile,
  WorkbenchFolder,
  WorkbenchImportOutcome,
  WorkbenchOverview,
  WorkbenchSyncResult,
  LmsSubmitPreview,
  LmsSubmitResult,
  StorageStatus,
  StoragePreview,
  StorageReport,
  LmsReplayVideos,
  LmsDriveDownload,
  LmsDriveFileInfo,
  LmsDriveListInput,
  LmsDrivePage,
  LmsDriveReferences,
  LmsDriveStorage,
  LmsDriveUpload,
  LmsDriveWebdavMount,
  LmsDriveWebdavStatus,
  FontDownloadProgress,
  FontLibraryState,
  InstalledFont,
  ResourceCatalog,
  CommunityPackResponse,
  HttpPanelRefreshedProfile,
  HttpPanelRequestInput,
  HttpPanelResponse,
  HttpPanelStatus,
  LibraryDownload,
  LibraryFacets,
  LibraryFileLink,
  LibraryOverview,
  LibrarySearchPage,
  AdminContent,
  AdminGrantList,
  AdminMe,
  AdminStatus,
  AdminTokenList,
  AdminUserPage,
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
} from '../types';

export const native = isTauri();

export const bridge = {
  schoolCatalog: () => invoke<SchoolFeature[]>('school_catalog'),
  // Entry icons under `~/.xjtu-launcher/resources/icons`; never an error, an
  // empty set just means every entry keeps its built-in glyph.
  entryIcons: () => invoke<EntryIconSet>('entry_icons'),
  // The backend stores the answer under the account that ran the query when a
  // cache name is given, so an answer that arrives after a switch stays put.
  // A stored answer younger than the query's TTL is returned without a request;
  // `force` is what a user-initiated refresh passes.
  schoolQuery: (query: SchoolQuery, cacheName?: string, force = false) =>
    invoke<unknown>('school_query', { query, cacheKey: cacheName ?? null, force }),
  /** Calendar image downloaded into the local cache, returned as a data URL. */
  calendarImage: (url: string) => invoke<string>('calendar_image', { url }),
  lmsOpenFile: (uploadId: number) => invoke<void>('lms_open_file', { uploadId }),
  /** Resolve direct replay videos; the result is presigned and not cached. */
  lmsReplayVideos: (activity: number) => invoke<LmsReplayVideos>('lms_replay_videos', { activity }),
  // 思源网盘：列表、容量与文件操作都走当前账号的思源学堂会话。
  lmsDriveList: (input: LmsDriveListInput) =>
    invoke<LmsDrivePage>('lms_drive_list', { query: input }),
  lmsDriveStorage: () => invoke<LmsDriveStorage>('lms_drive_storage'),
  lmsDriveLimits: () => invoke<Record<string, unknown>>('lms_drive_limits'),
  /** Read name/size before uploading so the page can warn about chunking. */
  lmsDriveProbe: (path: string) => invoke<LmsDriveFileInfo>('lms_drive_probe', { path }),
  lmsDriveCreateFolder: (parentId: number | null, name: string) =>
    invoke<unknown>('lms_drive_create_folder', { parentId, name }),
  lmsDriveUpload: (parentId: number | null, path: string) =>
    invoke<LmsDriveUpload>('lms_drive_upload', { parentId, path }),
  lmsDriveUploadData: (parentId: number | null, name: string, dataBase64: string) =>
    invoke<LmsDriveUpload>('lms_drive_upload_data', { parentId, name, dataBase64 }),
  lmsDriveDownload: (
    uploadId: number,
    name: string,
    chunked = false,
    parentId: number | null = null,
  ) =>
    invoke<LmsDriveDownload>('lms_drive_download', {
      uploadId,
      name,
      chunked,
      parentId,
    }),
  lmsDriveRename: (uploadId: number, name: string, chunked = false) =>
    invoke<unknown>('lms_drive_rename', { uploadId, name, chunked }),
  lmsDriveDelete: (
    uploadId: number,
    chunked = false,
    parentId: number | null = null,
    name: string | null = null,
  ) =>
    invoke<unknown>('lms_drive_delete', {
      uploadId,
      chunked,
      parentId,
      name,
    }),
  lmsDriveReferences: (uploadId: number) =>
    invoke<LmsDriveReferences>('lms_drive_references', { uploadId }),
  lmsDriveWebdavStatus: () => invoke<LmsDriveWebdavStatus>('lms_drive_webdav_status'),
  lmsDriveWebdavStart: () => invoke<LmsDriveWebdavStatus>('lms_drive_webdav_start'),
  lmsDriveWebdavStop: () => invoke<LmsDriveWebdavStatus>('lms_drive_webdav_stop'),
  lmsDriveWebdavMount: () => invoke<LmsDriveWebdavMount>('lms_drive_webdav_mount'),
  lmsDriveWebdavRefresh: () =>
    invoke<{ added: number; removed: number }>('lms_drive_webdav_refresh'),
  /** Save a capture export (base64) to the user-chosen absolute path. */
  saveExport: (path: string, data: string) => invoke<number>('save_export', { path, data }),
  lmsSaveFile: (uploadId: number, path: string) =>
    invoke<number>('lms_save_file', { uploadId, path }),
  // Save dialogs start inside the data folder's downloads directory. The
  // backend builds the path so the page never invents one; if the folder
  // cannot be created the dialog falls back to the bare file name.
  async saveTarget(name: string): Promise<string> {
    requireNative();
    try {
      return await invoke<string>('storage_download_path', { name });
    } catch {
      return name;
    }
  },
  // Paths the interface shows use `~/...` so an account name never appears.
  async displayPath(path: string): Promise<string> {
    requireNative();
    try {
      return await invoke<string>('storage_display_path', { path });
    } catch {
      return path;
    }
  },
  storageStatus: () => invoke<StorageStatus>('storage_status'),
  storagePreview: (target: string) => invoke<StoragePreview>('storage_preview', { target }),
  storageMigrate: (target: string) => invoke<StorageReport>('storage_migrate', { target }),
  storageReveal: () => invoke<void>('storage_reveal'),
  // 工作台 is a view of the user's own folders: the backend copies picked files
  // in and keeps only the per-file extras, so Finder stays the source of truth.
  async workbenchOverview(): Promise<WorkbenchOverview> {
    requireNative();
    return invoke('workbench_overview');
  },
  async workbenchFolder(folder: string): Promise<WorkbenchFile[]> {
    requireNative();
    return invoke('workbench_folder', { folder });
  },
  async workbenchCreateFolder(parent: string, name: string): Promise<WorkbenchFolder> {
    requireNative();
    return invoke('workbench_create_folder', { parent, name });
  },
  async workbenchAdd(folder: string): Promise<WorkbenchImportOutcome[]> {
    requireNative();
    const paths = await open({
      multiple: true,
      directory: false,
      title: '添加到工作台',
    });
    if (!paths) return [];
    return invoke('workbench_import', { folder, paths });
  },
  async workbenchUpdate(path: string, input: WorkbenchBindingInput): Promise<WorkbenchFile> {
    requireNative();
    return invoke('workbench_update', { path, input });
  },
  async workbenchDelete(path: string): Promise<void> {
    requireNative();
    return invoke('workbench_delete', { path });
  },
  async workbenchOpen(path: string): Promise<void> {
    requireNative();
    return invoke('workbench_open', { path });
  },
  async workbenchReveal(path: string): Promise<void> {
    requireNative();
    return invoke('workbench_reveal', { path });
  },
  async workbenchSync(): Promise<WorkbenchSyncResult> {
    requireNative();
    return invoke('workbench_sync');
  },
  /** Preview only: the backend reads the activity and local files, no upload. */
  async workbenchSubmitPreview(
    activity: number,
    comment: string,
    paths: string[],
  ): Promise<LmsSubmitPreview> {
    requireNative();
    return invoke('workbench_submit_preview', { activity, comment, paths });
  },
  /** Only after the user saw the preview and explicitly confirmed. */
  async workbenchSubmit(
    activity: number,
    comment: string,
    paths: string[],
  ): Promise<LmsSubmitResult> {
    requireNative();
    return invoke('workbench_submit', { activity, comment, paths });
  },
  schoolPrepareEvaluations: (input: EvaluationPrepare) =>
    invoke<EvaluationPreview>('school_prepare_evaluations', { input }),
  schoolSubmitEvaluations: (previewId: string) =>
    invoke<EvaluationOutcome[]>('school_submit_evaluations', { previewId }),
  schoolCancelEvaluations: (previewId: string) =>
    invoke<void>('school_cancel_evaluations', { previewId }),
  updateStatus: () => invoke<UpdateStatus>('update_status'),
  checkUpdate: () => invoke<UpdateStatus>('check_app_update'),
  installUpdate: () => invoke<void>('install_app_update'),
  restartUpdatedApp: () => invoke<void>('restart_after_update'),
  async modelProviders(): Promise<ModelProviders> {
    requireNative();
    return invoke('list_model_providers');
  },
  async saveProvider(input: ProviderInput): Promise<void> {
    requireNative();
    return invoke('save_model_provider', { input });
  },
  async removeProvider(id: string): Promise<void> {
    requireNative();
    return invoke('remove_model_provider', { id });
  },
  async selectProvider(id: string): Promise<void> {
    requireNative();
    return invoke('select_model_provider', { id });
  },
  async saveProviderModels(id: string, models: string[]): Promise<void> {
    requireNative();
    return invoke('save_provider_models', { id, models });
  },
  async setProviderModel(id: string, model: string): Promise<void> {
    requireNative();
    return invoke('set_provider_model', { id, model });
  },
  async revealProviderKey(id: string): Promise<string> {
    requireNative();
    return invoke('reveal_provider_key', { id });
  },
  async testProvider(id: string): Promise<number> {
    requireNative();
    return invoke('test_provider', { id });
  },
  async agentSearchStatus(probe = false): Promise<AgentSearchStatus> {
    requireNative();
    return invoke('agent_search_status', { probe });
  },
  async communityAgentSearch(query: string): Promise<AgentSearchAnswer> {
    requireNative();
    return invoke('community_agent_search', { query });
  },
  // 社区中心登录：ApiHub 用学号 + 学籍 token 校验，accessToken 只留在后台。
  async communityAuthStatus(): Promise<CommunityAuthStatus> {
    requireNative();
    return invoke('community_auth_status');
  },
  async communityLogin(privacyAccepted?: boolean): Promise<CommunityAuthStatus> {
    requireNative();
    return invoke('community_login', privacyAccepted === undefined ? {} : { privacyAccepted });
  },
  async communityRegister(
    nickname: string | null,
    privacyAccepted: boolean,
  ): Promise<CommunityAuthStatus> {
    requireNative();
    return invoke('community_register', { nickname, privacyAccepted });
  },
  async communityLogout(): Promise<void> {
    requireNative();
    return invoke('community_logout');
  },
  /** Resource sites bundled under `resources/community/`; no network request. */
  async resourceSites(): Promise<ResourceCatalog> {
    requireNative();
    return invoke('resource_sites');
  },
  // The built-in content pack, or a user copy when one exists. The backend
  // revalidates either way and falls back to the built-in pack with a warning.
  async communityPack(): Promise<CommunityPackResponse> {
    requireNative();
    return invoke('community_pack');
  },
  // 社区帖子中心：ApiHub 公开接口，不需要登录。只返回标题、摘要与原帖链接。
  async forumPosts(query: ForumPostQuery = {}): Promise<ForumPostPage> {
    requireNative();
    return invoke('forum_posts', {
      category: query.category ?? null,
      tag: query.tag ?? null,
      q: query.q ?? null,
      sort: query.sort ?? null,
      mode: query.mode ?? null,
      limit: query.limit ?? null,
      offset: query.offset ?? null,
    });
  },
  async forumPost(id: number): Promise<ForumPost> {
    requireNative();
    return invoke('forum_post', { id: String(id) });
  },
  async forumMeta(category?: string): Promise<ForumMeta> {
    requireNative();
    return invoke('forum_meta', { category: category ?? null });
  },
  // 资料库: cached metadata from every source. `libraryRefresh` refreshes the
  // indexes; a file is only touched when the page asks for a link or download.
  async libraryOverview(): Promise<LibraryOverview> {
    requireNative();
    return invoke('library_overview');
  },
  async libraryFacets(): Promise<LibraryFacets> {
    requireNative();
    return invoke('library_facets');
  },
  async libraryFileUrl(entryId: string): Promise<LibraryFileLink> {
    return invoke('library_file_url', { entryId });
  },
  async librarySaveFile(entryId: string): Promise<LibraryDownload> {
    return invoke('library_save_file', { entryId });
  },
  async libraryRefresh(): Promise<LibraryOverview> {
    requireNative();
    return invoke('library_refresh');
  },
  async librarySearch(input: {
    query: string;
    source?: string;
    folder?: string;
    ext?: string;
    offset?: number;
    limit?: number;
  }): Promise<LibrarySearchPage> {
    requireNative();
    return invoke('library_search', {
      query: input.query,
      source: input.source ?? null,
      folder: input.folder ?? null,
      ext: input.ext ?? null,
      offset: input.offset ?? 0,
      limit: input.limit ?? 50,
    });
  },
  async providerBalance(id: string): Promise<ProviderBalance | null> {
    requireNative();
    return invoke('provider_balance', { id });
  },
  async listProviderModels(input: ModelListInput): Promise<string[]> {
    requireNative();
    return invoke('list_provider_models', { input });
  },
  /** Picks a source image; the preview is a blob URL the caller must revoke. */
  async pickPersonalImage(
    kind: PersonalImageKind,
  ): Promise<{ path: string; preview: string } | null> {
    requireNative();
    const path = await open({
      multiple: false,
      directory: false,
      title: kind === 'avatar' ? '选择头像' : '选择壁纸',
      filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
    });
    if (!path) return null;
    // Raw bytes let the webview decode the preview natively instead of waiting on Rust.
    const bytes = await invoke<ArrayBuffer>('personal_image_source', { path, kind });
    const ext = path.split('.').pop()?.toLowerCase();
    const type = ext === 'png' ? 'image/png' : ext === 'webp' ? 'image/webp' : 'image/jpeg';
    return { path, preview: URL.createObjectURL(new Blob([bytes], { type })) };
  },
  cropPersonalImage(path: string, kind: PersonalImageKind, crop: ImageCrop): Promise<string> {
    requireNative();
    return invoke('read_personal_image', { path, kind, crop });
  },
  async config(): Promise<AppConfig> {
    requireNative();
    return invoke('load_config');
  },
  async saveConfig(config: AppConfig): Promise<void> {
    requireNative();
    return invoke('save_config', { config });
  },
  async plugins(): Promise<PluginList> {
    requireNative();
    return invoke('list_plugins');
  },
  async pluginSettings<T>(id: string): Promise<T> {
    requireNative();
    return invoke<T>('plugin_settings', { id });
  },
  async savePluginSettings<T>(id: string, settings: T): Promise<T> {
    requireNative();
    return invoke<T>('save_plugin_settings', { id, settings });
  },
  async fontsState(): Promise<FontLibraryState> {
    requireNative();
    return invoke('fonts_state');
  },
  async fontDownload(id: string): Promise<InstalledFont> {
    requireNative();
    return invoke('font_download', { id });
  },
  async fontDownloadCancel(id: string): Promise<boolean> {
    requireNative();
    return invoke('font_download_cancel', { id });
  },
  async fontAddLocal(): Promise<InstalledFont | null> {
    requireNative();
    const path = await open({
      multiple: false,
      directory: false,
      title: '添加字体',
      filters: [{ name: '字体', extensions: ['ttf', 'otf', 'woff', 'woff2'] }],
    });
    if (!path) return null;
    return invoke('font_add_local', { path });
  },
  async fontRemove(id: string): Promise<void> {
    requireNative();
    return invoke('font_remove', { id });
  },
  /** Raw font bytes for `FontFace`; no file path ever reaches the page. */
  async fontData(id: string): Promise<ArrayBuffer> {
    requireNative();
    return invoke('font_data', { id });
  },
  async onFontDownload(callback: (progress: FontDownloadProgress) => void): Promise<() => void> {
    requireNative();
    return listen<FontDownloadProgress>('font-download', (event) => callback(event.payload));
  },
  async account(): Promise<AccountStatus> {
    requireNative();
    return invoke('account_status');
  },
  async checkNetwork(): Promise<NetworkCheck> {
    requireNative();
    return invoke('check_network');
  },
  async refreshDirectSession(force = false): Promise<boolean> {
    requireNative();
    return invoke('refresh_direct_session', { force });
  },
  // Each campus service keeps its own cookie or token session.
  async refreshProfileSession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_profile_session');
  },
  async refreshLmsSession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_lms_session');
  },
  async refreshLibrarySession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_library_session');
  },
  async refreshVenueSession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_venue_session');
  },
  async libraryBook(input: { seat: string; area: string; confirm: boolean }): Promise<unknown> {
    requireNative();
    return invoke('library_book', input);
  },
  async libraryChange(input: { seat: string; area: string; confirm: boolean }): Promise<unknown> {
    requireNative();
    return invoke('library_change', input);
  },
  async libraryAction(input: {
    kind: string;
    reserveId: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('library_action', input);
  },
  async leaveApply(request: Record<string, unknown>, confirm: boolean): Promise<unknown> {
    requireNative();
    return invoke('school_leave_apply', { request, confirm });
  },
  async leaveWithdraw(id: string, confirm: boolean): Promise<unknown> {
    requireNative();
    return invoke('school_leave_withdraw', { id, confirm });
  },
  async leaveCancel(id: string, confirm: boolean): Promise<unknown> {
    requireNative();
    return invoke('school_leave_cancel', { id, confirm });
  },
  async leaveUpload(path: string): Promise<unknown> {
    requireNative();
    return invoke('school_leave_upload', { path });
  },
  async venueCancel(input: { orderId: string; confirm: boolean }): Promise<unknown> {
    requireNative();
    return invoke('venue_cancel', input);
  },
  async venueCaptcha(): Promise<string> {
    requireNative();
    return invoke('venue_captcha');
  },
  async venueBook(input: {
    venue: number;
    stocks: number[];
    captcha: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('venue_book', input);
  },
  async fitnessAppoint(input: {
    classId: string;
    classTime: string;
    locationId: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('fitness_appoint', input);
  },
  async fitnessCancel(input: {
    classId: string;
    classTime: string;
    locationId: string;
    confirm: boolean;
  }): Promise<unknown> {
    requireNative();
    return invoke('fitness_cancel', input);
  },
  async httpPanelReadDoc(path: string): Promise<string> {
    requireNative();
    return invoke('http_panel_read_doc', { path });
  },
  async httpPanelStatus(): Promise<HttpPanelStatus> {
    requireNative();
    return invoke('http_panel_status');
  },
  async httpPanelClear(): Promise<void> {
    requireNative();
    return invoke('http_panel_clear');
  },
  async httpPanelRefreshProfile(): Promise<HttpPanelRefreshedProfile> {
    requireNative();
    return invoke('http_panel_refresh_profile');
  },
  async httpPanelRequest(input: HttpPanelRequestInput): Promise<HttpPanelResponse> {
    requireNative();
    return invoke('http_panel_request', { input });
  },
  // 管理员: ApiHub 管理接口。accessToken 只在后台使用，页面只拿到数据。
  async adminMe(): Promise<AdminMe> {
    requireNative();
    return invoke('admin_me');
  },
  async adminUsers(q: string, limit: number, offset: number): Promise<AdminUserPage> {
    requireNative();
    return invoke('admin_users', { q: q || null, limit, offset });
  },
  async adminSetUserDisabled(stuId: string, disabled: boolean): Promise<void> {
    requireNative();
    return invoke('admin_set_user_disabled', { stuId, disabled });
  },
  async adminDeleteUser(stuId: string): Promise<void> {
    requireNative();
    return invoke('admin_delete_user', { stuId });
  },
  async adminTokens(stuId: string): Promise<AdminTokenList> {
    requireNative();
    return invoke('admin_tokens', { stuId });
  },
  async adminRevokeToken(prefix: string): Promise<void> {
    requireNative();
    return invoke('admin_revoke_token', { prefix });
  },
  async adminStatus(): Promise<AdminStatus> {
    requireNative();
    return invoke('admin_status');
  },
  async adminContent(): Promise<AdminContent> {
    requireNative();
    return invoke('admin_content');
  },
  async adminAdmins(): Promise<AdminGrantList> {
    requireNative();
    return invoke('admin_admins');
  },
  async adminBind(studentNo: string): Promise<void> {
    requireNative();
    return invoke('admin_bind', { studentNo });
  },
  async adminUnbind(stuId: string): Promise<void> {
    requireNative();
    return invoke('admin_unbind', { stuId });
  },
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
  async refreshTextbookSession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_textbook_session');
  },
  async refreshCouponSession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_coupon_session');
  },
  async refreshPortalSession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_portal_session');
  },
  async refreshFitnessSession(): Promise<boolean> {
    requireNative();
    return invoke('refresh_fitness_session');
  },
  // Native campus authentication and local account management.
  async accounts(): Promise<CampusAccountList> {
    requireNative();
    return invoke('list_accounts');
  },
  async startAccountLogin(degree: CampusDegree, requestId: string): Promise<CampusLogin> {
    requireNative();
    return invoke('start_account_login', { degree, requestId });
  },
  async advanceAccountLogin(flowId: string, action: CampusLoginAction): Promise<CampusLogin> {
    requireNative();
    return invoke('advance_account_login', { flowId, action });
  },
  async accountLoginState(flowId: string): Promise<CampusLogin> {
    requireNative();
    return invoke('account_login_state', { flowId });
  },
  async forgetAccountPassword(accountId: string): Promise<void> {
    requireNative();
    return invoke('forget_account_password', { accountId });
  },
  async accountLoginCaptcha(flowId: string): Promise<string> {
    requireNative();
    return invoke('account_login_captcha', { flowId });
  },
  async accountLoginQr(flowId: string): Promise<string> {
    requireNative();
    return invoke('account_login_qr', { flowId });
  },
  async cancelAccountLogin(flowId: string): Promise<void> {
    requireNative();
    return invoke('cancel_account_login', { flowId });
  },
  async switchAccount(accountId: string): Promise<void> {
    requireNative();
    return invoke('switch_account', { accountId });
  },
  async removeAccount(accountId: string): Promise<void> {
    requireNative();
    return invoke('remove_account', { accountId });
  },
  async setAccountAvatar(accountId: string): Promise<CampusAccount | null> {
    requireNative();
    const path = await open({
      multiple: false,
      directory: false,
      title: '选择账号头像',
      filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }],
    });
    if (!path) return null;
    return invoke('set_account_avatar', { accountId, path });
  },
  async clearAccountAvatar(accountId: string): Promise<CampusAccount> {
    requireNative();
    return invoke('set_account_avatar', { accountId, path: null });
  },
  async logout(): Promise<void> {
    requireNative();
    await invoke('logout');
  },
  async saveKey(key: string): Promise<void> {
    requireNative();
    await invoke('save_api_key', { key });
  },
  async timetable(pluginId: string): Promise<Timetable> {
    requireNative();
    return invoke('query_timetable', { pluginId });
  },
  /** Applies one local edit and returns the merged timetable to show. */
  async editTimetable(request: TimetableEdit): Promise<Timetable> {
    requireNative();
    return invoke('edit_timetable', { request });
  },
  async openUrl(url: string): Promise<void> {
    requireNative();
    return invoke('open_external', { url });
  },
  async mcpServers(): Promise<McpServer[]> {
    requireNative();
    return invoke('list_mcp_servers');
  },
  async saveMcpServer(input: {
    id: string | null;
    name: string;
    transport: McpTransport;
  }): Promise<string> {
    requireNative();
    return invoke('save_mcp_server', { input });
  },
  async removeMcpServer(id: string): Promise<void> {
    requireNative();
    return invoke('remove_mcp_server', { id });
  },
  async setMcpEnabled(id: string, enabled: boolean): Promise<void> {
    requireNative();
    return invoke('set_mcp_server_enabled', { id, enabled });
  },
  async probeMcpServer(id: string): Promise<McpTool[]> {
    requireNative();
    return invoke('probe_mcp_server', { id });
  },
  async onAuth(callback: (event: AuthEvent) => void): Promise<() => void> {
    requireNative();
    return listen<AuthEvent>('campus-auth', (e) => callback(e.payload));
  },
  async agentList(): Promise<AgentSummary[]> {
    requireNative();
    return invoke('agent_list');
  },
  async agentGet(id: string): Promise<AgentConversation> {
    requireNative();
    return invoke('agent_get', { id });
  },
  async agentNew(workspaceId: string | null = null): Promise<AgentConversation> {
    requireNative();
    return invoke('agent_new', { workspaceId });
  },
  async agentLastOpened(): Promise<string | null> {
    requireNative();
    return invoke('agent_last_opened');
  },
  async agentSetLastOpened(id: string | null): Promise<void> {
    requireNative();
    return invoke('agent_set_last_opened', { id });
  },
  async agentWorkspaces(): Promise<AgentWorkspace[]> {
    requireNative();
    return invoke('agent_workspaces');
  },
  async agentSetWorkspace(id: string, workspaceId: string | null): Promise<void> {
    requireNative();
    return invoke('agent_set_workspace', { id, workspaceId });
  },
  async agentCreateWorkspace(name: string): Promise<AgentWorkspace> {
    requireNative();
    return invoke('agent_create_workspace', { name });
  },
  async agentDelete(id: string): Promise<void> {
    requireNative();
    return invoke('agent_delete', { id });
  },
  async agentRename(id: string, title: string): Promise<void> {
    requireNative();
    return invoke('agent_rename', { id, title });
  },
  async agentSend(input: {
    conversationId: string;
    requestId: string;
    content: string;
    providerId: string | null;
    model: string | null;
    skillIds: string[];
  }): Promise<void> {
    requireNative();
    return invoke('agent_send', { input });
  },
  async agentPresets(): Promise<AgentPresets> {
    requireNative();
    return invoke('agent_presets');
  },
  async agentSavePreset(input: AgentPresetInput): Promise<string> {
    requireNative();
    return invoke('agent_save_preset', { input });
  },
  async agentRemovePreset(kind: AgentPresetKind, id: string): Promise<void> {
    requireNative();
    return invoke('agent_remove_preset', { kind, id });
  },
  async agentMemories(): Promise<AgentMemory[]> {
    requireNative();
    return invoke('agent_memories');
  },
  async agentSaveMemory(id: string | null, content: string): Promise<AgentMemory> {
    requireNative();
    return invoke('agent_save_memory', { id, content });
  },
  async agentRemoveMemory(id: string): Promise<void> {
    requireNative();
    return invoke('agent_remove_memory', { id });
  },
  async agentSetRole(id: string, roleId: string | null): Promise<void> {
    requireNative();
    return invoke('agent_set_role', { id, roleId });
  },
  async agentPin(id: string, pinned: boolean): Promise<void> {
    requireNative();
    return invoke('agent_pin', { id, pinned });
  },
  async agentCancel(requestId: string): Promise<void> {
    requireNative();
    return invoke('agent_cancel', { requestId });
  },
  async agentTools(): Promise<AgentToolInfo[]> {
    requireNative();
    return invoke('agent_tools');
  },
  async exposeStatus(): Promise<ExposeStatus> {
    requireNative();
    return invoke('expose_status');
  },
  async exposeTools(): Promise<ExposeTool[]> {
    requireNative();
    return invoke('expose_tools');
  },
  async setExposeEnabled(enabled: boolean): Promise<ExposeStatus> {
    requireNative();
    return invoke('expose_set_enabled', { enabled });
  },
  async setExposePort(port: number): Promise<ExposeStatus> {
    requireNative();
    return invoke('expose_set_port', { port });
  },
  async probeExpose(): Promise<void> {
    requireNative();
    return invoke('expose_probe');
  },
  async onAgent(callback: (event: AgentEvent) => void): Promise<() => void> {
    requireNative();
    return listen<AgentEvent>('agent-event', (e) => callback(e.payload));
  },
  async notices(channel: string, limit: number): Promise<CampusNoticeBoard> {
    requireNative();
    return invoke('campus_notices', { channel, limit });
  },
  async petView(): Promise<PetDesktopView> {
    requireNative();
    return invoke('pet_view');
  },
  async petRestore(): Promise<void> {
    requireNative();
    return invoke('pet_restore');
  },
  async petOpenSettings(): Promise<void> {
    requireNative();
    return invoke('pet_open_settings');
  },
  async petSetBarHidden(hidden: boolean): Promise<PetDesktopView> {
    requireNative();
    return invoke('pet_set_bar_hidden', { hidden });
  },
  async petPreview(): Promise<void> {
    requireNative();
    return invoke('pet_preview');
  },
  async petPushNotification(source: string, text: string, key?: string): Promise<void> {
    requireNative();
    return invoke('pet_push_notification', { source, text, key: key ?? null });
  },
  async onPetNotifications(callback: () => void): Promise<() => void> {
    requireNative();
    return listen('pet-notifications', () => callback());
  },
  async onPetSettings(callback: () => void): Promise<() => void> {
    requireNative();
    return listen('pet-settings', () => callback());
  },
  async onPetOpenSettings(callback: () => void): Promise<() => void> {
    requireNative();
    return listen('pet-open-settings', () => callback());
  },
};

function requireNative(): void {
  if (!native) throw new Error('请从 XJTU Launcher 桌面应用打开。');
}
