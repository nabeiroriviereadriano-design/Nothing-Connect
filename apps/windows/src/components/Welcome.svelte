<script lang="ts">
  import Modal from "./Modal.svelte";
  import { app, usbTools, installUsbTools } from "../lib/state.svelte";
  import { display } from "../lib/display.svelte";
  import { api, type FirewallStatus } from "../lib/api";
  import { prefs, savePrefs } from "../lib/prefs.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const STEPS = ["Bienvenue", "Pare-feu", "Appli du téléphone", "Association", "Options", "Prêt"];
  let step = $state(0);

  // Pare-feu Windows : les téléphones doivent pouvoir joindre le PC sur le réseau local.
  let fw = $state<FirewallStatus | null>(null);
  let fwBusy = $state(false);
  async function checkFirewall() {
    fw = await api.firewallStatus().catch(() => null);
  }
  async function allowFirewall() {
    fwBusy = true;
    await app.run(api.firewallAllow());
    await checkFirewall();
    fwBusy = false;
  }
  $effect(() => {
    if (step === 1 && !fw) checkFirewall();
  });

  // Appli Android : QR du fichier APK de la même version que le PC, ou installation par câble.
  let apkQr = $state<string | null>(null);
  let apkUrl = $derived(
    app.info
      ? `https://github.com/nabeiroriviereadriano-design/Nothing-Connect/releases/download/v${app.info.version}/NOTHING-CONNECT-${app.info.version}.apk`
      : "https://github.com/nabeiroriviereadriano-design/Nothing-Connect/releases/latest",
  );
  $effect(() => {
    if (step === 2 && !apkQr) api.qrSvg(apkUrl).then((s) => (apkQr = s)).catch(() => {});
  });
  let cablePhone = $derived(app.usb?.devices.some(([, s]) => s === "device") ?? false);
  let installing = $state(false);
  async function installByCable() {
    installing = true;
    const v = await app.run(api.androidInstall(null));
    installing = false;
    if (v) app.toast(`Application Android ${v} installée sur le téléphone`);
  }

  // Association : étape réussie dès qu'un téléphone est associé.
  let paired = $derived(app.devices.length > 0);

  // Pilote d'écran étendu (facultatif, fenêtre d'autorisation Windows).
  let driverOk = $derived(!!display.st?.installed || !!display.st?.vdd_installed);
  let driverSupported = $derived(display.st?.supported ?? false);
  $effect(() => display.watch());

  function finish() {
    prefs.ui.welcomed = true;
    savePrefs();
    onclose();
  }
</script>

