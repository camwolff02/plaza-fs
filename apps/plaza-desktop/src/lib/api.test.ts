// SPDX-License-Identifier: AGPL-3.0-only
import { describe, expect, it, vi } from 'vitest';
import { ApiError, createClient, defaultBackoff, runEventLoop, type FetchLike } from './api';
import type { PlazaEvent } from './types';

interface Call {
  url: string;
  init: RequestInit;
}

function fake(status: number, body?: unknown) {
  const calls: Call[] = [];
  const fetch: FetchLike = async (url, init) => {
    calls.push({ url, init: init ?? {} });
    return new Response(body === undefined ? null : JSON.stringify(body), { status });
  };
  return { calls, client: createClient({ url: 'http://127.0.0.1:5000/', token: 'tok', fetch }) };
}

describe('request shapes', () => {
  it('sends the bearer token and no trailing slash', async () => {
    const { calls, client } = fake(200, { device_name: 'x' });
    await client.system();
    expect(calls[0].url).toBe('http://127.0.0.1:5000/v1/system');
    expect(calls[0].init.method).toBe('GET');
    expect((calls[0].init.headers as Record<string, string>).Authorization).toBe('Bearer tok');
  });

  it('does not send the token to /healthz', async () => {
    const { calls, client } = fake(200, { ok: true });
    expect(await client.health()).toBe(true);
    expect((calls[0].init.headers as Record<string, string>).Authorization).toBeUndefined();
  });

  it('PATCHes the system with a JSON body', async () => {
    const { calls, client } = fake(200, {});
    await client.patchSystem({ display_name: 'Ada' });
    expect(calls[0].init.method).toBe('PATCH');
    expect(calls[0].init.body).toBe('{"display_name":"Ada"}');
    expect((calls[0].init.headers as Record<string, string>)['Content-Type']).toBe('application/json');
  });

  it('creates, patches, deletes and rescans folders', async () => {
    const { calls, client } = fake(200, {});
    await client.createFolder({ label: 'Photos', path: '/p' });
    await client.patchFolder('abc', { paused: true });
    await client.rescan('abc');
    expect(calls.map((c) => `${c.init.method} ${c.url.replace('http://127.0.0.1:5000', '')}`)).toEqual([
      'POST /v1/folders',
      'PATCH /v1/folders/abc',
      'POST /v1/folders/abc/rescan',
    ]);
    expect(calls[0].init.body).toBe('{"label":"Photos","path":"/p"}');
    const del = fake(204);
    await del.client.deleteFolder('abc');
    expect(del.calls[0].init.method).toBe('DELETE');
  });

  it('shares, revokes, inspects and joins', async () => {
    const { calls, client } = fake(200, {});
    await client.share('f1', { role: 'editor', path_prefix: 'docs/a.txt' });
    await client.revoke('f1', 'op9');
    await client.inspectInvitation('inv');
    await client.join({ invitation: 'inv', path: '/x' });
    expect(calls.map((c) => c.url.replace('http://127.0.0.1:5000', ''))).toEqual([
      '/v1/folders/f1/share',
      '/v1/folders/f1/revoke',
      '/v1/invitations/inspect',
      '/v1/join',
    ]);
    expect(calls[0].init.body).toBe('{"role":"editor","path_prefix":"docs/a.txt"}');
    expect(calls[1].init.body).toBe('{"op_id":"op9"}');
    expect(calls[2].init.body).toBe('{"invitation":"inv"}');
  });

  it('encodes file paths in the query', async () => {
    const { calls, client } = fake(200, []);
    await client.files('f1', 'my docs/a&b');
    await client.files('f1');
    expect(calls[0].url).toBe('http://127.0.0.1:5000/v1/folders/f1/files?path=my%20docs%2Fa%26b');
    expect(calls[1].url).toBe('http://127.0.0.1:5000/v1/folders/f1/files?path=');
  });

  it('sends raw bytes for content writes and a lease body', async () => {
    const { calls, client } = fake(204);
    await client.putContent('f1', 'a.txt', new Uint8Array([1, 2]));
    await client.deleteContent('f1', 'a.txt');
    expect(calls[0].init.method).toBe('PUT');
    expect(calls[0].init.body).toBeInstanceOf(Uint8Array);
    expect((calls[0].init.headers as Record<string, string>)['Content-Type']).toBeUndefined();
    const lease = fake(200, { epoch: 1 });
    await lease.client.lease('f1', 'a.txt', 'acquire');
    expect(lease.calls[0].init.body).toBe('{"path":"a.txt","action":"acquire"}');
  });

  it('covers versions, devices and link endpoints', async () => {
    const { calls, client } = fake(200, []);
    await client.versions('f1', 'a.txt');
    await client.restoreVersion('f1', 'a.txt', 'v1');
    await client.devices();
    await client.linkCode();
    await client.link('123');
    await client.telemetry();
    await client.shutdown();
    expect(calls.map((c) => `${c.init.method} ${c.url.replace('http://127.0.0.1:5000', '')}`)).toEqual([
      'GET /v1/folders/f1/versions?path=a.txt',
      'POST /v1/folders/f1/versions/restore',
      'GET /v1/devices',
      'POST /v1/devices/link-code',
      'POST /v1/devices/link',
      'GET /v1/telemetry',
      'POST /v1/shutdown',
    ]);
    expect(calls[1].init.body).toBe('{"path":"a.txt","id":"v1"}');
    expect(calls[4].init.body).toBe('{"code":"123"}');
  });

  it('caps the events timeout at 60 seconds', async () => {
    const { calls, client } = fake(200, []);
    await client.events(7, 300);
    expect(calls[0].url).toBe('http://127.0.0.1:5000/v1/events?since=7&timeout=60');
  });
});

