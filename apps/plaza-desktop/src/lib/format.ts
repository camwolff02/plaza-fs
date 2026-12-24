// SPDX-License-Identifier: AGPL-3.0-only
// Plain-language helpers. Nothing here returns device ids, hashes or paths.

import type { DeviceSummary, Entry, FolderSummary, InviteRole, PlazaEvent, Role } from './types';

export const ROLE_NAMES: Record<Role, string> = {
  owner: 'Owner',
  manager: 'Can manage',
  editor: 'Can edit',
  viewer: 'Can view',
};

export const INVITE_ROLES: { role: InviteRole; name: string; hint: string }[] = [
  { role: 'viewer', name: 'Can view', hint: 'Can open and read files, but not change them.' },
  { role: 'editor', name: 'Can edit', hint: 'Can add, change and delete files.' },
  { role: 'manager', name: 'Can manage', hint: 'Can edit files and invite or remove people.' },
];

export function roleName(role: Role): string {
  return ROLE_NAMES[role] ?? 'Can view';
}

export function canEdit(role: Role): boolean {
  return role === 'owner' || role === 'manager' || role === 'editor';
}

export function canManage(role: Role): boolean {
  return role === 'owner' || role === 'manager';
}

export type Tone = 'ok' | 'busy' | 'warn' | 'error' | 'idle';

export interface Status {
  text: string;
  tone: Tone;
}

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** The one line shown under a folder name and next to its dot in the sidebar. */
export function folderStatus(f: FolderSummary): Status {
  if (f.paused || f.state === 'paused') return { text: 'Paused', tone: 'idle' };
  if (f.state === 'error') return { text: 'Needs attention', tone: 'error' };
  if (f.state === 'scanning') return { text: 'Checking for changes', tone: 'busy' };
  if (f.state === 'syncing') {
    return {
      text: f.need_files > 0 ? `Syncing ${plural(f.need_files, 'file')}` : 'Syncing',
      tone: 'busy',
    };
  }
  if (f.conflicts > 0) return { text: `${plural(f.conflicts, 'file')} with two versions`, tone: 'warn' };
  if (f.need_files > 0) {
    return { text: `Waiting to sync ${plural(f.need_files, 'file')}`, tone: 'warn' };
  }
  return { text: 'Up to date', tone: 'ok' };
}

/** A longer explanation for a folder in trouble, or null. */
export function folderProblem(f: FolderSummary): string | null {
  if (f.state !== 'error') return null;
  const e = (f.last_error ?? '').toLowerCase();
  if (e.includes('disk full') || e.includes('no space')) return 'This computer is out of disk space.';
  return 'Something went wrong while syncing. Plaza will keep trying.';
}

export function entryStatus(e: Entry): Status {
  if (e.kind === 'directory') return { text: '', tone: 'idle' };
  if (e.conflict) return { text: 'Two versions', tone: 'warn' };
  if (!e.available) return { text: 'Not downloaded yet', tone: 'busy' };
  return { text: 'Up to date', tone: 'ok' };
}

export function leaseSentence(e: Entry): string | null {
  if (!e.lease) return null;
  return e.lease.me ? 'You are editing this file' : `${e.lease.holder_name} is editing this file`;
}

