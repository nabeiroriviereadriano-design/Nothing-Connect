#!/usr/bin/env python3
"""Traductions de NOTHING CONNECT : vérification du dictionnaire partagé.

Le texte source est le français, écrit tel quel dans le code :
  - application PC (Svelte/TS)  : t("Texte {nom}", { nom }) ; tk("Texte") marque un texte
                                  traduit plus loin (listes, constantes)
  - application PC (Rust)       : i18n::t("Texte") / i18n::tf("Texte {nom}", &[("nom", x)])
  - application Android (Kotlin): tr("Texte") / tr("Texte {nom}", "nom" to x) ; trPc("Texte")
                                  pour un texte envoyé au PC, traduit par le PC
Le dictionnaire i18n/strings.json associe chaque texte français à ses traductions.

  python3 scripts/i18n.py check     # erreurs : texte sans traduction, langue manquante,
                                    # variables {…} différentes ; code de sortie 1
  python3 scripts/i18n.py missing   # textes du code absents du dictionnaire (JSON à compléter)
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DICT = ROOT / "i18n" / "strings.json"
LANGS = ["en", "es", "de", "it"]

SOURCES = [
    # (dossier, extensions, motif de l'appel)
    (ROOT / "apps/windows/src", {".svelte", ".ts"}, r'\btk?\(\s*"((?:[^"\\]|\\.)*)"'),
    (ROOT / "apps/windows/src-tauri/src", {".rs"}, r'\bi18n::tf?\(\s*"((?:[^"\\]|\\.)*)"'),
    (ROOT / "apps/android/app/src/main/java", {".kt"}, r'\btr(?:Pc)?\(\s*"((?:[^"\\$]|\\.)*)"'),
]
PLACEHOLDER = re.compile(r"\{(\w+)\}")

# Messages produits par le cœur Rust (crates/), affichés tels quels puis traduits à l'exécution
# (tx() côté PC, trx() côté Android) : ils doivent aussi être dans le dictionnaire.
RUNTIME = [
    "Le PC ne répond pas. Vérifiez que NOTHING CONNECT est ouvert sur le PC et que les deux appareils sont sur le même réseau. Sur un partage de connexion ou un Wi-Fi public, Windows bloque souvent les connexions : sur le PC, touchez « Autoriser dans le pare-feu » dans la fenêtre d'association. Autre solution : reliez le téléphone au PC par câble USB (débogage USB activé).",
    "Le PC n'a pas terminé l'association à temps. Vérifiez que la fenêtre « Associer un téléphone » est toujours ouverte sur le PC, puis réessayez.",
    "Code invalide : saisissez les 6 chiffres affichés sur le PC.",
    "Association refusée par le PC : code incorrect ou expiré (il change toutes les 2 minutes), ou demande refusée sur le PC. Ouvrez un nouveau code et réessayez.",
    "Ce PC ne correspond pas au QR code scanné (empreinte différente).",
    "Association impossible : {erreur}",
    "association : {erreur}",
    "délai dépassé",
    "code expiré",
    "trop d'essais, recommencez l'association",
    "aucune association en cours",
    "format de code ou de QR invalide",
    "appareil non connecté",
    "appareil inconnu",
    "appareil inconnu refusé",
    "adresse invalide",
    "connexion fermée par le pair",
    "l'appareil ne correspond pas à la clé attendue",
    "empreinte SHA-256 différente : fichier corrompu",
    "le fichier source a changé pendant l'envoi",
    "le fichier dépasse la taille annoncée",
    "transfert inconnu",
    "trop de fichiers",
    "opération impossible dans l'état actuel",
    "E/S : {erreur}",
    "chemin refusé : {chemin}",
]


def unescape(s: str) -> str:
    return s.encode("utf-8").decode("unicode_escape").encode("latin-1").decode("utf-8") if "\\" in s else s


def extract() -> dict[str, list[str]]:
    """Texte → fichiers où il apparaît."""
    found: dict[str, list[str]] = {}
    for base, exts, pat in SOURCES:
        rx = re.compile(pat)
        for f in sorted(base.rglob("*")):
            if f.suffix not in exts or "node_modules" in f.parts:
                continue
            text = f.read_text(encoding="utf-8")
            for m in rx.finditer(text):
                key = unescape(m.group(1))
                found.setdefault(key, []).append(str(f.relative_to(ROOT)))
    return found


def load() -> dict:
    return json.loads(DICT.read_text(encoding="utf-8")) if DICT.exists() else {}


def check() -> int:
    code = extract()
    for k in RUNTIME:
        code.setdefault(k, ["crates/ (exécution)"])
    d = load()
    errors = []
    for key, files in sorted(code.items()):
        if key not in d:
            errors.append(f"absent du dictionnaire : {key!r} ({files[0]})")
    for key, tr in d.items():
        want = set(PLACEHOLDER.findall(key))
        for lang in LANGS:
            v = tr.get(lang)
            if not v:
                errors.append(f"{lang} manquant : {key!r}")
            elif set(PLACEHOLDER.findall(v)) != want:
                errors.append(f"{lang} : variables différentes de la source : {key!r} → {v!r}")
    for e in errors:
        print(e)
    unused = [k for k in d if k not in code]
    print(f"{len(code)} textes dans le code, {len(d)} dans le dictionnaire "
          f"({len(unused)} inutilisés : python3 scripts/i18n.py prune), {len(errors)} erreur(s).")
    return 1 if errors else 0


def prune() -> int:
    """Retire du dictionnaire les textes qui ne sont plus dans le code."""
    code = extract()
    for k in RUNTIME:
        code.setdefault(k, ["crates/ (exécution)"])
    d = load()
    gone = [k for k in d if k not in code]
    for k in gone:
        print("retiré :", k)
        del d[k]
    DICT.write_text(json.dumps(dict(sorted(d.items())), ensure_ascii=False, indent=1), encoding="utf-8")
    return 0


def missing() -> int:
    code = extract()
    for k in RUNTIME:
        code.setdefault(k, ["crates/ (exécution)"])
    d = load()
    todo = {k: v[0] for k, v in code.items() if k not in d}
    print(json.dumps(todo, ensure_ascii=False, indent=1))
    return 0


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "check"
    sys.exit({"check": check, "missing": missing, "prune": prune}[cmd]())
