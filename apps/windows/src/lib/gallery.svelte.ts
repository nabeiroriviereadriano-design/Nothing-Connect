// Photos du téléphone : état de la page (verrou, galerie, miniatures, visionneuse).
// Tout reste en mémoire ; le verrouillage et la panique effacent tout.

import { listen } from "@tauri-apps/api/event";
import { api, type GalleryAlbum, type GalleryItem, type GalleryLock, type GalleryStatus } from "./api";
import { app } from "./state.svelte";
import { t } from "./i18n.svelte";

export type Kind = "all" | "photos" | "videos";

const PAGE = 120;
const THUMB = 320;
const PREVIEW = 1600;
/** Aperçus plein écran gardés en mémoire (les plus récents). */
const KEEP_PREVIEWS = 8;

export const gallery = $state({
  lock: null as GalleryLock | null,
  status: null as GalleryStatus | null,
  items: [] as GalleryItem[],
  albums: [] as GalleryAlbum[],
  total: 0,
  loading: false,
  album: null as string | null,
  kind: "all" as Kind,
  /** Miniatures : média → URL `data:` ; chaîne vide = introuvable. */
  thumbs: {} as Record<string, string>,
  previews: {} as Record<string, string>,
  selected: {} as Record<string, true>,
  viewer: null as number | null,
});

// Suivi des demandes (non affiché, donc hors de l'état réactif).
let listId = 0;
let peer: string | null = null;
const asked = new Set<string>();
const previewIds = new Set<number>();
const previewOrder: string[] = [];
let queue: string[] = [];
let flushTimer: ReturnType<typeof setTimeout> | null = null;

/** Efface tout ce qui vient du téléphone (verrouillage, panique, changement de téléphone). */
export function wipe() {
  gallery.items = [];
  gallery.albums = [];
  gallery.total = 0;
  gallery.thumbs = {};
  gallery.previews = {};
  gallery.selected = {};
  gallery.viewer = null;
  gallery.status = null;
  gallery.loading = false;
  asked.clear();
  previewIds.clear();
  previewOrder.length = 0;
  queue = [];
  listId = 0;
  peer = null;
}

export async function refreshLock() {
  gallery.lock = await api.galleryState().catch(() => null);
}

/** Charge la première page (`reset`) ou la suivante. */
export async function load(reset = false) {
  const p = app.selected;
  if (!p || !app.online || !gallery.lock?.unlocked) return;
  if (reset || peer !== p) {
    const keep = gallery.thumbs;
    const samePeer = peer === p;
    wipe();
    if (samePeer) gallery.thumbs = keep;
    peer = p;
  }
  if (gallery.loading) return;
  if (!reset && gallery.items.length && gallery.items.length >= gallery.total) return;
  gallery.loading = true;
  const videos = gallery.kind === "all" ? null : gallery.kind === "videos";
  const id = await app.run(api.galleryList(p, gallery.items.length, PAGE, gallery.album, videos));
  if (id === undefined) {
    gallery.loading = false;
    await refreshLock();
    return;
  }
  listId = id;
}

/** Demande la miniature d'un élément devenu visible (regroupées par paquets). */
export function wantThumb(mid: string) {
  if (asked.has(mid) || mid in gallery.thumbs) return;
  asked.add(mid);
  queue.push(mid);
  flushTimer ??= setTimeout(flush, 60);
}

async function flush() {
  flushTimer = null;
  const p = peer;
  if (!p) return;
  while (queue.length) {
    const batch = queue.splice(0, 30);
    if ((await app.run(api.galleryGet(p, batch, THUMB))) === undefined) {
      batch.forEach((m) => asked.delete(m));
      await refreshLock();
      return;
    }
  }
}

export async function wantPreview(item: GalleryItem) {
  if (!peer || gallery.previews[item.mid]) return;
  const id = await app.run(api.galleryGet(peer, [item.mid], PREVIEW));
  if (id !== undefined) previewIds.add(id);
}

export async function download(items: GalleryItem[]) {
  if (!peer || !items.length) return;
  const ok = await app.run(
    api.galleryFetch(peer, items.map((i) => i.mid), items.map((i) => i.name)),
    items.length === 1
      ? t("Téléchargement de {nom} dans le dossier de réception", { nom: items[0].name })
      : t("Téléchargement de {n} éléments dans le dossier de réception", { n: items.length }),
  );
  if (ok !== undefined) gallery.selected = {};
}

export async function panic() {
  wipe();
  app.page = "home";
  await api.galleryPanic().catch(() => {});
}

export async function lockNow() {
  wipe();
  await api.galleryLock().catch(() => {});
  await refreshLock();
}

let started = false;
/** Abonnement aux réponses du téléphone (une seule fois). */
export function startGallery() {
  if (started) return;
  started = true;
  listen<{ peer_id: string; id: number; offset: number; total: number; items: GalleryItem[]; albums: GalleryAlbum[] }>(
    "nc-gallery-page",
    (e) => {
      const p = e.payload;
      if (p.id !== listId || p.peer_id !== peer) return;
      const known = new Set(gallery.items.map((i) => i.mid));
      gallery.items = [...gallery.items, ...p.items.filter((i) => !known.has(i.mid))];
      gallery.total = p.total;
      if (p.albums.length) gallery.albums = p.albums;
      gallery.status = "ready";
      gallery.loading = false;
    },
  );
  listen<{ id: number; mid: string; url: string | null }>("nc-gallery-image", (e) => {
    const { id, mid, url } = e.payload;
    if (!peer) return;
    if (previewIds.has(id)) {
      previewIds.delete(id);
      if (!url) return;
      gallery.previews[mid] = url;
      previewOrder.push(mid);
      while (previewOrder.length > KEEP_PREVIEWS) delete gallery.previews[previewOrder.shift()!];
    } else {
      gallery.thumbs[mid] = url ?? "";
    }
  });
  listen<{ peer_id: string; state: GalleryStatus }>("nc-gallery-status", (e) => {
    if (e.payload.peer_id !== app.selected) return;
    const was = gallery.status;
    gallery.status = e.payload.state;
    gallery.loading = false;
    // Accès accordé sur le téléphone : la galerie se charge toute seule.
    if (e.payload.state === "ready" && was !== "ready" && gallery.lock?.unlocked) load(true);
  });
  listen("nc-gallery-locked", () => {
    wipe();
    refreshLock();
  });
  listen("nc-gallery-panic", () => {
    wipe();
    app.page = "home";
    refreshLock();
  });
}

export const isSelected = (mid: string) => mid in gallery.selected;

export function toggle(mid: string) {
  if (mid in gallery.selected) delete gallery.selected[mid];
  else gallery.selected[mid] = true;
}