export function formatSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} ${bytes === 1 ? 'byte' : 'bytes'}`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let v = bytes / 1000;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1000;
    i += 1;
  }
  return `${v >= 100 || Number.isInteger(v) ? Math.round(v) : v.toFixed(1)} ${units[i]}`;
}

/** `now` and `time` are unix seconds. */
export function relativeTime(time: number, now: number): string {
  const d = now - time;
  if (time <= 0) return 'Never';
  if (d < 10) return 'Just now';
  if (d < 60) return `${d} seconds ago`;
  const m = Math.floor(d / 60);
  if (m < 60) return m === 1 ? '1 minute ago' : `${m} minutes ago`;
  const h = Math.floor(m / 60);
  if (h < 24) return h === 1 ? '1 hour ago' : `${h} hours ago`;
  const days = Math.floor(h / 24);
  if (days === 1) return 'Yesterday';
  if (days < 7) return `${days} days ago`;
  return new Date(time * 1000).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' });
}

/** How long until `time`, for expiring invitations and link codes. */
export function expiresIn(time: number, now: number): string {
  const d = time - now;
  if (time <= 0) return 'Does not expire';
  if (d <= 0) return 'Expired';
  const m = Math.ceil(d / 60);
  if (m < 60) return `Expires in ${plural(m, 'minute')}`;
  const h = Math.round(m / 60);
  if (h < 48) return `Expires in ${plural(h, 'hour')}`;
  return `Expires in ${plural(Math.round(h / 24), 'day')}`;
}

export function baseName(path: string): string {
  const parts = path.split('/').filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

/** What an invitation covers, in words. */
export function scopeSentence(label: string, pathPrefix: string): string {
  return pathPrefix ? `the file or folder "${baseName(pathPrefix)}" in ${label}` : `the folder "${label}"`;
}

export function deviceStatus(d: DeviceSummary, now: number): Status {
  if (d.connected) return { text: 'Connected', tone: 'ok' };
  return { text: d.last_seen > 0 ? `Last seen ${relativeTime(d.last_seen, now).toLowerCase()}` : 'Not connected yet', tone: 'idle' };
}

export interface EventContext {
  folders: { id: string; label: string }[];
  devices: { id: string; name: string; mine: boolean }[];
}

function str(v: unknown): string {
  return typeof v === 'string' ? v : '';
}

/** One sentence for the activity list. Unknown kinds give null, so callers skip them. */
export function eventSentence(e: PlazaEvent, ctx: EventContext): string | null {
  const folder = ctx.folders.find((f) => f.id === e.folder)?.label;
  const inFolder = folder ? ` in ${folder}` : '';
  const file = baseName(str(e.data.path));
  switch (e.kind) {
    case 'folder_state': {
      const name = folder ?? 'A folder';
      switch (str(e.data.state)) {
        case 'idle':
          return `${name} is up to date`;
        case 'syncing':
          return `${name} started syncing`;
        case 'scanning':
          return `${name} is checking for changes`;
        case 'paused':
          return `${name} was paused`;
        case 'error':
          return `${name} needs attention`;
        default:
          return null;
      }
    }
    case 'file_synced':
      if (!file) return null;
      return str(e.data.action) === 'deleted' ? `${file} was deleted${inFolder}` : `${file} was updated${inFolder}`;
    case 'conflict':
      return file ? `${file} was changed in two places at once${inFolder}. Both versions were kept.` : null;
    case 'device_connected':
    case 'device_disconnected': {
      const d = ctx.devices.find((x) => x.id === str(e.data.device));
      const who = d ? (d.mine ? `Your device ${d.name}` : d.name) : 'A device';
      return e.kind === 'device_connected' ? `${who} connected` : `${who} went offline`;
    }
    case 'share_changed':
      return `Sharing changed${inFolder}`;
    case 'lease_changed': {
      const holder = str(e.data.holder);
      const d = ctx.devices.find((x) => x.id === holder);
      if (!file) return null;
      if (!holder) return `${file} is no longer being edited${inFolder}`;
      return `${d ? d.name : 'Someone'} started editing ${file}${inFolder}`;
    }
    case 'error':
      return str(e.data.message) ? `Problem: ${str(e.data.message)}` : 'Something went wrong';
    default:
      return null;
  }
}

/** Short message for a failed request, in plain words. */
export function errorMessage(e: unknown): string {
  const code = (e as { code?: string } | null)?.code;
  switch (code) {
    case 'network':
      return 'Plaza is not reachable. Check that it is running and try again.';
    case 'unauthorized':
      return 'Plaza did not accept this app. Restart Plaza and try again.';
    case 'forbidden':
      return 'You do not have permission to do that.';
    case 'not_found':
      return 'That item no longer exists.';
    case 'conflict':
      return 'Someone else is using this right now. Try again in a moment.';
    case 'unavailable':
      return 'None of your other devices have this file right now.';
    case 'bad_request':
      return 'That did not look right. Check what you typed and try again.';
    default:
      return 'Something went wrong. Please try again.';
  }
}
