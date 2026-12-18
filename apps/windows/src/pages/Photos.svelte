<script lang="ts">
  import { onMount, tick } from "svelte";
  import { confirm } from "@tauri-apps/plugin-dialog";
  import { t, tx } from "../lib/i18n.svelte";
  import { app } from "../lib/state.svelte";
  import { api, type GalleryItem } from "../lib/api";
  import { bytes, locale } from "../lib/format";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import Segmented from "../components/Segmented.svelte";
  import {
    gallery, load, refreshLock, wantThumb, wantPreview, download, panic, lockNow, toggle, wipe, type Kind,
  } from "../lib/gallery.svelte";

  // ---- verrou ----
  let pw = $state("");
  let pw2 = $state("");
  let err = $state("");
  let busy = $state(false);
  let wait = $state(0);
  let pwInput = $state<HTMLInputElement>();

  onMount(() => {
    refreshLock().then(async () => {
      wait = gallery.lock?.wait_s ?? 0;
      await tick();
      pwInput?.focus();
      if (gallery.lock?.unlocked) load(true);
    });
    const timer = setInterval(() => (wait = Math.max(0, wait - 1)), 1000);
    return () => clearInterval(timer);
  });

  async function create() {
    err = "";
    if (pw !== pw2) return void (err = t("Les deux mots de passe sont différents."));
    busy = true;
    try {
      await api.gallerySetPassword(null, pw);
      pw = pw2 = "";
      await refreshLock();
      load(true);
    } catch (e) {
      err = tx(String(e));
    }
    busy = false;
  }
  async function unlock() {
    err = "";
    busy = true;
    try {
      await api.galleryUnlock(pw);
      pw = "";
      await refreshLock();
      load(true);
    } catch (e) {
      err = tx(String(e));
      await refreshLock();
      wait = gallery.lock?.wait_s ?? 0;
    }
    busy = false;
  }
  async function forgot() {
    const ok = await confirm(
      t("Le mot de passe est effacé et vous en créerez un nouveau. Par sécurité, le téléphone vous redemandera d'autoriser ce PC à voir vos photos."),
      { title: t("Mot de passe oublié"), kind: "warning", okLabel: t("Réinitialiser"), cancelLabel: t("Annuler") },
    );
    if (!ok) return;
    await app.run(api.galleryReset());
    wipe();
    err = "";
    await refreshLock();
  }

  // ---- galerie ----
  let unlocked = $derived(!!gallery.lock?.unlocked);
  let ready = $derived(unlocked && app.online && app.has("gallery"));

  // Changement de téléphone : on repart de zéro.
  let lastPeer = app.selected;
  $effect(() => {
    if (app.selected !== lastPeer) {
      lastPeer = app.selected;
      wipe();
      if (unlocked) load(true);
    }
  });
  // Téléphone (re)connecté pendant que la page est ouverte.
  $effect(() => {
    if (ready && !gallery.items.length && !gallery.loading && gallery.status === null) load(true);
  });

  function setKind(k: Kind) {
    gallery.kind = k;
    load(true);
  }
  function setAlbum(v: string) {
    gallery.album = v || null;
    load(true);
  }

  // Regroupement par mois (le plus récent d'abord, comme sur le téléphone).
  let groups = $derived.by(() => {
    const fmt = new Intl.DateTimeFormat(locale(), { month: "long", year: "numeric" });
    const out: { label: string; items: { item: GalleryItem; index: number }[] }[] = [];
    gallery.items.forEach((item, index) => {
      const label = item.taken_ms ? fmt.format(new Date(item.taken_ms)) : t("Date inconnue");
      const last = out[out.length - 1];
      if (last?.label === label) last.items.push({ item, index });
      else out.push({ label, items: [{ item, index }] });
    });
    return out;
  });
  let selectedCount = $derived(Object.keys(gallery.selected).length);

  /** Demande la miniature quand la tuile approche de l'écran. */
  function visible(node: HTMLElement, mid: string) {
    const io = new IntersectionObserver(
      (es) => {
        if (es.some((e) => e.isIntersecting)) {
          wantThumb(mid);
          io.disconnect();
        }
      },
      { rootMargin: "400px" },
    );
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }
  /** Fin de liste visible : page suivante. */
  function more(node: HTMLElement) {
    const io = new IntersectionObserver((es) => es.some((e) => e.isIntersecting) && load(), { rootMargin: "600px" });
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }

  function tileClick(e: MouseEvent, item: GalleryItem, index: number) {
    if (e.ctrlKey || e.metaKey || e.shiftKey || selectedCount > 0) toggle(item.mid);
    else open(index);
  }

  // ---- visionneuse ----
  let current = $derived(gallery.viewer === null ? null : gallery.items[gallery.viewer] ?? null);
  function open(index: number) {
    gallery.viewer = index;
    const it = gallery.items[index];
    if (it) wantPreview(it);
  }
  function step(d: number) {
    if (gallery.viewer === null) return;
    const n = gallery.viewer + d;
    if (n < 0 || n >= gallery.items.length) return;
    open(n);
    if (n > gallery.items.length - 6) load();
  }
  function key(e: KeyboardEvent) {
    if (gallery.viewer === null) return;
    if (e.key === "Escape") gallery.viewer = null;
    else if (e.key === "ArrowRight") step(1);
    else if (e.key === "ArrowLeft") step(-1);
    else return;
    e.preventDefault();
  }
  const when = (ms: number) =>
    ms ? new Date(ms).toLocaleString(locale(), { dateStyle: "long", timeStyle: "short" }) : t("Date inconnue");
  const mmss = (ms: number | null) =>
    ms == null ? "" : `${Math.floor(ms / 60000)}:${String(Math.floor((ms % 60000) / 1000)).padStart(2, "0")}`;

  // ---- options ----
  let optionsOpen = $state(false);
  let oldPw = $state("");
  let newPw = $state("");
  let newPw2 = $state("");
  let optErr = $state("");
  async function changePassword() {
    optErr = "";
    if (newPw !== newPw2) return void (optErr = t("Les deux mots de passe sont différents."));
    try {
      await api.gallerySetPassword(oldPw, newPw);
      oldPw = newPw = newPw2 = "";
      optionsOpen = false;
      app.toast(t("Mot de passe changé"));
    } catch (e) {
      optErr = tx(String(e));
    }
  }
  async function setAutoLock(min: number) {
    await app.run(api.galleryAutoLock(min));
    await refreshLock();
  }
