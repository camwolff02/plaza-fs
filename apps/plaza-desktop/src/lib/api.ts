// SPDX-License-Identifier: AGPL-3.0-only
// Typed client for the Plaza Control API, version 1 (spec/control-v1.md).

import type {
  DeviceSummary,
  Entry,
  FolderDetails,
  FolderKind,
  FolderSummary,
  InvitationInfo,
  Lease,
  LinkCode,
  PlazaEvent,
  ShareRequest,
  ShareResult,
  System,
  Telemetry,
  VersionInfo,
  WriteMode,
} from './types';

export type ApiErrorCode =
  | 'bad_request'
  | 'unauthorized'
  | 'forbidden'
  | 'not_found'
  | 'conflict'
  | 'unavailable'
  | 'internal'
  | 'network';

/** An error answer from the node, or a failure to reach it (`status` 0, code `network`). */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: ApiErrorCode,
    message: string,
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

const STATUS_CODES: Record<number, ApiErrorCode> = {
  400: 'bad_request',
  401: 'unauthorized',
  403: 'forbidden',
  404: 'not_found',
  409: 'conflict',
  503: 'unavailable',
};

const KNOWN_CODES = new Set<string>([
  'bad_request',
  'unauthorized',
  'forbidden',
  'not_found',
  'conflict',
  'unavailable',
  'internal',
]);

export type FetchLike = (input: string, init?: RequestInit) => Promise<Response>;

export interface ClientOptions {
  url: string;
  token: string;
  /** Injectable for tests. Defaults to the global `fetch`. */
  fetch?: FetchLike;
}

type Query = Record<string, string | number | undefined>;

async function toError(res: Response): Promise<ApiError> {
  let code: ApiErrorCode = STATUS_CODES[res.status] ?? 'internal';
  let message = res.statusText || `Request failed with status ${res.status}`;
  try {
    const body = (await res.json()) as { error?: string; message?: string };
    if (body.error && KNOWN_CODES.has(body.error)) code = body.error as ApiErrorCode;
    if (body.message) message = body.message;
  } catch {
    // The body was not JSON; keep the status based values.
  }
  return new ApiError(res.status, code, message);
}

