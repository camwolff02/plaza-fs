<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  type Status = { repositoryId: string; folder: string; files: number; peers: number };
  let status = $state<Status | null>(null);
  let address = $state("");
  let identity = $state("");
  let notice = $state("Loading local Plaza state…");
  let busy = $state(false);
  async function refresh() { try { status = await invoke<Status>("status"); notice = "Ready on this device."; } catch (error) { notice = String(error); } }
  async function showIdentity() { busy = true; try { identity = await invoke<string>("identity"); notice = "Share this address only with a device you trust."; } catch (error) { notice = String(error); } finally { busy = false; } }
  async function pair() { busy = true; try { await invoke("add_peer", { address }); address = ""; await refresh(); notice = "Device paired locally."; } catch (error) { notice = String(error); } finally { busy = false; } }
  async function sync() { busy = true; try { await invoke("sync_now", { address }); await refresh(); notice = "Sync completed."; } catch (error) { notice = String(error); } finally { busy = false; } }
  refresh();
</script>
<svelte:head><meta name="description" content="Plaza local file sync control plane" /></svelte:head>
<main>
  <aside><div class="mark">P</div><h1>Plaza</h1><p class="eyebrow">THIS DEVICE</p><nav><button class="active">Folders</button><button>Devices</button><button>Activity</button></nav><footer>Local first<br />No account required</footer></aside>
  <section class="content">
    <header><div><p class="eyebrow">YOUR SPACE</p><h2>Good afternoon.</h2><p class="muted">Files stay on the devices you choose.</p></div><button class="quiet" onclick={showIdentity} disabled={busy}>Show identity</button></header>
    <div class="notice" role="status">{notice}</div>
    <div class="grid">
      <article><div class="top"><div><p class="eyebrow">SYNC ROOT</p><h3>{status?.repositoryId ?? "Plaza Demo"}</h3><p class="muted path">{status?.folder ?? "Preparing local folder…"}</p></div><span class="pill">● Ready</span></div><dl><div><dt>Files</dt><dd>{status?.files ?? "–"}</dd></div><div><dt>Paired devices</dt><dd>{status?.peers ?? "–"}</dd></div></dl><button onclick={refresh} disabled={busy}>Refresh status</button></article>
      <article><p class="eyebrow">PAIR A DEVICE</p><h3>Bring a trusted device in.</h3><p class="muted">Paste its Plaza address. Pairing is local and explicit.</p><textarea bind:value={address} aria-label="Peer node address" placeholder="Paste a Plaza device address"></textarea><div class="actions"><button onclick={pair} disabled={busy || !address}>Add device</button><button class="quiet" onclick={sync} disabled={busy || !address}>Sync now</button></div></article>
    </div>
    {#if identity}<article class="identity"><p class="eyebrow">THIS DEVICE</p><code>{identity}</code><p class="muted">Exchange this out of band and verify with the other person.</p></article>{/if}
    <article class="activity"><p class="eyebrow">ACTIVITY</p><h3>Clear, local status.</h3><p class="muted">Transfers and conflict copies will appear here as the sync engine exposes its activity feed. No analytics leave this device.</p></article>
  </section>
</main>
<style>
  :global(*){box-sizing:border-box}:global(body){margin:0;color:#1d1d1f;background:#f5f5f7;font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display",sans-serif}main{min-height:100vh;display:grid;grid-template-columns:220px 1fr}aside{padding:30px 20px;background:rgba(255,255,255,.78);border-right:1px solid #e5e5e7;display:flex;flex-direction:column}.mark{width:31px;height:31px;border-radius:10px;background:#111;color:#fff;display:grid;place-items:center;font-weight:700}h1{font-size:20px;margin:10px 0 28px}.eyebrow{font-size:11px;letter-spacing:.08em;font-weight:700;color:#6e6e73;margin:0;text-transform:uppercase}nav{display:grid;gap:4px;margin-top:10px}button{border:0;border-radius:10px;padding:10px 13px;background:#0071e3;color:#fff;font:inherit;cursor:pointer}button:focus-visible,textarea:focus-visible{outline:3px solid #7ab8ff;outline-offset:2px}.quiet{background:#e8e8ed;color:#1d1d1f}.active{background:#e9f3ff;color:#0071e3;text-align:left}aside footer{margin-top:auto;color:#86868b;font-size:12px;line-height:1.6}.content{max-width:1050px;padding:55px clamp(25px,6vw,90px);margin:auto;width:100%}header,.top{display:flex;justify-content:space-between;gap:25px;align-items:flex-start}h2{font-size:38px;letter-spacing:-.04em;margin:5px 0}h3{font-size:22px;margin:6px 0}.muted{color:#6e6e73;line-height:1.45}.notice{margin:28px 0;padding:12px 15px;border-radius:12px;background:#fff;color:#515156;font-size:14px}.grid{display:grid;grid-template-columns:1fr 1fr;gap:18px}article{background:rgba(255,255,255,.88);border:1px solid #e5e5e7;border-radius:18px;padding:24px;box-shadow:0 8px 24px rgba(0,0,0,.035)}.path{font-size:13px;overflow-wrap:anywhere}.pill{font-size:12px;color:#16803c;background:#e7f7eb;padding:6px 9px;border-radius:20px;white-space:nowrap}dl{display:flex;gap:40px;margin:22px 0}dt{font-size:12px;color:#6e6e73}dd{font-size:21px;margin:4px 0 0;font-weight:650}textarea{width:100%;min-height:105px;resize:vertical;border:1px solid #d2d2d7;border-radius:10px;padding:10px;font:12px ui-monospace,SFMono-Regular,monospace}.actions{display:flex;gap:10px;margin-top:12px}.identity,.activity{margin-top:18px}.identity code{display:block;padding:12px;background:#f5f5f7;border-radius:10px;overflow-wrap:anywhere;font-size:12px}@media(max-width:720px){main{grid-template-columns:1fr}aside{display:none}.content{padding:30px 20px}.grid{grid-template-columns:1fr}h2{font-size:30px}header{display:block}header .quiet{margin-top:14px}}
</style>