</script>

<svelte:window onkeydown={key} />

{#if !gallery.lock}
  <div class="page"></div>
{:else if !unlocked}
  <!-- Verrou : rien de la galerie n'est chargé tant que le mot de passe n'est pas donné. -->
  <div class="lockscreen">
    <div class="lockbox stack">
      <span class="badge"><Icon name="lock" size={22} /></span>
      {#if !gallery.lock.has_password}
        <h1>{t("Protégez vos photos")}</h1>
        <p class="muted">{t("Choisissez le mot de passe qui ouvrira cette page. Il n'est jamais enregistré en clair. La première fois, le téléphone vous demandera aussi d'autoriser ce PC.")}</p>
        <form class="stack" onsubmit={(e) => { e.preventDefault(); create(); }}>
          <input bind:this={pwInput} type="password" autocomplete="new-password" placeholder={t("Mot de passe (4 caractères minimum)")} bind:value={pw} aria-label={t("Mot de passe")} />
          <input type="password" autocomplete="new-password" placeholder={t("Confirmer le mot de passe")} bind:value={pw2} aria-label={t("Confirmer le mot de passe")} />
          {#if err}<p class="error small" role="alert">{err}</p>{/if}
          <button class="primary" disabled={busy || pw.length < 4 || !pw2}>{t("Créer et ouvrir")}</button>
        </form>
      {:else}
        <h1>{t("Photos verrouillées")}</h1>
        <form class="stack" onsubmit={(e) => { e.preventDefault(); unlock(); }}>
          <input bind:this={pwInput} type="password" autocomplete="current-password" placeholder={t("Mot de passe")} bind:value={pw} aria-label={t("Mot de passe")} disabled={wait > 0} />
          {#if wait > 0}
            <p class="error small" role="alert">{t("Trop d'essais : réessayez dans {n} s.", { n: wait })}</p>
          {:else if err}
            <p class="error small" role="alert">{err}</p>
          {/if}
          <button class="primary" disabled={busy || !pw || wait > 0}>{t("Déverrouiller")}</button>
        </form>
        <button class="link small" onclick={forgot}>{t("Mot de passe oublié ?")}</button>
      {/if}
      <p class="muted small hint">
        {t("Bouton panique : {raccourci}, même quand la fenêtre est au second plan. Il cache tout et reverrouille.", { raccourci: gallery.lock.panic_shortcut })}
      </p>
    </div>
  </div>
{:else}
  <div class="stack page">
    <header class="row head">
      <div class="grow stack tight">
        <h1>{t("Photos")}</h1>
        {#if gallery.total}<span class="muted small">{t("{n} éléments", { n: gallery.total })}</span>{/if}
      </div>
      <button class="ghost" onclick={() => (optionsOpen = true)}>{t("Options")}</button>
      <button onclick={lockNow}><Icon name="lock" size={14} /> {t("Verrouiller")}</button>
      <button class="panic" onclick={panic} title={gallery.lock.panic_shortcut}>{t("Panique")}</button>
    </header>

    {#if !app.online}
      <p class="panel">{t("Connectez le téléphone pour voir ses photos.")}</p>
    {:else if !app.has("gallery")}
      <p class="panel">{t("Mettez à jour l'appli NOTHING CONNECT sur le téléphone (0.8 ou plus) pour voir ses photos ici.")}</p>
    {:else if gallery.status === "pending"}
      <div class="panel stack">
        <h2>{t("Autorisez ce PC sur le téléphone")}</h2>
        <p class="muted">{t("Une notification vient d'arriver sur le téléphone : touchez-la puis « Autoriser ». La galerie s'affichera ici toute seule.")}</p>
        <div><button onclick={() => load(true)}>{t("Réessayer")}</button></div>
      </div>
    {:else if gallery.status === "denied"}
      <div class="panel stack">
        <p>{t("L'accès aux photos a été refusé sur le téléphone.")}</p>
        <div><button onclick={() => load(true)}>{t("Redemander")}</button></div>
      </div>
    {:else if gallery.status === "no_permission"}
      <div class="panel stack">
        <p>{t("Android n'autorise pas l'appli à lire les photos. Touchez la notification sur le téléphone pour l'autoriser.")}</p>
        <div><button onclick={() => load(true)}>{t("Réessayer")}</button></div>
      </div>
    {:else}
      <div class="row tools">
        <Segmented label={t("Afficher")} value={gallery.kind} onchange={setKind} options={[
          { value: "all", label: t("Tout") },
          { value: "photos", label: t("Photos") },
          { value: "videos", label: t("Vidéos") },
        ]} />
        <label class="field album">
          <span class="label">{t("Album")}</span>
          <select value={gallery.album ?? ""} onchange={(e) => setAlbum((e.currentTarget as HTMLSelectElement).value)}>
            <option value="">{t("Tous les albums")}</option>
            {#each gallery.albums as a (a.id)}<option value={a.id}>{a.name} ({a.count})</option>{/each}
          </select>
        </label>
      </div>

      {#if selectedCount}
        <div class="selbar row">
          <span class="grow">{t("{n} sélectionnés", { n: selectedCount })}</span>
          <button class="ghost" onclick={() => (gallery.selected = {})}>{t("Désélectionner")}</button>
          <button class="primary" onclick={() => download(gallery.items.filter((i) => i.mid in gallery.selected))}>{t("Télécharger")}</button>
        </div>
      {:else if gallery.items.length}
        <p class="muted small">{t("Clic : ouvrir. Ctrl + clic : sélectionner plusieurs éléments à télécharger.")}</p>
      {/if}

      {#if !gallery.items.length}
        <p class="muted">{gallery.loading ? t("Chargement de la galerie…") : t("Aucune photo ici.")}</p>
      {/if}

      {#each groups as g (g.label)}
        <section class="stack tight">
          <h2 class="month">{g.label}</h2>
          <div class="grid">
            {#each g.items as { item, index } (item.mid)}
              {@const url = gallery.thumbs[item.mid]}
              <button
                class="tile"
                class:sel={item.mid in gallery.selected}
                use:visible={item.mid}
                onclick={(e) => tileClick(e, item, index)}
                title={item.name}
                aria-label={item.name}
                aria-pressed={item.mid in gallery.selected}
              >
                {#if url}<img src={url} alt="" draggable="false" />{:else if url === ""}<span class="miss small muted">{t("Indisponible")}</span>{/if}
                {#if item.video}<span class="vid">▶ {mmss(item.duration_ms)}</span>{/if}
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                <span class="check" aria-hidden="true" onclick={(e) => { e.stopPropagation(); toggle(item.mid); }}></span>
              </button>
            {/each}
          </div>
        </section>
      {/each}
      {#if gallery.items.length && gallery.items.length < gallery.total}
        <div use:more class="muted small more">{t("Chargement…")}</div>
      {/if}
    {/if}
  </div>
{/if}

{#if current && gallery.viewer !== null}
  <div class="viewer" role="dialog" aria-modal="true" aria-label={current.name}>
    <header class="row vbar">
      <div class="grow stack tight">
        <span class="ellipsis">{current.name}</span>
        <span class="muted small">
          {[when(current.taken_ms), bytes(current.size), current.width ? `${current.width} × ${current.height}` : ""].filter(Boolean).join(" · ")}
        </span>
      </div>
      <button onclick={() => download([current!])}>{t("Télécharger l'original")}</button>
      <button class="panic" onclick={panic}>{t("Panique")}</button>
      <button class="ghost" onclick={() => (gallery.viewer = null)} aria-label={t("Fermer")}>✕</button>
    </header>
    <div class="stage">
      <button class="nav prev" disabled={gallery.viewer === 0} onclick={() => step(-1)} aria-label={t("Précédent")}>‹</button>
      {#if gallery.previews[current.mid] || gallery.thumbs[current.mid]}
        <img
          src={gallery.previews[current.mid] || gallery.thumbs[current.mid]}
          alt={current.name}
          class:soft={!gallery.previews[current.mid]}
          draggable="false"
        />
      {:else}
        <p class="muted">{t("Chargement…")}</p>
      {/if}
      <button class="nav next" disabled={gallery.viewer >= gallery.items.length - 1} onclick={() => step(1)} aria-label={t("Suivant")}>›</button>
    </div>
    {#if current.video}<p class="muted small vnote">{t("Vidéo : téléchargez l'original pour la lire sur le PC.")}</p>{/if}
  </div>
{/if}

{#if optionsOpen && gallery.lock}
  <Modal title={t("Options des photos")} onclose={() => (optionsOpen = false)}>
    <label class="field">
      <span class="label">{t("Verrouillage automatique sans activité")}</span>
      <select value={gallery.lock.auto_lock_min} onchange={(e) => setAutoLock(+(e.currentTarget as HTMLSelectElement).value)}>
        {#each gallery.lock.auto_lock_choices as m}<option value={m}>{t("{n} min", { n: m })}</option>{/each}
      </select>
    </label>
    <p class="muted small">{t("La page se verrouille aussi quand vous fermez la fenêtre, et le bouton panique ({raccourci}) la vide et la cache.", { raccourci: gallery.lock.panic_shortcut })}</p>
    <form class="stack" onsubmit={(e) => { e.preventDefault(); changePassword(); }}>
      <h3>{t("Changer le mot de passe")}</h3>
      <input type="password" autocomplete="current-password" placeholder={t("Mot de passe actuel")} bind:value={oldPw} aria-label={t("Mot de passe actuel")} />
      <input type="password" autocomplete="new-password" placeholder={t("Nouveau mot de passe")} bind:value={newPw} aria-label={t("Nouveau mot de passe")} />
      <input type="password" autocomplete="new-password" placeholder={t("Confirmer le mot de passe")} bind:value={newPw2} aria-label={t("Confirmer le mot de passe")} />
      {#if optErr}<p class="error small" role="alert">{optErr}</p>{/if}
      <div class="row end">
        <button type="button" class="ghost" onclick={() => (optionsOpen = false)}>{t("Fermer")}</button>
        <button class="primary" disabled={!oldPw || newPw.length < 4 || !newPw2}>{t("Changer")}</button>
      </div>
    </form>
  </Modal>
{/if}

<style>
  .tight { gap: 4px; }
  .head { align-items: flex-end; gap: 10px; }
  .head button { display: inline-flex; align-items: center; gap: 8px; }
  button.panic { background: var(--red); border-color: var(--red); color: #fff; }
  button.panic:hover:not(:disabled) { border-color: #fff; }
  .error { color: var(--red); }
  .link { background: none; border: none; padding: 0; color: var(--muted); text-decoration: underline; align-self: center; }
  .link:hover:not(:disabled) { color: var(--white); }

  .lockscreen { min-height: 70vh; display: grid; place-items: center; }
  .lockbox { width: min(400px, 100%); text-align: center; }
  .lockbox form { text-align: left; }
  .badge { align-self: center; display: grid; place-items: center; width: 56px; height: 56px; border-radius: 50%; background: var(--surface); color: var(--red); }
  .hint { margin-top: 12px; }

  .tools { flex-wrap: wrap; align-items: flex-end; gap: 16px; }
  .album { width: 260px; }
  .field { display: flex; flex-direction: column; gap: 6px; }
  .field .label { font-size: 13px; color: var(--muted); }
  .selbar { position: sticky; top: -36px; z-index: 2; background: var(--surface-2); border-radius: var(--r-pill); padding: 8px 8px 8px 20px; }
  .month { font-size: 15px; color: var(--muted); text-transform: capitalize; margin-top: 10px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 6px; }
  .tile {
    position: relative; aspect-ratio: 1; padding: 0; border: 2px solid transparent; border-radius: 10px; overflow: hidden;
    background: var(--surface) radial-gradient(circle, var(--line) 1.2px, transparent 1.6px) 0 0 / 10px 10px;
  }
  .tile:hover:not(:disabled) { border-color: var(--line); }
  .tile.sel { border-color: var(--white); }
  .tile img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .tile.sel img { opacity: 0.75; }
  .miss { position: absolute; inset: 0; display: grid; place-items: center; }
  .vid { position: absolute; left: 6px; bottom: 6px; font-size: 12px; padding: 2px 7px; border-radius: var(--r-pill); background: rgb(0 0 0 / 0.65); color: #fff; }
  .check {
    position: absolute; top: 6px; left: 6px; width: 22px; height: 22px; border-radius: 50%;
    border: 2px solid #fff; background: rgb(0 0 0 / 0.35); opacity: 0; transition: opacity 0.1s;
  }
  .tile:hover .check, .tile:focus-visible .check, .tile.sel .check { opacity: 1; }
  .tile.sel .check { background: var(--red); border-color: var(--red); }
  .more { text-align: center; padding: 20px; }

  .viewer { position: fixed; inset: 0; max-width: none; z-index: 50; background: #000; display: flex; flex-direction: column; color: #fff; }
  .vbar { padding: 14px 18px; gap: 10px; }
  .vbar button { color: #fff; }
  .stage { flex: 1; min-height: 0; display: grid; grid-template-columns: 64px 1fr 64px; align-items: center; }
  .stage img { max-width: 100%; max-height: calc(100vh - 110px); margin: auto; display: block; object-fit: contain; }
  .stage img.soft { filter: blur(6px); }
  .stage > p { text-align: center; }
  .nav { height: 64px; width: 48px; margin: auto; font-size: 30px; line-height: 1; padding: 0; background: rgb(255 255 255 / 0.08); border: none; color: #fff; }
  .vnote { text-align: center; padding-bottom: 16px; }
  .end { justify-content: flex-end; }
</style>
