import { call } from './ipc';
import type { Account, DeviceCodeInfo, DeviceLoginStatus } from './types';

export interface AccountsOverview {
  accounts: Account[];
  offlineUnlocked: boolean;
  devOfflineUnlock: boolean;
  offlineVerifiedAt: string | null;
}

export const accountsOverview = () => call<AccountsOverview>('accounts_overview');
export const msLoginStart = () => call<DeviceCodeInfo>('ms_login_start');
export const msLoginPoll = (deviceCode: string) =>
  call<DeviceLoginStatus>('ms_login_poll', { deviceCode });
export const addOfflineAccount = (username: string) =>
  call<Account>('add_offline_account', { username });
export const renameOfflineAccount = (id: string, username: string) =>
  call<Account>('rename_offline_account', { id, username });
export const setOfflineSkin = (id: string, skinPath: string | null) =>
  call<Account>('set_offline_skin', { id, skinPath });
export const refreshAccount = (id: string) => call<Account>('refresh_account', { id });
export const removeAccount = (id: string) => call<void>('remove_account', { id });
