//! Traductions des textes affichés par Windows (notifications, menu de la zone de notification).
//! Même dictionnaire que l'interface et l'appli Android : i18n/strings.json (source : français).
//! La langue vient de l'interface (réglage, ou langue de Windows vue par la fenêtre).

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

type Dict = HashMap<String, HashMap<String, String>>;

static DICT: OnceLock<Dict> = OnceLock::new();
static LANG: RwLock<String> = RwLock::new(String::new());

fn dict() -> &'static Dict {
    DICT.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../i18n/strings.json")).unwrap_or_default()
    })
}

/// Langue choisie (`fr`, `en`, `es`, `de`, `it`). Renvoie `true` si elle a changé.
pub fn set_lang(lang: &str) -> bool {
    let lang = match lang {
        "fr" | "en" | "es" | "de" | "it" => lang,
        _ => "en",
    };
    let mut cur = LANG.write().unwrap();
    let changed = *cur != lang;
    *cur = lang.to_owned();
    changed
}

/// Texte français → langue choisie (le texte tel quel s'il n'est pas traduit).
pub fn t(fr: &str) -> String {
    let lang = LANG.read().unwrap();
    if lang.is_empty() || *lang == "fr" {
        return fr.to_owned();
    }
    dict()
        .get(fr)
        .and_then(|tr| tr.get(lang.as_str()))
        .cloned()
        .unwrap_or_else(|| fr.to_owned())
}

/// Comme `t`, puis remplace les variables `{nom}`.
pub fn tf(fr: &str, vars: &[(&str, &str)]) -> String {
    let mut s = t(fr);
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_parses_and_falls_back() {
        assert!(
            serde_json::from_str::<Dict>(include_str!("../../../../i18n/strings.json")).is_ok()
        );
        set_lang("xx");
        assert_eq!(
            t("Texte absent du dictionnaire"),
            "Texte absent du dictionnaire"
        );
        assert_eq!(tf("{n} fichier", &[("n", "3")]), "3 fichier");
        set_lang("fr");
    }
}
