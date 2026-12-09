import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  AccountStatus,
  AuthEvent,
  CampusAccount,
  CampusAccountList,
  CampusDegree,
  CampusLogin,
  CampusLoginAction,
  NetworkCheck,
} from '../../types';
import { requireNative } from './core';

export const accountsBridge = {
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
  async onAuth(callback: (event: AuthEvent) => void): Promise<() => void> {
    requireNative();
    return listen<AuthEvent>('campus-auth', (e) => callback(e.payload));
  },
};
