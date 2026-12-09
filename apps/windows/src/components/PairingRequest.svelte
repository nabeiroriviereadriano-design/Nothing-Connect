<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import Modal from "./Modal.svelte";
  import { app } from "../lib/state.svelte";
  import { api } from "../lib/api";

  let r = $derived(app.pairingRequest!);
  async function answer(accept: boolean) {
    await app.run(api.confirmPairing(r.peer_id, accept));
    app.pairingRequest = null;
    if (!accept) app.pairingOpen = false;
  }
</script>

<Modal title={t("Autoriser ce téléphone ?")} onclose={() => answer(false)}>
  <div class="stack">
    <h2>{r.name}</h2>
    {#if r.detail}<span class="muted">{r.detail}</span>{/if}
    <span class="muted small">{t("Empreinte : {empreinte}", { empreinte: r.fingerprint })}</span>
  </div>
  <p class="muted">{t("Ce téléphone a saisi le bon code. Une fois autorisé, il pourra se reconnecter seul et échanger fichiers et notifications avec ce PC.")}</p>
  <div class="row">
    <button class="primary" onclick={() => answer(true)}>{t("Autoriser")}</button>
    <button onclick={() => answer(false)}>{t("Refuser")}</button>
  </div>
</Modal>
