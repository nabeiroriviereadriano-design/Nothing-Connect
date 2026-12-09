<script lang="ts">
  import { app, usbTools, installUsbTools } from "../lib/state.svelte";
  import { api, type FirewallStatus } from "../lib/api";
  import { bytes, ago } from "../lib/format";
  import { pickAndSend } from "../lib/send";
  import BatteryRing from "../components/BatteryRing.svelte";
  import ExtendedDisplay from "../components/ExtendedDisplay.svelte";
  import { t } from "../lib/i18n.svelte";

  let st = $derived(app.selected ? app.status[app.selected] : undefined);
  let d = $derived(app.device);
  let playing = $derived(app.selected ? (app.media[app.selected] ?? []).find((m) => m.state === "playing") ?? (app.media[app.selected] ?? [])[0] : undefined);
  let recent = $derived(app.past.filter((tr) => tr.device_id === app.selected).slice(0, 3));

  // Téléphone hors ligne : le pare-feu Windows est une cause fréquente (réseau « Public »).
  let fw = $state<FirewallStatus | null>(null);
  $effect(() => {
    if (d && !app.online && !fw) api.firewallStatus().then((s) => (fw = s)).catch(() => {});
  });
  async function allowFirewall() {
    if ((await app.run(api.firewallAllow(), t("NOTHING CONNECT est autorisé dans le pare-feu"))) !== undefined) fw = await api.firewallStatus();
  }

  let shares = $derived(app.shares.filter((r) => !app.selected || r.peer_id === app.selected).slice(0, 5));
  function copy(text: string) {
    navigator.clipboard.writeText(text).then(() => app.toast(t("Copié")), () => app.toast(t("Copie impossible"), "error"));
  }

  function ring() {
    if (app.selected) app.run(api.command(app.selected, { c: "ring" }), t("Le téléphone sonne"));
  }
  function toggle() {
    if (app.selected && playing) app.run(api.media(app.selected, playing.id, "toggle_play_pause"));
  }
</script>

