import { invoke } from '@tauri-apps/api/core';
import type {
  AdminContent,
  AdminGrantList,
  AdminMe,
  AdminStatus,
  AdminTokenList,
  AdminUserPage,
  AgentSearchAnswer,
  AgentSearchStatus,
  CommunityAuthStatus,
  CommunityPackResponse,
  ForumMeta,
  ForumPost,
  ForumPostPage,
  ForumPostQuery,
  HttpPanelRefreshedProfile,
  HttpPanelRequestInput,
  HttpPanelResponse,
  HttpPanelStatus,
  LibraryDownload,
  LibraryFacets,
  LibraryFileLink,
  LibraryOverview,
  LibrarySearchPage,
  ResourceCatalog,
} from '../../types';
import { requireNative } from './core';

export const communityBridge = {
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
};
