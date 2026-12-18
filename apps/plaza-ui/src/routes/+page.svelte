<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";

  type Status = { repositoryId: string; folder: string; files: number; peers: number; receiving: boolean; diagnosticsPath: string };
  type Peer = { deviceId: string; address: string };
  let status = $state<Status | null>(null);
  let paired = $state<Peer[]>([]);
  let address = $state("");
  let identity = $state("");
  let selectedPeer = $state("");
  let notice = $state("Preparing this device…");
  let busy = $state(false);

  async function refresh(message = "Ready on this device.") {
    try {
      status = await invoke<Status>("status");
      paired = await invoke<Peer[]>("peers");
      selectedPeer ||= paired[0]?.address ?? "";
      notice = message;
    } catch (error) { notice = String(error); }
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

  async function sync() {
    if (!selectedPeer) return;
    busy = true;
    try { await invoke("sync_now", { address: selectedPeer }); await refresh("Sync completed. Review the file count and any conflict copies in your folder."); }
    catch (error) { notice = `Sync failed: ${String(error)}`; } finally { busy = false; }
  }

  refresh();
</script>

<svelte:head><meta name="description" content="Plaza local folder sync" /></svelte:head>

<main>
  <aside>
    <div class="mark">P</div><h1>Plaza</h1>
    <p class="eyebrow">THIS DEVICE</p>
    <nav><button class="active">Folder sync</button><button disabled>Activity</button></nav>
    <footer>Local first<br />No account required<br />No remote telemetry</footer>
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
        <button onclick={sync} disabled={busy || !selectedPeer}>Sync now</button>
      {:else}<p class="muted">Pair a device first. Its address is retained locally, so you will not need to paste it again to sync.</p>{/if}
      <p class="muted small">MVP limit: regular files only, up to 256 KiB each and 1 MiB per transfer. Deletes, renames, permissions, and background sync are not included. Concurrent edits are kept as clearly named <code>.plaza-conflict-…</code> copies in the selected folder.</p>
    </article>

    <article class="activity"><p class="eyebrow">LOCAL DIAGNOSTICS</p><h3>Private by default.</h3><p class="muted">No analytics or remote log export. Basic local diagnostics are at <code>{status?.diagnosticsPath ?? "Preparing…"}</code>.</p></article>
  </section>
</main>

<style>
  :global(*){box-sizing:border-box}:global(body){margin:0;color:#1d1d1f;background:#f5f5f7;font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display",sans-serif}main{min-height:100vh;display:grid;grid-template-columns:220px 1fr}aside{padding:30px 20px;background:rgba(255,255,255,.78);border-right:1px solid #e5e5e7;display:flex;flex-direction:column}.mark{width:31px;height:31px;border-radius:10px;background:#111;color:#fff;display:grid;place-items:center;font-weight:700}h1{font-size:20px;margin:10px 0 28px}.eyebrow{font-size:11px;letter-spacing:.08em;font-weight:700;color:#6e6e73;margin:0;text-transform:uppercase}nav{display:grid;gap:4px;margin-top:10px}button,select{border:0;border-radius:10px;padding:10px 13px;background:#0071e3;color:#fff;font:inherit;cursor:pointer}button:disabled{cursor:default;opacity:.5}button:focus-visible,textarea:focus-visible,select:focus-visible{outline:3px solid #7ab8ff;outline-offset:2px}.quiet{background:#e8e8ed;color:#1d1d1f}.active{background:#e9f3ff;color:#0071e3;text-align:left}aside footer{margin-top:auto;color:#86868b;font-size:12px;line-height:1.6}.content{max-width:1050px;padding:55px clamp(25px,6vw,90px);margin:auto;width:100%}header,.top{display:flex;justify-content:space-between;gap:25px;align-items:flex-start}h2{font-size:38px;letter-spacing:-.04em;margin:5px 0}h3{font-size:22px;margin:6px 0}.muted{color:#6e6e73;line-height:1.45}.small{font-size:13px}.notice{margin:28px 0;padding:12px 15px;border-radius:12px;background:#fff;color:#515156;font-size:14px}.grid{display:grid;grid-template-columns:1fr 1fr;gap:18px}article{background:rgba(255,255,255,.88);border:1px solid #e5e5e7;border-radius:18px;padding:24px;box-shadow:0 8px 24px rgba(0,0,0,.035)}.path,code{overflow-wrap:anywhere}.pill{font-size:12px;color:#8d3131;background:#fff0f0;padding:6px 9px;border-radius:20px;white-space:nowrap}.pill.ready{color:#16803c;background:#e7f7eb}dl{display:flex;gap:40px;margin:22px 0}dt{font-size:12px;color:#6e6e73}dd{font-size:21px;margin:4px 0 0;font-weight:650}textarea,select{width:100%;margin-top:12px;border:1px solid #d2d2d7;border-radius:10px;padding:10px;font:12px ui-monospace,SFMono-Regular,monospace;background:#fff;color:#1d1d1f}textarea{min-height:105px;resize:vertical}.actions{display:flex;gap:10px;margin-top:12px}.identity,.sync,.activity{margin-top:18px}.identity code,.activity code{display:block;padding:12px;background:#f5f5f7;border-radius:10px;font-size:12px}.sync label{display:block;margin-top:16px;font-size:13px;color:#515156}.sync button{margin-top:12px}@media(max-width:720px){main{grid-template-columns:1fr}aside{display:none}.content{padding:30px 20px}.grid{grid-template-columns:1fr}h2{font-size:30px}header{display:block}header .quiet{margin-top:14px}}
</style>
