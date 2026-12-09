<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { app } from "../lib/state.svelte";
  import { api, type DeviceRecord } from "../lib/api";
  import { ago } from "../lib/format";
  import { confirm } from "@tauri-apps/plugin-dialog";
  import Toggle from "../components/Toggle.svelte";

  let editing = $state<string | null>(null);
  let newName = $state("");

  async function save(d: DeviceRecord) {
    await app.run(api.renameDevice(d.id, newName.trim() || null));
    editing = null;
    app.refreshDevices();
  }
  async function remove(d: DeviceRecord) {
    const ok = await confirm(t("Supprimer {nom} ? Ses clés sont révoquées immédiatement : il faudra l'associer à nouveau.", { nom: d.custom_name || d.name }), { title: t("Supprimer l'appareil"), kind: "warning", okLabel: t("Supprimer"), cancelLabel: t("Garder") });
    if (ok) await app.run(api.removeDevice(d.id), t("Appareil supprimé et révoqué"));
  }
  let installing = $state<string | null>(null);
  async function installApk() {
    installing = t("Téléchargement…");
    const v = await app.run(api.androidInstall(null));
    installing = null;
    if (v) app.toast(t("Application Android {version} installée sur le téléphone", { version: v }));
  }
  async function auto(d: DeviceRecord, on: boolean) {
    await app.run(api.setAutoAccept(d.id, on));
    app.refreshDevices();
  }
</script>

<div class="stack page">
  <div class="row">
    <h1 class="grow">{t("Appareils")}</h1>
    <button class="primary" onclick={() => (app.pairingOpen = true)}>{t("Associer un téléphone")}</button>
  </div>
  <p class="muted">{t("Seuls les appareils associés peuvent se connecter. Tout appareil inconnu est refusé.")}</p>

  <section class="panel stack">
    <h2>{t("Installer l'application Android par câble")}</h2>
    <p class="muted">{t("Si Play Protect bloque l'installation du fichier .apk, installez-la depuis ce PC : la dernière version publiée est téléchargée, son empreinte vérifiée, puis installée par USB (vos réglages sont conservés lors d'une mise à jour).")}</p>
    <ol class="muted small">
      <li>{t("Sur le téléphone : Paramètres › À propos › appuyez 7 fois sur « Numéro de build », puis Options pour les développeurs › Débogage USB.")}</li>
      <li>{t("Branchez le téléphone et acceptez « Autoriser le débogage USB ».")}</li>
      <li>{t("Sur ce PC : installez « SDK Platform-Tools » de Google (contient adb).")}</li>
    </ol>
    <div class="row">
      <button class="primary" disabled={!!installing || !app.usb?.adb} onclick={installApk}>{installing ?? t("Installer sur le téléphone branché")}</button>
      {#if !app.usb?.adb}<span class="muted small">{t("adb introuvable")}</span>{/if}
    </div>
  </section>

  {#each app.devices as d (d.id)}
    <article class="panel dev">
      <div class="row">
        <span class={app.isOnline(d.id) ? "live" : "idle"}></span>
        {#if editing === d.id}
          <input type="text" class="grow" bind:value={newName} placeholder={d.name} onkeydown={(e) => e.key === "Enter" && save(d)} />
          <button class="primary" onclick={() => save(d)}>{t("Enregistrer")}</button>
          <button class="ghost" onclick={() => (editing = null)}>{t("Annuler")}</button>
        {:else}
          <h2 class="grow">{d.custom_name || d.name}</h2>
          <button class="ghost" onclick={() => { editing = d.id; newName = d.custom_name ?? ""; }}>{t("Renommer")}</button>
        {/if}
      </div>
      <dl>
        <dt>{t("Modèle")}</dt><dd>{[d.manufacturer, d.model].filter(Boolean).join(" ") || "—"}</dd>
        <dt>Android</dt><dd>{d.os_version ?? "—"}</dd>
        <dt>{t("Application")}</dt><dd>{d.app_version ?? "—"}</dd>
        <dt>{t("État")}</dt><dd>{app.isOnline(d.id) ? t("Connecté en Wi-Fi") : app.refused[d.id] ? t("Révoqué") : t("Hors ligne, vu {quand}", { quand: ago(d.last_seen) })}</dd>
        <dt>{t("Associé")}</dt><dd>{new Date(d.paired_at).toLocaleDateString("fr-FR")}</dd>
      </dl>
      <Toggle checked={d.auto_accept} label={t("Recevoir ses fichiers automatiquement")} hint={t("Sinon, chaque envoi demande votre accord.")} onchange={(v) => auto(d, v)} />
      <div><button class="danger" onclick={() => remove(d)}>{t("Supprimer et révoquer")}</button></div>
    </article>
  {:else}
    <p class="panel">{t("Aucun appareil associé.")}</p>
  {/each}
</div>

<style>
  .page { gap: 20px; }
  .dev { display: flex; flex-direction: column; gap: 14px; }
  dl { display: grid; grid-template-columns: 120px 1fr; gap: 6px 16px; margin: 0; }
  dt { color: var(--muted); }
  dd { margin: 0; }
  ol { margin: 0; padding-left: 18px; display: flex; flex-direction: column; gap: 4px; }
</style>