<Modal title={STEPS[step]} onclose={finish}>
  <ol class="steps" aria-label="Étapes">
    {#each STEPS as s, i (s)}<li class:done={i < step} class:on={i === step} title={s}></li>{/each}
  </ol>

  {#if step === 0}
    <p>NOTHING CONNECT relie ce PC à votre téléphone Android : fichiers, notifications, presse-papiers, son, écran du téléphone et écran étendu.</p>
    <p class="muted">En quelques étapes : le pare-feu, l'appli sur le téléphone, l'association, puis les options. Tout reste sur votre réseau local, chiffré, sans compte.</p>
  {:else if step === 1}
    {#if !fw}
      <p class="muted">Vérification du pare-feu Windows…</p>
    {:else if !fw.supported}
      <p class="muted">Rien à régler ici.</p>
    {:else if fw.needs_fix}
      <p>Le pare-feu Windows bloque les connexions du téléphone{fw.public_network ? " : votre réseau est classé « Public »" : ""}.</p>
      <p class="muted small">Le bouton ajoute une règle « NOTHING CONNECT » pour cette application seulement. Windows demande une autorisation.</p>
      <div><button class="primary" disabled={fwBusy} onclick={allowFirewall}>{fwBusy ? "Autorisation…" : "Autoriser NOTHING CONNECT"}</button></div>
    {:else}
      <p class="ok">Le pare-feu laisse passer NOTHING CONNECT.</p>
    {/if}
  {:else if step === 2}
    <div class="row qrrow">
      {#if apkQr}<div class="qr" aria-label="QR code de téléchargement de l'appli Android">{@html apkQr}</div>{/if}
      <div class="stack tight">
        <p>Scannez ce QR code avec l'appareil photo du téléphone pour télécharger l'appli (NOTHING CONNECT {app.info?.version ?? ""}), puis ouvrez le fichier.</p>
        <p class="muted small">Android peut demander d'autoriser l'installation depuis le navigateur, et Play Protect d'analyser l'appli : c'est normal pour une appli hors Play Store.</p>
      </div>
    </div>
    {#if cablePhone}
      <div class="row line">
        <p class="grow small">Téléphone branché en USB (débogage USB) : installation directe.</p>
        <button disabled={installing} onclick={installByCable}>{installing ? "Installation…" : "Installer par câble"}</button>
      </div>
    {/if}
  {:else if step === 3}
    {#if paired}
      <p class="ok">Téléphone associé : {app.devices[0].custom_name || app.devices[0].name}.</p>
    {:else}
      <p>Sur le téléphone, ouvrez NOTHING CONNECT et touchez « Associer un PC », puis scannez le QR code qui va s'afficher.</p>
      <p class="muted small">Le téléphone et le PC doivent être sur le même Wi-Fi (ou reliés par câble USB).</p>
      <div><button class="primary" onclick={() => (app.pairingOpen = true)}>Afficher le code d'association</button></div>
    {/if}
  {:else if step === 4}
    <p class="muted">Facultatif, modifiable plus tard dans les Paramètres.</p>
    <div class="row line">
      <div class="grow stack tight">
        <span>Liaison par câble USB</span>
        <span class="small muted">Plus rapide et plus stable que le Wi-Fi. Outils officiels de Google, ≈ 7 Mo.</span>
      </div>
      {#if app.usb?.adb}<span class="ok small">Installés</span>
      {:else}<button disabled={usbTools.installing} onclick={installUsbTools}>{usbTools.installing ? "Installation…" : "Installer"}</button>{/if}
    </div>
    {#if driverSupported}
      <div class="row line">
        <div class="grow stack tight">
          <span>Écran étendu</span>
          <span class="small muted">Le téléphone devient un second écran du PC. Pilote d'écran, autorisation Windows demandée.</span>
        </div>
        {#if driverOk}<span class="ok small">Installé</span>
        {:else}<button disabled={display.busy} onclick={() => display.setup("install")}>{display.busy ? "Installation…" : "Installer"}</button>{/if}
      </div>
    {/if}
  {:else}
    <p>C'est prêt.</p>
    <ul class="muted small tips">
      <li>Glissez des fichiers sur la fenêtre pour les envoyer au téléphone, ou clic droit › Envoyer au téléphone.</li>
      {#if app.settings?.hotkey}<li>{app.settings.hotkey.replace("Space", "Espace")} envoie au téléphone ce que vous avez copié.</li>{/if}
      <li>Sur le téléphone : Partager › NOTHING CONNECT ouvre le lien sur le PC.</li>
    </ul>
  {/if}

  <div class="row nav">
    {#if step < STEPS.length - 1}<button class="ghost" onclick={finish}>Passer l'assistant</button>{/if}
    <span class="grow"></span>
    {#if step > 0}<button onclick={() => step--}>Retour</button>{/if}
    {#if step < STEPS.length - 1}
      <button class="primary" onclick={() => step++}>{step === 3 && !paired ? "Plus tard" : "Suivant"}</button>
    {:else}
      <button class="primary" onclick={finish}>Commencer</button>
    {/if}
  </div>
</Modal>

<style>
  .steps { display: flex; gap: 6px; list-style: none; padding: 0; margin: 0 0 18px; }
  .steps li { width: 8px; height: 8px; border-radius: 50%; background: var(--line); }
  .steps li.done { background: var(--muted); }
  .steps li.on { background: var(--white); }
  p + p, p + div, p + .row { margin-top: 10px; }
  .ok { color: var(--white); }
  .ok::before { content: "✓ "; }
  .qrrow { align-items: flex-start; gap: 16px; }
  .qr { width: 150px; height: 150px; border-radius: 12px; overflow: hidden; background: #fff; flex: none; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .line { margin-top: 14px; padding-top: 14px; border-top: 1px solid var(--line); gap: 12px; }
  .tips { margin: 10px 0 0; padding-left: 18px; display: grid; gap: 6px; }
  .nav { margin-top: 24px; gap: 8px; }
</style>