describe('error mapping', () => {
  it.each([
    [400, 'bad_request'],
    [401, 'unauthorized'],
    [403, 'forbidden'],
    [404, 'not_found'],
    [409, 'conflict'],
    [503, 'unavailable'],
    [500, 'internal'],
  ])('maps status %i without a body to %s', async (status, code) => {
    const { client } = fake(status);
    await expect(client.system()).rejects.toMatchObject({ status, code });
  });

  it('prefers the code and message in the body', async () => {
    const { client } = fake(409, { error: 'conflict', message: 'holder refused' });
    const err = await client.lease('f', 'a', 'acquire').catch((e) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err).toMatchObject({ status: 409, code: 'conflict', message: 'holder refused' });
  });

  it('maps a failed connection to a network error', async () => {
    const client = createClient({
      url: 'http://127.0.0.1:1',
      token: 't',
      fetch: async () => {
        throw new TypeError('failed');
      },
    });
    await expect(client.folders()).rejects.toMatchObject({ status: 0, code: 'network' });
  });
});

const ev = (seq: number): PlazaEvent => ({ seq, time: 1, kind: 'x', folder: null, data: {} });

describe('event loop', () => {
  it('advances since, backs off after failures and stops on abort', async () => {
    const ctl = new AbortController();
    const sinces: number[] = [];
    const sleeps: number[] = [];
    let n = 0;
    const events = vi.fn(async (since: number) => {
      sinces.push(since);
      n += 1;
      if (n === 1) return [ev(3), ev(5)];
      if (n === 2) throw new ApiError(0, 'network', 'down');
      if (n === 3) throw new ApiError(0, 'network', 'down');
      if (n === 4) return [ev(6)];
      ctl.abort();
      return [];
    });
    const got: number[] = [];
    const status: boolean[] = [];
    await runEventLoop({ events }, {
      signal: ctl.signal,
      onEvents: (es) => got.push(...es.map((e) => e.seq)),
      onStatus: (o) => status.push(o),
      sleep: async (ms) => void sleeps.push(ms),
    });
    expect(sinces).toEqual([0, 5, 5, 5, 6]);
    expect(got).toEqual([3, 5, 6]);
    expect(sleeps).toEqual([defaultBackoff(1), defaultBackoff(2)]);
    expect(status).toEqual([true, false, false, true]);
  });

  it('backs off exponentially up to a cap', () => {
    expect(defaultBackoff(1)).toBe(500);
    expect(defaultBackoff(3)).toBe(2000);
    expect(defaultBackoff(20)).toBe(15000);
  });
});
