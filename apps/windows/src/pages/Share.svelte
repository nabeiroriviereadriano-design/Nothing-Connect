<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { app } from "../lib/state.svelte";
  import { api } from "../lib/api";
  import { bytes, speed, duration, stateLabel, ago } from "../lib/format";
  import { pickAndSend } from "../lib/send";
  import Progress from "../components/Progress.svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";

  let text = $state("");
  let active = $derived(Object.values(app.transfers).filter((tr) => !["completed", "cancelled", "rejected", "failed"].includes(tr.state)));

  async function sendText() {
    if (!app.selected) return;
    const ok = await app.run(api.sendText(app.selected, text), t("Envoyé au téléphone"));
    if (ok !== undefined) text = "";
  }
  function reveal(p: string | null) {
    if (p) revealItemInDir(p).catch((e) => app.toast(String(e), "error"));
  }
</script>

<div class="stack page">
  <h1>{t("Partage")}</h1>

  <section class="send panel">
    <div class="drop">
      <p class="dot big">{t("Glissez ici")}</p>
      <p class="muted">{app.device ? t("Déposez des fichiers ou des dossiers n'importe où dans la fenêtre pour les envoyer à {nom}.", { nom: app.device.custom_name || app.device.name }) : t("Déposez des fichiers ou des dossiers n'importe où dans la fenêtre pour les envoyer.")}</p>
      <div class="row">
        <button class="primary" disabled={!app.online} onclick={() => pickAndSend(false)}>{t("Choisir des fichiers")}</button>
        <button disabled={!app.online} onclick={() => pickAndSend(true)}>{t("Choisir un dossier")}</button>
      </div>
    </div>
    <div class="textbox stack">
      <label for="share-text">{t("Texte ou lien")}</label>
      <textarea id="share-text" rows="3" bind:value={text} placeholder={t("Collez un lien ou un texte à ouvrir sur le téléphone")}></textarea>
      <div><button disabled={!app.online || !text.trim()} onclick={sendText}>{t("Envoyer le texte")}</button></div>
    </div>
  </section>

  {#each app.incoming as i (i.id)}
    <section class="incoming panel">
      <div class="row"><span class="live"></span><h2 class="grow">{i.files.length === 1 ? t("{nom} veut vous envoyer un fichier", { nom: app.name(i.peer_id) }) : t("{nom} veut vous envoyer {n} fichiers", { nom: app.name(i.peer_id), n: i.files.length })}</h2></div>
      <ul class="files small">
        {#each i.files.slice(0, 6) as f}<li><span class="ellipsis">{f.rel_path}</span><span class="muted">{bytes(f.size)}</span></li>{/each}
        {#if i.files.length > 6}<li class="muted">{t("et {n} autres", { n: i.files.length - 6 })}</li>{/if}
      </ul>
      <p class="muted small">{t("Total : {taille}. Destination : {dossier}", { taille: bytes(i.total_bytes), dossier: app.settings?.download_dir || t("Téléchargements\\NOTHING CONNECT") })}</p>
      <div class="row">
        <button class="primary" onclick={() => app.run(api.acceptTransfer(i.id, true))}>{t("Accepter")}</button>
        <button onclick={() => app.run(api.acceptTransfer(i.id, false))}>{t("Refuser")}</button>
      </div>
    </section>
  {/each}

  {#if active.length}
    <section class="stack">
      <h2>{t("En cours")}</h2>
      {#each active as tr (tr.id)}
        <div class="transfer panel">
          <div class="row">
            <span class="dir small">{tr.outgoing ? t("Envoi") : t("Réception")}</span>
            <span class="grow ellipsis">{tr.label}</span>
            <span class="muted small">{stateLabel(tr.state)}</span>
          </div>
          <Progress value={tr.bytes_done} total={tr.total_bytes} tone={tr.state === "interrupted" ? "red" : "white"} />
          <div class="row small">
            <span class="dot metric">{bytes(tr.bytes_done)}</span>
            <span class="muted">{t("sur {total}", { total: bytes(tr.total_bytes) })}</span>
            <span class="grow"></span>
            {#if tr.state === "running"}
              <span class="dot metric">{speed(tr.speed_bps)}</span>
              <span class="muted">{t("reste {duree}", { duree: duration(tr.eta_s) })}</span>
            {/if}
          </div>
          <div class="row">
            {#if tr.state === "running"}<button onclick={() => app.run(api.pauseTransfer(tr.id))}>{t("Pause")}</button>{/if}
            {#if tr.state === "paused" || (tr.state === "interrupted" && tr.outgoing)}<button onclick={() => app.run(api.resumeTransfer(tr.id))}>{t("Reprendre")}</button>{/if}
            <button class="danger" onclick={() => app.run(api.cancelTransfer(tr.id))}>{t("Annuler")}</button>
          </div>
        </div>
      {/each}
    </section>
  {/if}

  <section class="stack">
    <div class="row">
      <h2 class="grow">{t("Historique")}</h2>
      {#if app.past.length}<button class="ghost small" onclick={async () => { await app.run(api.clearTransferHistory()); app.refreshHistory(); }}>{t("Effacer l'historique")}</button>{/if}
    </div>
    {#if !app.past.length}
      <p class="muted">{t("Aucun transfert pour l'instant. Les fichiers envoyés et reçus apparaîtront ici.")}</p>
    {/if}
    {#each app.past as tr (tr.id)}
      <div class="hist row">
        <span class="dir small">{tr.outgoing ? t("Envoyé") : t("Reçu")}</span>
        <div class="grow stack tight">
          <span class="ellipsis">{tr.files.length === 1 ? tr.files[0].rel_path : t("{n} fichiers", { n: tr.files.length })}</span>
          <span class="muted small">{app.name(tr.device_id)}, {bytes(tr.total_bytes)}, {ago(tr.created_at)}</span>
        </div>
        <span class="small" class:muted={tr.state === "completed"} class:err={tr.state === "failed"}>{stateLabel(tr.state)}</span>
        {#if !tr.outgoing && tr.files[0]?.final_path}
          <button class="ghost small" onclick={() => reveal(tr.files[0].final_path)}>{t("Afficher")}</button>
        {/if}
      </div>
    {/each}
  </section>
</div>

<style>
  .page { gap: 28px; }
  .send { display: grid; grid-template-columns: 1.3fr 1fr; gap: 28px; }
  .drop { border: 1px dashed var(--line); border-radius: var(--r-mid); padding: 22px; display: flex; flex-direction: column; gap: 12px; }
  .big { font-size: 40px; line-height: 1; }
  .incoming { display: flex; flex-direction: column; gap: 12px; border: 1px solid var(--red); }
  .files { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 4px; }
  .files li { display: flex; justify-content: space-between; gap: 12px; }
  .transfer { display: flex; flex-direction: column; gap: 12px; padding: 18px 20px; }
  .dir { color: var(--muted); width: 72px; flex: none; }
  .metric { font-size: 17px; }
  .hist { padding: 12px 4px; border-bottom: 1px solid var(--line); }
  .tight { gap: 0; }
  .err { color: var(--red); }
  @media (max-width: 900px) { .send { grid-template-columns: 1fr; } }
</style>
