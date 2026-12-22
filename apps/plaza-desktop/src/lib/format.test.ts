// SPDX-License-Identifier: AGPL-3.0-only
import { describe, expect, it } from 'vitest';
import {
  baseName, canEdit, canManage, deviceStatus, entryStatus, errorMessage, eventSentence, expiresIn,
  folderProblem, folderStatus, formatSize, leaseSentence, relativeTime, roleName, scopeSentence,
} from './format';
import type { DeviceSummary, Entry, FolderSummary, PlazaEvent } from './types';

const folder = (o: Partial<FolderSummary> = {}): FolderSummary => ({
  id: 'f1', label: 'Photos', path: '/p', kind: 'send_receive', write_mode: 'open', role: 'owner', state: 'idle',
  local_files: 1, global_files: 1, global_bytes: 1, need_files: 0, need_bytes: 0, conflicts: 0, members: 1,
  devices_connected: 0, paused: false, last_error: null, ...o,
});

describe('folderStatus', () => {
  it.each([
    [{}, 'Up to date', 'ok'],
    [{ paused: true }, 'Paused', 'idle'],
    [{ state: 'paused' }, 'Paused', 'idle'],
    [{ state: 'error' }, 'Needs attention', 'error'],
    [{ state: 'scanning' }, 'Checking for changes', 'busy'],
    [{ state: 'syncing', need_files: 3 }, 'Syncing 3 files', 'busy'],
    [{ state: 'syncing', need_files: 1 }, 'Syncing 1 file', 'busy'],
    [{ state: 'syncing' }, 'Syncing', 'busy'],
    [{ conflicts: 2 }, '2 files with two versions', 'warn'],
    [{ need_files: 4 }, 'Waiting to sync 4 files', 'warn'],
  ] as [Partial<FolderSummary>, string, string][])('%j', (o, text, tone) => {
    expect(folderStatus(folder(o))).toEqual({ text, tone });
  });

  it('explains problems in plain words', () => {
    expect(folderProblem(folder())).toBeNull();
    expect(folderProblem(folder({ state: 'error', last_error: 'No space left on device' }))).toBe('This computer is out of disk space.');
    expect(folderProblem(folder({ state: 'error', last_error: 'x' }))).toMatch(/keep trying/);
  });
});

describe('roles', () => {
  it('names every role', () => {
    expect(roleName('owner')).toBe('Owner');
    expect(roleName('manager')).toBe('Can manage');
    expect(roleName('editor')).toBe('Can edit');
    expect(roleName('viewer')).toBe('Can view');
  });
  it('knows who may edit and manage', () => {
    expect(['owner', 'manager', 'editor', 'viewer'].map((r) => canEdit(r as never))).toEqual([true, true, true, false]);
    expect(['owner', 'manager', 'editor', 'viewer'].map((r) => canManage(r as never))).toEqual([true, true, false, false]);
  });
});

describe('files', () => {
  const entry = (o: Partial<Entry> = {}): Entry => ({
    name: 'a.txt', path: 'a.txt', kind: 'file', size: 1, modified: 1, available: true, conflict: false, lease: null, ...o,
  });
  it('describes sync status', () => {
    expect(entryStatus(entry()).text).toBe('Up to date');
    expect(entryStatus(entry({ available: false })).text).toBe('Not downloaded yet');
    expect(entryStatus(entry({ conflict: true })).text).toBe('Two versions');
    expect(entryStatus(entry({ kind: 'directory' })).text).toBe('');
  });
  it('says who is editing', () => {
    expect(leaseSentence(entry())).toBeNull();
    expect(leaseSentence(entry({ lease: { holder_device: 'd', holder_name: 'Ada', me: false, epoch: 1 } }))).toBe('Ada is editing this file');
    expect(leaseSentence(entry({ lease: { holder_device: 'd', holder_name: 'Ada', me: true, epoch: 1 } }))).toBe('You are editing this file');
  });
});

describe('sizes and times', () => {
  it('formats sizes', () => {
    expect(formatSize(0)).toBe('0 bytes');
    expect(formatSize(1)).toBe('1 byte');
    expect(formatSize(999)).toBe('999 bytes');
    expect(formatSize(2048)).toBe('2.0 KB');
    expect(formatSize(1_500_000)).toBe('1.5 MB');
    expect(formatSize(250_000_000)).toBe('250 MB');
    expect(formatSize(3_000_000_000)).toBe('3 GB');
  });
  it('formats relative times', () => {
    const now = 1_000_000;
    expect(relativeTime(0, now)).toBe('Never');
    expect(relativeTime(now - 3, now)).toBe('Just now');
    expect(relativeTime(now - 30, now)).toBe('30 seconds ago');
    expect(relativeTime(now - 60, now)).toBe('1 minute ago');
    expect(relativeTime(now - 300, now)).toBe('5 minutes ago');
    expect(relativeTime(now - 3600, now)).toBe('1 hour ago');
    expect(relativeTime(now - 7200, now)).toBe('2 hours ago');
    expect(relativeTime(now - 86400, now)).toBe('Yesterday');
    expect(relativeTime(now - 3 * 86400, now)).toBe('3 days ago');
  });
  it('formats expiry', () => {
    expect(expiresIn(0, 100)).toBe('Does not expire');
    expect(expiresIn(50, 100)).toBe('Expired');
    expect(expiresIn(100 + 600, 100)).toBe('Expires in 10 minutes');
    expect(expiresIn(100 + 7200, 100)).toBe('Expires in 2 hours');
    expect(expiresIn(100 + 5 * 86400, 100)).toBe('Expires in 5 days');
  });
});

