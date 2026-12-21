import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { mockInvoke, mockListen, mockOpenDialog, mockSaveDialog } from '../mock/mock';

/** True when the UI runs against the in-browser mock backend (VITE_MOCK=1). */
export const IS_MOCK = import.meta.env.VITE_MOCK === '1';

export class ApiError extends Error {
  code: string;
  constructor(code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
  }
}

export function toApiError(err: unknown): ApiError {
  if (err instanceof ApiError) return err;
  if (err && typeof err === 'object') {
    const e = err as { code?: unknown; message?: unknown };
    if (typeof e.message === 'string') {
      return new ApiError(typeof e.code === 'string' ? e.code : 'error', e.message);
    }
  }
  if (typeof err === 'string') return new ApiError('error', err);
  return new ApiError('error', 'Unexpected error');
}

/** Invoke a Tauri command (or the mock implementation). Typed per domain module. */
export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (IS_MOCK) {
    await mockDelay();
    return mockInvoke(cmd, args) as Promise<T>;
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    throw toApiError(err);
  }
}

/** Subscribe to a backend event. */
export async function on<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  if (IS_MOCK) return mockListen(event, (payload) => handler(payload as T));
  return listen<T>(event, (e) => handler(e.payload));
}

function mockDelay(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 90 + Math.random() * 120));
}

/** Native open-file dialog. Returns null when cancelled. */
export async function pickFile(opts: {
  title?: string;
  filters?: { name: string; extensions: string[] }[];
}): Promise<string | null> {
  if (IS_MOCK) return mockOpenDialog(opts.filters);
  const { open } = await import('@tauri-apps/plugin-dialog');
  const result = await open({ multiple: false, directory: false, title: opts.title, filters: opts.filters });
  return typeof result === 'string' ? result : null;
}

/** Native open-folder dialog. Returns null when cancelled. */
export async function pickFolder(title?: string): Promise<string | null> {
  if (IS_MOCK) return '/mock/instances/PrismInstance';
  const { open } = await import('@tauri-apps/plugin-dialog');
  const result = await open({ multiple: false, directory: true, title });
  return typeof result === 'string' ? result : null;
}

/** Native save-file dialog. Returns null when cancelled. */
export async function pickSavePath(opts: {
  title?: string;
  defaultPath?: string;
  filters?: { name: string; extensions: string[] }[];
}): Promise<string | null> {
  if (IS_MOCK) return mockSaveDialog(opts.defaultPath);
  const { save } = await import('@tauri-apps/plugin-dialog');
  return await save({ title: opts.title, defaultPath: opts.defaultPath, filters: opts.filters });
}

/** Copy text to the clipboard. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand('copy');
      ta.remove();
      return ok;
    } catch {
      return false;
    }
  }
}
