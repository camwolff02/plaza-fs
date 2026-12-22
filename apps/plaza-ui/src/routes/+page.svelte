<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";

  type Status = { repositoryId: string; folder: string; files: number; peers: number; receiving: boolean; diagnosticsPath: string };
  type Peer = { deviceId: string; address: string };
  type DevStatus = { enabled: boolean; endpoint: string | null; publicKey: string | null; auto: boolean; currentFrontend: string | null; previousFrontend: string | null; availableVersion: string | null; appliedVersion: string | null; backendPending: boolean; currentExe: string; message: string | null };
  type CheckResult = { version: string; notes: string; frontend: boolean; backend: boolean; upToDate: boolean };
  let status = $state<Status | null>(null);
  let paired = $state<Peer[]>([]);
  let address = $state("");
  let identity = $state("");
  let selectedPeer = $state("");
  let notice = $state("Preparing this device…");
  let busy = $state(false);
  let syncRunning = $state(false);
  let devStatus = $state<DevStatus | null>(null);
  let devEndpoint = $state("");
  let devPublicKey = $state("");
  let devAuto = $state(false);
  let devNotice = $state("");
  let devResult = $state<CheckResult | null>(null);

  async function refresh(message = "Ready on this device.") {
    try {
      status = await invoke<Status>("status");
      paired = await invoke<Peer[]>("peers");
      selectedPeer ||= paired[0]?.address ?? "";
      notice = message;
    } catch (error) { notice = String(error); }
  }

  async function refreshDev() {
    try {
      const current = await invoke<DevStatus>("dev_status");
      devStatus = current;
      devEndpoint = current.endpoint ?? "";
      devPublicKey = current.publicKey ?? "";
      devAuto = current.auto;
    } catch { devStatus = null; }
  }

  async function saveDev() {
    busy = true;
    try {
      devStatus = await invoke<DevStatus>("dev_configure", { endpoint: devEndpoint, publicKey: devPublicKey, auto: devAuto });
      devNotice = "Development channel settings saved.";
    } catch (error) { devNotice = String(error); } finally { busy = false; }
  }

  async function devCheck() {
    busy = true; devResult = null;
    try { devResult = await invoke<CheckResult>("dev_check"); devNotice = devResult.upToDate ? `Up to date on ${devResult.version}.` : `Update ${devResult.version} available.`; await refreshDev(); }
    catch (error) { devNotice = `Check failed: ${String(error)}`; } finally { busy = false; }
  }

  async function devApply() {
    busy = true;
    try { const version = await invoke<string>("dev_apply"); devNotice = `Applied ${version}. Reload to see the new frontend.`; await refreshDev(); }
    catch (error) { devNotice = `Flash failed: ${String(error)}`; } finally { busy = false; }
  }

  async function devReload() {
    busy = true;
    try { await invoke("dev_reload"); devNotice = "Reloading."; await refreshDev(); }
    catch (error) { devNotice = `Reload failed: ${String(error)}`; } finally { busy = false; }
  }

  async function devRollback() {
    busy = true;
    try { const previous = await invoke<string | null>("dev_rollback"); devNotice = previous ? `Rolled back to ${previous}. Reload to see it.` : "Nothing to roll back."; await refreshDev(); }
    catch (error) { devNotice = `Rollback failed: ${String(error)}`; } finally { busy = false; }
  }

  async function chooseFolder() {
    const folder = await open({ directory: true, multiple: false, title: "Choose your Plaza sync folder" });
    if (!folder || Array.isArray(folder)) return;
    busy = true;
    try { await invoke("select_folder", { folder }); await refresh("Sync folder updated. Start receiving again if another device will sync now."); }
    catch (error) { notice = String(error); } finally { busy = false; }
  }

  async function startReceiving() {
    busy = true;
    try { identity = await invoke<string>("receiver_start"); await refresh("Ready to receive. Share your address with the other device."); }
    catch (error) { notice = String(error); } finally { busy = false; }
  }

  async function copyIdentity() {
    try { await navigator.clipboard.writeText(identity); notice = "Pairing address copied."; }
    catch (error) { notice = `Could not copy: ${String(error)}`; }
  }

  async function pair() {
    busy = true;
    try {
      await invoke("add_peer", { address });
      address = "";
      await startReceiving();
      await refresh("Device paired locally. Add this device on the other computer too, then sync.");
    } catch (error) { notice = String(error); } finally { busy = false; }
  }

  function syncFailureMessage(error: unknown): string {
    const details = String(error);
    const normalized = details.toLowerCase();
    const connectionLost = [
      "timed out",
      "timeout",
      "connection reset",
      "connection closed",
      "connection refused",
      "network is unreachable",
      "no route to host"
    ].some((phrase) => normalized.includes(phrase));

    if (connectionLost) {
      return "Couldn't reach the paired device. It may be offline or not ready to receive. Check your network and try again. Your pairing is still saved.";
    }

    return `Sync failed. Check that both devices are online and ready to receive. Details: ${details}`;
  }

  async function sync() {
    if (!selectedPeer) return;
    busy = true;
    syncRunning = true;
    notice = "Connecting to the paired device…";
    try {
      await invoke("sync_now", { address: selectedPeer });
      await refresh("Sync completed. Review the file count and any conflict copies in your folder.");
    } catch (error) {
      notice = syncFailureMessage(error);
    } finally {
      syncRunning = false;
      busy = false;
    }
  }

  refresh();
  refreshDev();