describe('words about things', () => {
  it('uses file names, not paths', () => {
    expect(baseName('a/b/c.txt')).toBe('c.txt');
    expect(scopeSentence('Photos', '')).toBe('the folder "Photos"');
    expect(scopeSentence('Photos', 'trip/a.jpg')).toBe('the file or folder "a.jpg" in Photos');
  });
  it('describes devices', () => {
    const d = (o: Partial<DeviceSummary>): DeviceSummary => ({ id: 'd', name: 'n', persona_id: 'p', persona_name: 'P', connected: false, addresses: [], last_seen: 0, mine: true, ...o });
    expect(deviceStatus(d({ connected: true }), 100).text).toBe('Connected');
    expect(deviceStatus(d({}), 100).text).toBe('Not connected yet');
    expect(deviceStatus(d({ last_seen: 40 }), 100).text).toBe('Last seen 1 minute ago');
  });
  it('maps error codes to sentences', () => {
    for (const code of ['network', 'unauthorized', 'forbidden', 'not_found', 'conflict', 'unavailable', 'bad_request', 'internal']) {
      expect(errorMessage({ code })).not.toBe('');
    }
    expect(errorMessage(new Error('x'))).toBe('Something went wrong. Please try again.');
    expect(errorMessage({ code: 'conflict' })).toMatch(/Someone else/);
  });
});

describe('eventSentence', () => {
  const ctx = {
    folders: [{ id: 'f1', label: 'Photos' }],
    devices: [{ id: 'd1', name: "Bo's phone", mine: false }, { id: 'd2', name: 'Studio Mac', mine: true }],
  };
  const e = (kind: string, data: Record<string, unknown> = {}, folderId: string | null = 'f1'): PlazaEvent => ({ seq: 1, time: 1, kind, folder: folderId, data });
  it.each([
    [e('folder_state', { state: 'idle' }), 'Photos is up to date'],
    [e('folder_state', { state: 'syncing' }), 'Photos started syncing'],
    [e('folder_state', { state: 'scanning' }), 'Photos is checking for changes'],
    [e('folder_state', { state: 'paused' }), 'Photos was paused'],
    [e('folder_state', { state: 'error' }), 'Photos needs attention'],
    [e('folder_state', { state: 'idle' }, null), 'A folder is up to date'],
    [e('file_synced', { path: 'trip/a.jpg', action: 'updated' }), 'a.jpg was updated in Photos'],
    [e('file_synced', { path: 'trip/a.jpg', action: 'deleted' }), 'a.jpg was deleted in Photos'],
    [e('conflict', { path: 'a.jpg', copy: 'a (conflict).jpg' }), 'a.jpg was changed in two places at once in Photos. Both versions were kept.'],
    [e('device_connected', { device: 'd1' }), "Bo's phone connected"],
    [e('device_connected', { device: 'd2' }), 'Your device Studio Mac connected'],
    [e('device_disconnected', { device: 'd1' }), "Bo's phone went offline"],
    [e('device_disconnected', { device: 'zz' }), 'A device went offline'],
    [e('share_changed'), 'Sharing changed in Photos'],
    [e('lease_changed', { path: 'a.txt', holder: 'd1' }), "Bo's phone started editing a.txt in Photos"],
    [e('lease_changed', { path: 'a.txt', holder: '' }), 'a.txt is no longer being edited in Photos'],
    [e('error', { message: 'disk full' }), 'Problem: disk full'],
    [e('error'), 'Something went wrong'],
  ])('%j', (event, text) => {
    expect(eventSentence(event, ctx)).toBe(text);
  });
  it('skips unknown kinds and states', () => {
    expect(eventSentence(e('brand_new'), ctx)).toBeNull();
    expect(eventSentence(e('folder_state', { state: 'weird' }), ctx)).toBeNull();
    expect(eventSentence(e('file_synced', {}), ctx)).toBeNull();
  });
  it('never shows device ids or full paths', () => {
    const s = eventSentence(e('device_connected', { device: 'ABCD-EFGH' }), ctx)!;
    expect(s).not.toContain('ABCD');
    expect(eventSentence(e('file_synced', { path: 'secret/dir/a.txt', action: 'updated' }), ctx)).not.toContain('secret');
  });
});
