// Traductions. Le texte source est le français, écrit tel quel dans le code, passé à t() avec ses variables {nom}.
// Le dictionnaire i18n/strings.json (partagé avec l'appli Android et les notifications du PC)
// donne pour chaque texte français sa traduction anglaise, espagnole, allemande et italienne.
// Vérification : python3 scripts/i18n.py check

import strings from "../../../../i18n/strings.json";

type Dict = Record<string, Partial<Record<Lang, string>>>;
export type Lang = "fr" | "en" | "es" | "de" | "it";

const dict = strings as Dict;
const SUPPORTED: Lang[] = ["fr", "en", "es", "de", "it"];

/** Langues proposées (code vide = langue de Windows). */
export const LANGUAGES: { code: string; label: string }[] = [
  { code: "", label: "" },
  { code: "fr", label: "Français" },
  { code: "en", label: "English" },
  { code: "es", label: "Español" },
  { code: "de", label: "Deutsch" },
  { code: "it", label: "Italiano" },
];

/** Langue affichée (réactive : changer `i18n.lang` retraduit toute l'interface). */
export const i18n = $state<{ lang: Lang }>({ lang: "fr" });

/** Réglage (vide = langue du système) → langue prise en charge (anglais sinon). */
export function resolveLang(setting: string | null | undefined): Lang {
  const want = (setting || navigator.language || "fr").slice(0, 2).toLowerCase();
  return (SUPPORTED as string[]).includes(want) ? (want as Lang) : "en";
}

function fill(s: string, p?: Record<string, unknown>): string {
  return p ? s.replace(/\{(\w+)\}/g, (m, k: string) => (k in p ? String(p[k]) : m)) : s;
}

/** Traduit un texte français écrit dans le code (voir scripts/i18n.py). */
export function t(fr: string, p?: Record<string, unknown>): string {
  const lang = i18n.lang;
  return fill(lang === "fr" ? fr : (dict[fr]?.[lang] ?? fr), p);
}

// Messages venus de Rust ou du cœur (erreurs) : texte exact, ou modèle avec variables
// (« Échec : {raison} » reconnaît « Échec : délai dépassé »).
const patterns = Object.keys(dict)
  .filter((k) => /\{\w+\}/.test(k))
  .map((k) => {
    const names: string[] = [];
    const src = k
      .split(/(\{\w+\})/)
      .map((part) => {
        const m = /^\{(\w+)\}$/.exec(part);
        if (m) {
          names.push(m[1]);
          return "([\\s\\S]+?)";
        }
        return part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      })
      .join("");
    return { k, names, re: new RegExp(`^${src}$`) };
  });

/** Traduit un texte reçu à l'exécution (message d'erreur…), s'il est dans le dictionnaire. */
export function tx(text: string): string {
  const lang = i18n.lang;
  if (lang === "fr") return text;
  const exact = dict[text]?.[lang];
  if (exact) return exact;
  for (const { k, names, re } of patterns) {
    const m = re.exec(text);
    const tr = m && dict[k][lang];
    if (m && tr) return fill(tr, Object.fromEntries(names.map((n, i) => [n, tx(m[i + 1])])));
  }
  return text;
}

/** Marque un texte à traduire plus tard avec t(valeur) (listes, constantes). */
export const tk = (fr: string): string => fr;