</script>

<svelte:head><meta name="description" content="Plaza local folder sync" /></svelte:head>

<main>
  <aside>
    <div class="mark">P</div><h1>Plaza</h1>
    <p class="eyebrow">THIS DEVICE</p>
    <nav><button class="active">Folder sync</button><button disabled>Activity</button></nav>
    <footer>Local first<br />No account required<br />No remote telemetry{#if devStatus}<br /><strong>Development build</strong>{/if}</footer>
  </aside>
  <section class="content">
    <header>
      <div><p class="eyebrow">YOUR SPACE</p><h2>Folder sync.</h2><p class="muted">Choose a folder, pair a device you trust, then sync on demand.</p></div>
      <button class="quiet" onclick={chooseFolder} disabled={busy}>Choose folder</button>
    </header>
    <div class="notice" role="status">{notice}</div>

    <div class="grid">
      <article>
        <div class="top"><div><p class="eyebrow">SYNC ROOT</p><h3>{status?.repositoryId ?? "Plaza"}</h3><p class="muted path">{status?.folder ?? "Preparing local folder…"}</p></div><span class:ready={status?.receiving} class="pill">● {status?.receiving ? "Receiving" : "Not receiving"}</span></div>
        <dl><div><dt>Files</dt><dd>{status?.files ?? "–"}</dd></div><div><dt>Paired devices</dt><dd>{status?.peers ?? "–"}</dd></div></dl>
        <p class="muted small">The default is a clearly visible <strong>Plaza</strong> folder in Documents. You can change it at any time.</p>
        <button onclick={startReceiving} disabled={busy}>{status?.receiving ? "Restart receiver" : "Ready to receive"}</button>
      </article>

      <article>
        <p class="eyebrow">PAIR A DEVICE</p><h3>Bring a trusted device in.</h3>
        <p class="muted">On both computers, choose “Ready to receive”, copy the shown address, then paste the other computer’s address here. Mutual pairing is required in this MVP.</p>
        <textarea bind:value={address} aria-label="Peer pairing address" placeholder="Paste the other device's Plaza address"></textarea>
        <div class="actions"><button onclick={pair} disabled={busy || !address}>Add device</button></div>
      </article>
    </div>

    <article class="identity">
      <p class="eyebrow">THIS DEVICE'S PAIRING ADDRESS</p>
      {#if identity}<code>{identity}</code><div class="actions"><button class="quiet" onclick={copyIdentity}>Copy address</button></div>{:else}<p class="muted">Choose “Ready to receive” to create and show a shareable address.</p>{/if}
    </article>

    <article class="sync">
      <p class="eyebrow">SYNC NOW</p><h3>Sync with a paired device.</h3>
      {#if paired.length}
        <label for="peer">Paired device</label><select id="peer" bind:value={selectedPeer}>{#each paired as peer}<option value={peer.address}>{peer.deviceId}</option>{/each}</select>
        <button onclick={sync} disabled={busy || !selectedPeer}>{syncRunning ? "Syncing…" : "Sync now"}</button>
        {#if syncRunning}<p class="sync-progress" role="status" aria-live="polite"><span class="spinner" aria-hidden="true"></span> {notice}</p>{/if}
      {:else}<p class="muted">Pair a device first. Its address is retained locally, so you will not need to paste it again to sync.</p>{/if}
      <p class="muted small">MVP limit: regular files only, up to 256 KiB each and 1 MiB per transfer. Deletes, renames, permissions, and background sync are not included. Concurrent edits are kept as clearly named <code>.plaza-conflict-…</code> copies in the selected folder.</p>
    </article>

    {#if devStatus}
    <article class="dev" data-testid="development-channel">
      <p class="eyebrow">DEVELOPMENT CHANNEL (TEMPORARY)</p>
      <h3>Flash updates onto this dev install.</h3>
      <p class="muted">Signed updates from a pinned endpoint. This whole panel exists only in development builds and will be retired when distribution moves onto Plaza itself.</p>
      <div class="grid">
        <label>Endpoint<input type="url" placeholder="http://127.0.0.1:8787" bind:value={devEndpoint} /></label>
        <label>Public key<input type="text" placeholder="64 hex characters" bind:value={devPublicKey} /></label>
      </div>
      <div class="actions">
        <label class="inline"><input type="checkbox" bind:checked={devAuto} /> Auto-flash (check every 15 s)</label>
        <button class="quiet" onclick={saveDev} disabled={busy}>Save settings</button>
      </div>
      <dl>
        <div><dt>Current frontend</dt><dd class="small">{devStatus.currentFrontend ?? "bundled"}</dd></div>
        <div><dt>Available</dt><dd class="small">{devStatus.availableVersion ?? "unknown"}</dd></div>
        <div><dt>Previous</dt><dd class="small">{devStatus.previousFrontend ?? "none"}</dd></div>
      </dl>
      <div class="actions">
        <button onclick={devCheck} disabled={busy}>Check for update</button>
        <button onclick={devApply} disabled={busy || !devStatus.availableVersion}>Flash update</button>
        <button class="quiet" onclick={devReload} disabled={busy}>Reload frontend</button>
        <button class="quiet" onclick={devRollback} disabled={busy || !devStatus.previousFrontend}>Roll back</button>
      </div>
      {#if devResult}<p class="muted small">{devResult.version}{devResult.frontend ? " · frontend" : ""}{devResult.backend ? " · backend" : ""}{devResult.notes ? ` · ${devResult.notes}` : ""}</p>{/if}
      {#if devNotice}<p class="muted small" role="status">{devNotice}</p>{/if}
      <p class="muted small">Backend: <code>{devStatus.currentExe}</code>{#if devStatus.backendPending} · pending restart{/if}</p>
    </article>
    {/if}

    <article class="activity"><p class="eyebrow">LOCAL DIAGNOSTICS</p><h3>Private by default.</h3><p class="muted">No analytics or remote log export. Basic local diagnostics are at <code>{status?.diagnosticsPath ?? "Preparing…"}</code>.</p></article>
  </section>
</main>

<style>
  :global(*){box-sizing:border-box}:global(body){margin:0;color:#1d1d1f;background:#f5f5f7;font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display",sans-serif}main{min-height:100vh;display:grid;grid-template-columns:220px 1fr}aside{padding:30px 20px;background:rgba(255,255,255,.78);border-right:1px solid #e5e5e7;display:flex;flex-direction:column}.mark{width:31px;height:31px;border-radius:10px;background:#111;color:#fff;display:grid;place-items:center;font-weight:700}h1{font-size:20px;margin:10px 0 28px}.eyebrow{font-size:11px;letter-spacing:.08em;font-weight:700;color:#6e6e73;margin:0;text-transform:uppercase}nav{display:grid;gap:4px;margin-top:10px}button,select{border:0;border-radius:10px;padding:10px 13px;background:#0071e3;color:#fff;font:inherit;cursor:pointer}button:disabled{cursor:default;opacity:.5}button:focus-visible,textarea:focus-visible,select:focus-visible{outline:3px solid #7ab8ff;outline-offset:2px}.quiet{background:#e8e8ed;color:#1d1d1f}.active{background:#e9f3ff;color:#0071e3;text-align:left}aside footer{margin-top:auto;color:#86868b;font-size:12px;line-height:1.6}.content{max-width:1050px;padding:55px clamp(25px,6vw,90px);margin:auto;width:100%}header,.top{display:flex;justify-content:space-between;gap:25px;align-items:flex-start}h2{font-size:38px;letter-spacing:-.04em;margin:5px 0}h3{font-size:22px;margin:6px 0}.muted{color:#6e6e73;line-height:1.45}.small{font-size:13px}.notice{margin:28px 0;padding:12px 15px;border-radius:12px;background:#fff;color:#515156;font-size:14px}.grid{display:grid;grid-template-columns:1fr 1fr;gap:18px}article{background:rgba(255,255,255,.88);border:1px solid #e5e5e7;border-radius:18px;padding:24px;box-shadow:0 8px 24px rgba(0,0,0,.035)}.path,code{overflow-wrap:anywhere}.pill{font-size:12px;color:#8d3131;background:#fff0f0;padding:6px 9px;border-radius:20px;white-space:nowrap}.pill.ready{color:#16803c;background:#e7f7eb}dl{display:flex;gap:40px;margin:22px 0}dt{font-size:12px;color:#6e6e73}dd{font-size:21px;margin:4px 0 0;font-weight:650}textarea,select{width:100%;margin-top:12px;border:1px solid #d2d2d7;border-radius:10px;padding:10px;font:12px ui-monospace,SFMono-Regular,monospace;background:#fff;color:#1d1d1f}textarea{min-height:105px;resize:vertical}.actions{display:flex;gap:10px;margin-top:12px}.identity,.sync,.activity{margin-top:18px}.identity code,.activity code{display:block;padding:12px;background:#f5f5f7;border-radius:10px;font-size:12px}.sync label{display:block;margin-top:16px;font-size:13px;color:#515156}.sync button{margin-top:12px}.sync-progress{display:flex;align-items:center;gap:9px}.spinner{width:14px;height:14px;border:2px solid #c8d7e8;border-top-color:#0071e3;border-radius:50%;animation:spin .8s linear infinite;display:inline-block}@keyframes spin{to{transform:rotate(360deg)}}.dev{margin-top:18px}.dev label{display:block;font-size:13px;color:#515156;margin-top:10px}.dev label.inline{display:flex;align-items:center;gap:8px;margin-top:0}.dev input[type=text],.dev input[type=url]{width:100%;margin-top:6px;border:1px solid #d2d2d7;border-radius:10px;padding:10px;font:12px ui-monospace,SFMono-Regular,monospace;background:#fff;color:#1d1d1f}.dev input[type=checkbox]{width:auto;margin:0}.dev dl{flex-wrap:wrap;gap:24px}@media(max-width:720px){main{grid-template-columns:1fr}aside{display:none}.content{padding:30px 20px}.grid{grid-template-columns:1fr}h2{font-size:30px}header{display:block}header .quiet{margin-top:14px}}
</style>
