// SPDX-License-Identifier: AGPL-3.0-only
// The thin seam between the UI and the desktop shell. In a plain browser (development
// against a real `plazad`) the same calls fall back to environment variables.

import { invoke } from '@tauri-apps/api/core';
import { homeDir, join } from '@tauri-apps/api/path';

export interface Connection {
  url: string;
  token: string;
}

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function getConnection(): Promise<Connection> {
  if (isTauri()) return invoke<Connection>('connection');
  const token = import.meta.env.VITE_PLAZA_TOKEN as string | undefined;
  const target = import.meta.env.VITE_PLAZA_URL as string | undefined;
  if (!token || !target) {
    throw new Error('Set VITE_PLAZA_URL and VITE_PLAZA_TOKEN to run against a node.');
  }
  // vite.config.ts proxies this prefix to VITE_PLAZA_URL.
  return { url: `${window.location.origin}/__plaza`, token };
}

export async function reveal(path: string): Promise<void> {
  if (isTauri()) await invoke('reveal', { path });
}

export async function pickFolder(defaultPath?: string): Promise<string | null> {
  if (!isTauri()) return window.prompt('Folder to use', defaultPath ?? '');
  return invoke<string | null>('pick_folder', { defaultPath: defaultPath ?? null });
}

/** `~/Plaza`, the place new folders are kept unless the person picks another. */
export async function defaultRoot(): Promise<string> {
  if (isTauri()) return join(await homeDir(), 'Plaza');
  return (import.meta.env.VITE_PLAZA_ROOT as string | undefined) ?? '~/Plaza';
}

export function joinPath(parent: string, name: string): string {
  return `${parent.replace(/[\\/]+$/, '')}/${name.replace(/[\\/]/g, '-')}`;
}

export function isMac(): boolean {
  return typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);
}
