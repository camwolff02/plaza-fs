// SPDX-License-Identifier: AGPL-3.0-only
// Object shapes of the Plaza Control API, version 1 (spec/control-v1.md, section 2).

export type Role = 'owner' | 'manager' | 'editor' | 'viewer';
export type InviteRole = 'manager' | 'editor' | 'viewer';
export type FolderKind = 'send_receive' | 'send_only' | 'receive_only' | 'on_demand';
export type WriteMode = 'open' | 'leased';
export type FolderState = 'idle' | 'scanning' | 'syncing' | 'paused' | 'error';

export interface System {
  device_id: string;
  device_name: string;
  persona_id: string;
  display_name: string;
  version: string;
  release_number: number;
  addresses: string[];
  uptime_s: number;
  fleet_enabled: boolean;
}

export interface FolderSummary {
  id: string;
  label: string;
  path: string;
  kind: FolderKind;
  write_mode: WriteMode;
  role: Role;
  state: FolderState;
  local_files: number;
  global_files: number;
  global_bytes: number;
  need_files: number;
  need_bytes: number;
  conflicts: number;
  members: number;
  devices_connected: number;
  paused: boolean;
  last_error: string | null;
}

export interface Member {
  persona_id: string;
  display_name: string;
  role: Role;
  path_prefix: string;
  op_id: string;
  expires_at: number;
  invite: boolean;
  me: boolean;
}

export interface Lease {
  holder_device: string;
  holder_name: string;
  me: boolean;
  epoch: number;
}

export interface Entry {
  name: string;
  path: string;
  kind: 'file' | 'directory' | 'symlink';
  size: number;
  modified: number;
  available: boolean;
  conflict: boolean;
  lease: Lease | null;
}

export interface DeviceSummary {
  id: string;
  name: string;
  persona_id: string;
  persona_name: string;
  connected: boolean;
  addresses: string[];
  last_seen: number;
  mine: boolean;
}

/** `GET /v1/folders/{id}`: a summary plus the member and device lists. */
export type FolderDetails = Omit<FolderSummary, 'members'> & {
  members: Member[];
  devices: DeviceSummary[];
};

export interface PlazaEvent {
  seq: number;
  time: number;
  kind: string;
  folder: string | null;
  data: Record<string, unknown>;
}

export interface ShareRequest {
  role: InviteRole;
  path_prefix?: string;
  expires_at?: number;
  persona_id?: string;
}

export interface ShareResult {
  op_id: string;
  invitation?: string;
}

export interface InvitationInfo {
  folder_label: string;
  inviter_name: string;
  inviter_device: string;
  role: Role;
  path_prefix: string;
  expires_at: number;
}

export interface VersionInfo {
  id: string;
  saved_at: number;
  size: number;
}

export interface LinkCode {
  code: string;
  expires_at: number;
}

export interface Telemetry {
  counters: Record<string, number>;
  recent_errors: PlazaEvent[];
  events: PlazaEvent[];
}
