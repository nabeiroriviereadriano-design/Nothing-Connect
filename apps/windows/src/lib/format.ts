import { i18n, t, tk } from "./i18n.svelte";

/** Unités de taille : octets en français, bytes ailleurs. */
function units(): string[] {
  return i18n.lang === "fr" ? ["o", "Ko", "Mo", "Go", "To"] : ["B", "KB", "MB", "GB", "TB"];
}

export function locale(): string {
  return i18n.lang === "en" ? "en-GB" : i18n.lang;
}

export function bytes(n: number | null | undefined): string {
  if (n == null) return "—";
  const u = units();
  let i = 0;
  let v = n;
  while (v >= 1000 && i < u.length - 1) {
    v /= 1000;
    i++;
  }
  const digits = v < 10 && i > 0 ? 1 : 0;
  return `${v.toLocaleString(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits })} ${u[i]}`;
}

export function speed(bps: number): string {
  return bps > 0 ? `${bytes(bps)}/s` : "—";
}

export function duration(s: number | null | undefined): string {
  if (s == null) return "—";
  if (s < 60) return `${s} s`;
  if (s < 3600) return `${Math.floor(s / 60)} min ${s % 60} s`;
  return `${Math.floor(s / 3600)} h ${Math.floor((s % 3600) / 60)} min`;
}

export function ago(ms: number | null | undefined): string {
  if (!ms) return t("jamais");
  const diff = (ms - Date.now()) / 1000;
  const abs = Math.abs(diff);
  if (abs < 45) return t("à l'instant");
  const rtf = new Intl.RelativeTimeFormat(locale(), { numeric: "auto" });
  if (abs < 3600) return rtf.format(Math.round(diff / 60), "minute");
  if (abs < 86400) return rtf.format(Math.round(diff / 3600), "hour");
  return rtf.format(Math.round(diff / 86400), "day");
}

export function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" });
}

const STATE_LABEL: Record<string, string> = {
  offered: tk("En attente du destinataire"),
  waiting: tk("À accepter"),
  running: tk("En cours"),
  paused: tk("En pause"),
  interrupted: tk("Interrompu — reprise à la reconnexion"),
  completed: tk("Terminé"),
  failed: tk("Échec"),
  cancelled: tk("Annulé"),
  rejected: tk("Refusé"),
};

/** État d'un transfert, dans la langue choisie. */
export function stateLabel(state: string): string {
  return STATE_LABEL[state] ? t(STATE_LABEL[state]) : state;
}