{#if !d}
  <section class="empty">
    <h1>{t("Reliez votre téléphone")}</h1>
    <p class="muted">{t("Installez NOTHING CONNECT sur votre téléphone Android, puis associez-le avec un code ou un QR code. Le PC et le téléphone doivent être sur le même réseau Wi-Fi, ou reliés par un câble USB.")}</p>
    <div class="row"><button class="primary" onclick={() => (app.pairingOpen = true)}>{t("Associer un téléphone")}</button><button onclick={() => (app.welcomeOpen = true)}>{t("Assistant d'installation")}</button></div>
  </section>
{:else}
  <div class="home">
    <section class="hero">
      <BatteryRing percent={st?.battery_percent ?? null} charging={st?.charging} />
      <div class="info">
        <h1>{d.custom_name || d.name}</h1>
        <p class="muted">{[d.manufacturer, d.model, d.os_version && `Android ${d.os_version}`].filter(Boolean).join(" · ") || "Android"}</p>
        <dl class="facts">
          <div><dt>{t("Liaison")}</dt><dd>{app.online ? (app.link?.link === "usb" ? t("Câble USB") : `Wi-Fi, ${app.link?.addr.split(":")[0]}`) : t("Hors ligne")}</dd></div>
          <div><dt>{t("Stockage libre")}</dt><dd>{st?.storage_free_bytes != null ? t("{libre} sur {total}", { libre: bytes(st.storage_free_bytes), total: bytes(st.storage_total_bytes) }) : "—"}</dd></div>
          <div><dt>{t("Vu")}</dt><dd>{app.online ? t("maintenant") : ago(d.last_seen)}</dd></div>
        </dl>
        <div class="row actions">
          <button class="primary" disabled={!app.online} onclick={() => pickAndSend(false)}>{t("Envoyer des fichiers")}</button>
          <button disabled={!app.online || !app.has("screen_mirror")} onclick={() => (app.page = "mirror")}>{t("Voir l'écran du téléphone")}</button>
          {#if app.has("ring")}<button disabled={!app.online} onclick={ring}>{t("Faire sonner")}</button>{/if}
        </div>
        {#if app.usb?.devices.some(([, s]) => s === "unauthorized")}
          <p class="small">{t("Téléphone branché : acceptez « Autoriser le débogage USB » sur son écran pour passer en liaison par câble.")}</p>
        {:else if app.online && app.link?.link !== "usb" && app.settings?.usb_adb && app.usb && !app.usb.adb}
          <p class="muted small">{t("Liaison par câble plus fluide (débogage USB) :")} <button class="link" disabled={usbTools.installing} onclick={installUsbTools}>{usbTools.installing ? t("installation des outils…") : t("installer les outils USB")}</button></p>
        {/if}
        {#if !app.online}
          <p class="muted small">{t("Ouvrez l'application sur le téléphone : il se reconnecte seul dès qu'il est sur le même réseau ou branché en USB.")}</p>
          {#if fw?.needs_fix}
            <p class="small">{t("Le pare-feu Windows bloque peut-être le téléphone sur ce réseau.")} <button class="link" onclick={allowFirewall}>{t("Autoriser dans le pare-feu")}</button></p>
          {/if}
        {/if}
      </div>
    </section>

    <ExtendedDisplay />

    <div class="cols">
      <section class="card">
        <div class="row head"><h2 class="grow">{t("Notifications")}</h2><button class="ghost small" onclick={() => (app.page = "notifications")}>{t("Tout voir")}</button></div>
        {#if app.live.length}
          <ul>
            {#each app.live.slice(0, 4) as n (n.key)}
              <li>
                <span class="app small">{n.app_name}</span>
                <span class="ellipsis"><b>{n.title ?? ""}</b>{n.text ? ` ${n.text}` : ""}</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="muted small">{t("Aucune notification sur le téléphone.")}</p>
        {/if}
      </section>

      <section class="card">
        {#if playing}
          <div class="row head"><h2 class="grow">{t("En lecture")}</h2><button class="ghost small" onclick={() => (app.page = "media")}>{t("Multimédia")}</button></div>
          <div class="row">
            <div class="grow stack tight">
              <span class="muted small">{playing.app_name}</span>
              <span class="ellipsis">{playing.title ?? t("Sans titre")}</span>
              <span class="muted small ellipsis">{playing.artist ?? ""}</span>
            </div>
            <button class="primary" disabled={!app.online} onclick={toggle}>{playing.state === "playing" ? t("Pause") : t("Lecture")}</button>
          </div>
        {:else}
          <div class="row head"><h2 class="grow">{t("Fichiers récents")}</h2><button class="ghost small" onclick={() => (app.page = "share")}>{t("Partage")}</button></div>
          {#if recent.length}
            <ul>
              {#each recent as tr (tr.id)}
                <li>
                  <span class="app small">{tr.outgoing ? t("Envoyé") : t("Reçu")}</span>
                  <span class="ellipsis">{tr.files.length === 1 ? tr.files[0].rel_path : t("{n} fichiers", { n: tr.files.length })}</span>
                  <span class="muted small">{bytes(tr.total_bytes)}</span>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="muted small">{t("Glissez des fichiers sur cette fenêtre pour les envoyer au téléphone.")}</p>
          {/if}
        {/if}
      </section>
    </div>

    {#if shares.length}
      <section class="card">
        <div class="row head"><h2 class="grow">{t("Partagés depuis le téléphone")}</h2><button class="ghost small" onclick={() => app.run(api.sharesClear().then(() => (app.shares = [])))}>{t("Effacer")}</button></div>
        <ul>
          {#each shares as r (r.at)}
            <li>
              <span class="app small nowrap">{ago(r.at)}</span>
              <span class="ellipsis grow" title={r.content}>{r.content}</span>
              {#if r.url}<button class="small" onclick={() => app.run(api.sharesOpen(r.url!))}>{t("Ouvrir")}</button>{/if}
              <button class="ghost small" onclick={() => copy(r.url ?? r.content)}>{t("Copier")}</button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
{/if}

<style>
  .empty { display: flex; flex-direction: column; gap: 16px; max-width: 520px; padding-top: 60px; }
  .home { display: flex; flex-direction: column; gap: 22px; }
  .hero { display: flex; gap: 40px; align-items: center; flex-wrap: wrap; }
  .info { flex: 1; min-width: 300px; display: flex; flex-direction: column; gap: 8px; }
  .facts { display: flex; flex-wrap: wrap; gap: 12px 36px; margin: 10px 0 6px; }
  .facts div { display: flex; flex-direction: column; gap: 2px; }
  dt { font-size: 13px; color: var(--muted); }
  dd { margin: 0; }
  .actions { flex-wrap: wrap; margin-top: 6px; }
  .nowrap { white-space: nowrap; }
  .cols { display: grid; grid-template-columns: 1fr 1fr; gap: 22px; }
  .card { background: var(--surface); border-radius: var(--r-big); padding: 20px 22px; display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .head h2 { font-size: 17px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  li { display: flex; gap: 12px; align-items: baseline; padding: 9px 0; border-top: 1px solid var(--line); min-width: 0; }
  li:first-child { border-top: none; }
  .app { color: var(--muted); width: 84px; flex: none; }
  b { font-weight: 500; }
  .tight { gap: 2px; }
  .link { background: none; border: none; padding: 0; color: var(--white); text-decoration: underline; text-underline-offset: 3px; font-size: inherit; }
  @media (max-width: 980px) { .cols { grid-template-columns: 1fr; } }
</style>
