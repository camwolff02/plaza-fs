// SPDX-License-Identifier: AGPL-3.0-only
import { type Client, createClient, runEventLoop } from '../api';
import { errorMessage } from '../format';
import { getConnection } from '../platform';
import type { DeviceSummary, FolderSummary, PlazaEvent, System } from '../types';

export type Selection =
  | { kind: 'folder'; id: string }
  | { kind: 'devices' }
  | { kind: 'activity' }
  | { kind: 'shared' };

export type SheetState =
  | { kind: 'none' }
  | { kind: 'join' }
  | { kind: 'share'; folderId: string; path: string; name: string };

const MAX_EVENTS = 200;
const SKIPPED_KEY = 'plaza.onboarding.skipped';

export class AppState {
  client = $state<Client | null>(null);
  system = $state<System | null>(null);
  folders = $state<FolderSummary[]>([]);
  devices = $state<DeviceSummary[]>([]);
  events = $state<PlazaEvent[]>([]);
  selection = $state<Selection>({ kind: 'activity' });
  sheet = $state<SheetState>({ kind: 'none' });
  loaded = $state(false);
  online = $state(true);
  startError = $state<string | null>(null);
  notice = $state<string | null>(null);
  skippedOnboarding = $state(false);
  /** Bumped on every event, so open views know to reload their own data. */
  tick = $state(0);

  private abort: AbortController | null = null;
  private refreshTimer: ReturnType<typeof setTimeout> | null = null;

  get needsOnboarding(): boolean {
    if (!this.system) return false;
    if (!this.system.display_name.trim()) return true;
    return this.folders.length === 0 && !this.skippedOnboarding;
  }

  get ownFolders(): FolderSummary[] {
    return this.folders.filter((f) => f.role === 'owner');
  }

  get sharedFolders(): FolderSummary[] {
    return this.folders.filter((f) => f.role !== 'owner');
  }

  get selectedFolder(): FolderSummary | undefined {
    return this.selection.kind === 'folder'
      ? this.folders.find((f) => f.id === (this.selection as { id: string }).id)
      : undefined;
  }

  async start(clientOverride?: Client): Promise<void> {
    this.skippedOnboarding = localStorage.getItem(SKIPPED_KEY) === '1';
    try {
      this.client = clientOverride ?? createClient(await getConnection());
      await this.refresh();
    } catch (e) {
      this.startError = errorMessage(e);
      this.loaded = true;
      return;
    }
    this.loaded = true;
    if (this.folders.length > 0) this.selection = { kind: 'folder', id: this.folders[0].id };
    this.abort = new AbortController();
    void runEventLoop(this.client, {
      signal: this.abort.signal,
      onEvents: (events) => this.onEvents(events),
      onStatus: (online) => {
        this.online = online;
        if (online) this.scheduleRefresh();
      },
    });
  }

  stop(): void {
    this.abort?.abort();
    if (this.refreshTimer) clearTimeout(this.refreshTimer);
  }

  async refresh(): Promise<void> {
    const c = this.client;
    if (!c) return;
    const [system, folders, devices] = await Promise.all([c.system(), c.folders(), c.devices()]);
    this.system = system;
    this.folders = folders;
    this.devices = devices;
  }

  private onEvents(events: PlazaEvent[]): void {
    this.events = [...events.slice().reverse(), ...this.events].slice(0, MAX_EVENTS);
    this.tick += 1;
    this.scheduleRefresh();
  }

  private scheduleRefresh(): void {
    if (this.refreshTimer) return;
    this.refreshTimer = setTimeout(() => {
      this.refreshTimer = null;
      this.refresh().catch(() => {});
    }, 250);
  }

  select(s: Selection): void {
    this.selection = s;
  }

  skipOnboarding(): void {
    localStorage.setItem(SKIPPED_KEY, '1');
    this.skippedOnboarding = true;
  }

  openShare(folderId: string, name: string, path = ''): void {
    this.sheet = { kind: 'share', folderId, path, name };
  }

  openJoin(): void {
    this.sheet = { kind: 'join' };
  }

  closeSheet(): void {
    this.sheet = { kind: 'none' };
  }

  say(message: string): void {
    this.notice = message;
    setTimeout(() => {
      if (this.notice === message) this.notice = null;
    }, 5000);
  }

  fail(e: unknown): void {
    this.say(errorMessage(e));
  }
}

export const app = new AppState();