export function createClient(options: ClientOptions) {
  const base = options.url.replace(/\/+$/, '');
  const doFetch: FetchLike = options.fetch ?? ((input, init) => fetch(input, init));

  function target(path: string, query?: Query): string {
    const pairs = Object.entries(query ?? {}).filter(([, v]) => v !== undefined);
    if (pairs.length === 0) return base + path;
    const qs = pairs.map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(String(v))}`);
    return `${base}${path}?${qs.join('&')}`;
  }

  async function send(
    method: string,
    path: string,
    opts: { query?: Query; body?: unknown; raw?: BodyInit; signal?: AbortSignal; auth?: boolean } = {},
  ): Promise<Response> {
    const headers: Record<string, string> = {};
    if (opts.auth !== false) headers.Authorization = `Bearer ${options.token}`;
    let body: BodyInit | undefined;
    if (opts.raw !== undefined) {
      body = opts.raw;
    } else if (opts.body !== undefined) {
      headers['Content-Type'] = 'application/json';
      body = JSON.stringify(opts.body);
    }
    let res: Response;
    try {
      res = await doFetch(target(path, opts.query), { method, headers, body, signal: opts.signal });
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') throw e;
      throw new ApiError(0, 'network', 'Plaza is not reachable.');
    }
    if (!res.ok) throw await toError(res);
    return res;
  }

  async function json<T>(method: string, path: string, opts?: Parameters<typeof send>[2]): Promise<T> {
    const res = await send(method, path, opts);
    return (await res.json()) as T;
  }

  async function none(method: string, path: string, opts?: Parameters<typeof send>[2]): Promise<void> {
    await send(method, path, opts);
  }

  const f = (id: string) => `/v1/folders/${encodeURIComponent(id)}`;

  return {
    async health(): Promise<boolean> {
      const res = await send('GET', '/healthz', { auth: false });
      return ((await res.json()) as { ok: boolean }).ok === true;
    },
    system: () => json<System>('GET', '/v1/system'),
    patchSystem: (patch: { device_name?: string; display_name?: string }) =>
      json<System>('PATCH', '/v1/system', { body: patch }),

    folders: () => json<FolderSummary[]>('GET', '/v1/folders'),
    createFolder: (req: { label: string; path: string; kind?: FolderKind; write_mode?: WriteMode }) =>
      json<FolderSummary>('POST', '/v1/folders', { body: req }),
    folder: (id: string) => json<FolderDetails>('GET', f(id)),
    patchFolder: (id: string, patch: { paused?: boolean; kind?: FolderKind; versions_keep?: number }) =>
      json<FolderSummary>('PATCH', f(id), { body: patch }),
    deleteFolder: (id: string) => none('DELETE', f(id)),
    rescan: (id: string) => none('POST', `${f(id)}/rescan`),
    members: (id: string) => json<FolderDetails['members']>('GET', `${f(id)}/members`),
    share: (id: string, req: ShareRequest) => json<ShareResult>('POST', `${f(id)}/share`, { body: req }),
    revoke: (id: string, opId: string) => none('POST', `${f(id)}/revoke`, { body: { op_id: opId } }),

    inspectInvitation: (invitation: string) =>
      json<InvitationInfo>('POST', '/v1/invitations/inspect', { body: { invitation } }),
    join: (req: { invitation: string; path: string; kind?: FolderKind }) =>
      json<FolderSummary>('POST', '/v1/join', { body: req }),

    files: (id: string, path = '') => json<Entry[]>('GET', `${f(id)}/files`, { query: { path } }),
    async content(id: string, path: string): Promise<ArrayBuffer> {
      const res = await send('GET', `${f(id)}/content`, { query: { path } });
      return res.arrayBuffer();
    },
    putContent: (id: string, path: string, data: BodyInit) =>
      none('PUT', `${f(id)}/content`, { query: { path }, raw: data }),
    deleteContent: (id: string, path: string) => none('DELETE', `${f(id)}/content`, { query: { path } }),
    lease: (id: string, path: string, action: 'acquire' | 'release') =>
      json<Lease | null>('POST', `${f(id)}/lease`, { body: { path, action } }),
    versions: (id: string, path: string) => json<VersionInfo[]>('GET', `${f(id)}/versions`, { query: { path } }),
    restoreVersion: (id: string, path: string, versionId: string) =>
      none('POST', `${f(id)}/versions/restore`, { body: { path, id: versionId } }),

    devices: () => json<DeviceSummary[]>('GET', '/v1/devices'),
    linkCode: () => json<LinkCode>('POST', '/v1/devices/link-code'),
    link: (code: string) => json<System>('POST', '/v1/devices/link', { body: { code } }),

    events: (since: number, timeoutS: number, signal?: AbortSignal) =>
      json<PlazaEvent[]>('GET', '/v1/events', {
        query: { since, timeout: Math.min(60, Math.max(0, Math.floor(timeoutS))) },
        signal,
      }),
    telemetry: () => json<Telemetry>('GET', '/v1/telemetry'),
    shutdown: () => none('POST', '/v1/shutdown'),
  };
}

export type Client = ReturnType<typeof createClient>;

export interface EventLoopOptions {
  since?: number;
  timeoutS?: number;
  signal: AbortSignal;
  onEvents: (events: PlazaEvent[]) => void;
  /** Called with the failure and whether the node is reachable again after a success. */
  onStatus?: (online: boolean, error?: ApiError) => void;
  sleep?: (ms: number, signal: AbortSignal) => Promise<void>;
  /** Backoff in ms after the n-th failure in a row. */
  backoff?: (failures: number) => number;
}

export function defaultBackoff(failures: number): number {
  return Math.min(15_000, 500 * 2 ** Math.max(0, failures - 1));
}

function abortableSleep(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const t = setTimeout(done, ms);
    function done() {
      clearTimeout(t);
      signal.removeEventListener('abort', done);
      resolve();
    }
    signal.addEventListener('abort', done);
  });
}

/** Long-polls `GET /v1/events`, retrying with backoff, until `signal` aborts. */
export async function runEventLoop(client: Pick<Client, 'events'>, opts: EventLoopOptions): Promise<void> {
  let since = opts.since ?? 0;
  let failures = 0;
  const sleep = opts.sleep ?? abortableSleep;
  const backoff = opts.backoff ?? defaultBackoff;
  while (!opts.signal.aborted) {
    try {
      const events = await client.events(since, opts.timeoutS ?? 30, opts.signal);
      if (failures > 0 || events.length > 0) opts.onStatus?.(true);
      failures = 0;
      if (events.length > 0) {
        since = Math.max(since, ...events.map((e) => e.seq));
        opts.onEvents(events);
      }
    } catch (e) {
      if (opts.signal.aborted) return;
      failures += 1;
      opts.onStatus?.(false, e instanceof ApiError ? e : new ApiError(0, 'network', String(e)));
      await sleep(backoff(failures), opts.signal);
    }
  }
}
