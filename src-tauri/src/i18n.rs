//! The tray's texts in the app's language. The web UI translates itself (`ui/src/i18n`); the shell
//! only needs the few texts of the tray menu and popup. The language is the one chosen in the
//! settings, else the first supported system language, else English (like the UI).

/// The UI languages, English first (the fallback).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    De,
    Fr,
    It,
    Es,
    Pt,
}

impl Lang {
    /// The language of a BCP 47 or POSIX tag ("de-AT", "pt_BR.UTF-8"), if the app has it.
    fn of(tag: &str) -> Option<Self> {
        let base = tag.split(['-', '_', '.']).next()?.to_ascii_lowercase();
        Some(match base.as_str() {
            "en" => Self::En,
            "de" => Self::De,
            "fr" => Self::Fr,
            "it" => Self::It,
            "es" => Self::Es,
            "pt" => Self::Pt,
            _ => return None,
        })
    }
}

/// The chosen language, else the first supported one of `system`, else English.
pub fn resolve(chosen: Option<&str>, system: &[String]) -> Lang {
    chosen
        .and_then(Lang::of)
        .or_else(|| system.iter().find_map(|tag| Lang::of(tag)))
        .unwrap_or_default()
}

/// The app's language for the given setting (`None`: the system language).
pub fn current(chosen: Option<&str>) -> Lang {
    resolve(chosen, &system_languages())
}

/// Texts of the native tray menu (platforms without the popup).
#[derive(Debug, Clone, Copy)]
pub struct MenuTexts {
    pub no_recent: &'static str,
    pub favorites: &'static str,
    pub no_favorites: &'static str,
    pub launchers: &'static str,
    /// `{version}` is replaced.
    pub update: &'static str,
    pub open: &'static str,
    pub exit: &'static str,
}

pub fn menu_texts(lang: Lang) -> MenuTexts {
    match lang {
        Lang::En => MenuTexts {
            no_recent: "No recently started games",
            favorites: "Favorites",
            no_favorites: "No favorites",
            launchers: "Quick launch",
            update: "Update to {version}…",
            open: "Open Questkeep",
            exit: "Exit",
        },
        Lang::De => MenuTexts {
            no_recent: "Keine kürzlich gestarteten Spiele",
            favorites: "Favoriten",
            no_favorites: "Keine Favoriten",
            launchers: "Schnellstart",
            update: "Auf {version} aktualisieren…",
            open: "Questkeep öffnen",
            exit: "Beenden",
        },
        Lang::Fr => MenuTexts {
            no_recent: "Aucun jeu lancé récemment",
            favorites: "Favoris",
            no_favorites: "Aucun favori",
            launchers: "Lancement rapide",
            update: "Mettre à jour vers {version}…",
            open: "Ouvrir Questkeep",
            exit: "Quitter",
        },
        Lang::It => MenuTexts {
            no_recent: "Nessun gioco avviato di recente",
            favorites: "Preferiti",
            no_favorites: "Nessun preferito",
            launchers: "Avvio rapido",
            update: "Aggiorna a {version}…",
            open: "Apri Questkeep",
            exit: "Esci",
        },
        Lang::Es => MenuTexts {
            no_recent: "No hay juegos iniciados recientemente",
            favorites: "Favoritos",
            no_favorites: "No hay favoritos",
            launchers: "Inicio rápido",
            update: "Actualizar a {version}…",
            open: "Abrir Questkeep",
            exit: "Salir",
        },
        Lang::Pt => MenuTexts {
            no_recent: "Nenhum jogo iniciado recentemente",
            favorites: "Favoritos",
            no_favorites: "Nenhum favorito",
            launchers: "Início rápido",
            update: "Atualizar para {version}…",
            open: "Abrir o Questkeep",
            exit: "Sair",
        },
    }
}

/// Texts of the Windows tray popup.
#[cfg(windows)]
pub fn popup_texts(lang: Lang) -> questkeep_tray_popup::PopupTexts {
    let menu = menu_texts(lang);
    let (recent, empty_recent, exit_app, update, open_launcher, play, more) = match lang {
        Lang::En => (
            "Recently started",
            "No recently started games yet",
            "Exit Questkeep",
            "Update to {version}",
            "Open {name}",
            "Play",
            "More",
        ),
        Lang::De => (
            "Kürzlich gestartet",
            "Noch keine kürzlich gestarteten Spiele",
            "Questkeep beenden",
            "Auf {version} aktualisieren",
            "{name} öffnen",
            "Spielen",
            "Mehr",
        ),
        Lang::Fr => (
            "Lancés récemment",
            "Aucun jeu lancé récemment pour l'instant",
            "Quitter Questkeep",
            "Mettre à jour vers {version}",
            "Ouvrir {name}",
            "Jouer",
            "Plus",
        ),
        Lang::It => (
            "Avviati di recente",
            "Ancora nessun gioco avviato di recente",
            "Esci da Questkeep",
            "Aggiorna a {version}",
            "Apri {name}",
            "Gioca",
            "Altro",
        ),
        Lang::Es => (
            "Iniciados recientemente",
            "Aún no hay juegos iniciados recientemente",
            "Salir de Questkeep",
            "Actualizar a {version}",
            "Abrir {name}",
            "Jugar",
            "Más",
        ),
        Lang::Pt => (
            "Iniciados recentemente",
            "Nenhum jogo iniciado recentemente ainda",
            "Sair do Questkeep",
            "Atualizar para {version}",
            "Abrir {name}",
            "Jogar",
            "Mais",
        ),
    };
    // The game menu (right click on a game).
    let (open_game, middle_click, play_with, default_profile) = match lang {
        Lang::En => (
            "Open game page",
            "Middle click",
            "Play with {name}",
            "Default",
        ),
        Lang::De => (
            "Spielseite öffnen",
            "Mittelklick",
            "Mit {name} spielen",
            "Standard",
        ),
        Lang::Fr => (
            "Ouvrir la page du jeu",
            "Clic du milieu",
            "Jouer avec {name}",
            "Par défaut",
        ),
        Lang::It => (
            "Apri la pagina del gioco",
            "Clic centrale",
            "Gioca con {name}",
            "Predefinito",
        ),
        Lang::Es => (
            "Abrir la página del juego",
            "Clic central",
            "Jugar con {name}",
            "Predeterminado",
        ),
        Lang::Pt => (
            "Abrir a página do jogo",
            "Clique do meio",
            "Jogar com {name}",
            "Padrão",
        ),
    };
    questkeep_tray_popup::PopupTexts {
        recent: recent.into(),
        favorites: menu.favorites.into(),
        launchers: menu.launchers.into(),
        empty_recent: empty_recent.into(),
        open: menu.open.into(),
        exit: menu.exit.into(),
        exit_app: exit_app.into(),
        update: update.into(),
        open_launcher: open_launcher.into(),
        play: play.into(),
        more: more.into(),
        open_game: open_game.into(),
        middle_click: middle_click.into(),
        play_with: play_with.into(),
        default_profile: default_profile.into(),
    }
}

/// Texts of the message box shown when Questkeep cannot start.
#[derive(Debug, Clone, Copy)]
pub struct StartTexts {
    /// `{version}`, `{path}` and `{folder}` are replaced.
    pub in_use: &'static str,
    /// `{folder}` is replaced.
    pub in_use_unknown: &'static str,
    /// `{found}` and `{supported}` are replaced.
    pub newer_library: &'static str,
    /// `{error}` is replaced.
    pub failed: &'static str,
    pub download_update: &'static str,
    pub close: &'static str,
    /// Asked when Questkeep was started and closed again and again.
    pub crash_loop: &'static str,
    pub start_safe_mode: &'static str,
    pub start_normally: &'static str,
}

pub fn start_texts(lang: Lang) -> StartTexts {
    match lang {
        Lang::En => StartTexts {
            in_use: "Questkeep {version} ({path}) is already using this library:
{folder}

Close it first.",
            in_use_unknown: "Another Questkeep is already using this library:
{folder}

Close it first.",
            newer_library: "This library was last used by a newer version of Questkeep (library version {found}, this Questkeep supports {supported}).

Update Questkeep to open it.",
            failed: "Questkeep could not start:
{error}",
            download_update: "Download update",
            close: "Close",
            crash_loop: "Questkeep was started and closed several times in a short while. A plugin or theme may be the cause.

Safe mode starts Questkeep with all plugins switched off and the default theme, so you can turn off whatever causes the problem. Nothing is deleted, and the next normal start is as before.

Start in safe mode?",
            start_safe_mode: "Start in safe mode",
            start_normally: "Start normally",
        },
        Lang::De => StartTexts {
            in_use: "Questkeep {version} ({path}) verwendet diese Bibliothek bereits:
{folder}

Schließe es zuerst.",
            in_use_unknown: "Ein anderes Questkeep verwendet diese Bibliothek bereits:
{folder}

Schließe es zuerst.",
            newer_library: "Diese Bibliothek wurde zuletzt von einer neueren Questkeep-Version verwendet (Bibliotheksversion {found}, dieses Questkeep unterstützt {supported}).

Aktualisiere Questkeep, um sie zu öffnen.",
            failed: "Questkeep konnte nicht starten:
{error}",
            download_update: "Update herunterladen",
            close: "Schließen",
            crash_loop: "Questkeep wurde in kurzer Zeit mehrmals gestartet und wieder beendet. Ein Plugin oder Theme könnte die Ursache sein.

Der abgesicherte Modus startet Questkeep mit ausgeschalteten Plugins und dem Standard-Theme, damit du die Ursache abschalten kannst. Es wird nichts gelöscht, und der nächste normale Start ist wie zuvor.

Im abgesicherten Modus starten?",
            start_safe_mode: "Abgesichert starten",
            start_normally: "Normal starten",
        },
        Lang::Fr => StartTexts {
            in_use: "Questkeep {version} ({path}) utilise déjà cette bibliothèque :
{folder}

Fermez-le d'abord.",
            in_use_unknown: "Un autre Questkeep utilise déjà cette bibliothèque :
{folder}

Fermez-le d'abord.",
            newer_library: "Cette bibliothèque a été utilisée en dernier par une version plus récente de Questkeep (version de bibliothèque {found}, ce Questkeep prend en charge {supported}).

Mettez Questkeep à jour pour l'ouvrir.",
            failed: "Questkeep n'a pas pu démarrer :
{error}",
            download_update: "Télécharger la mise à jour",
            close: "Fermer",
            crash_loop: "Questkeep a été démarré et fermé plusieurs fois en peu de temps. Un plugin ou un thème en est peut-être la cause.

Le mode sans échec démarre Questkeep sans aucun plugin et avec le thème par défaut, pour que vous puissiez désactiver ce qui pose problème. Rien n'est supprimé, et le prochain démarrage normal sera comme avant.

Démarrer en mode sans échec ?",
            start_safe_mode: "Mode sans échec",
            start_normally: "Démarrage normal",
        },
        Lang::It => StartTexts {
            in_use: "Questkeep {version} ({path}) sta già usando questa libreria:
{folder}

Chiudilo prima.",
            in_use_unknown: "Un altro Questkeep sta già usando questa libreria:
{folder}

Chiudilo prima.",
            newer_library: "Questa libreria è stata usata l'ultima volta da una versione più recente di Questkeep (versione della libreria {found}, questo Questkeep supporta {supported}).

Aggiorna Questkeep per aprirla.",
            failed: "Impossibile avviare Questkeep:
{error}",
            download_update: "Scarica l'aggiornamento",
            close: "Chiudi",
            crash_loop: "Questkeep è stato avviato e chiuso più volte in poco tempo. La causa potrebbe essere un plugin o un tema.

La modalità provvisoria avvia Questkeep senza plugin e con il tema predefinito, così puoi disattivare ciò che causa il problema. Non viene eliminato nulla e il prossimo avvio normale sarà come prima.

Avviare in modalità provvisoria?",
            start_safe_mode: "Modalità provvisoria",
            start_normally: "Avvio normale",
        },
        Lang::Es => StartTexts {
            in_use: "Questkeep {version} ({path}) ya está usando esta biblioteca:
{folder}

Ciérralo primero.",
            in_use_unknown: "Otro Questkeep ya está usando esta biblioteca:
{folder}

Ciérralo primero.",
            newer_library: "Esta biblioteca la usó por última vez una versión más reciente de Questkeep (versión de biblioteca {found}, este Questkeep admite {supported}).

Actualiza Questkeep para abrirla.",
            failed: "Questkeep no pudo iniciarse:
{error}",
            download_update: "Descargar actualización",
            close: "Cerrar",
            crash_loop: "Questkeep se ha iniciado y cerrado varias veces en poco tiempo. La causa puede ser un complemento o un tema.

El modo seguro inicia Questkeep sin complementos y con el tema predeterminado, para que puedas desactivar lo que causa el problema. No se elimina nada y el próximo inicio normal será como antes.

¿Iniciar en modo seguro?",
            start_safe_mode: "Modo seguro",
            start_normally: "Inicio normal",
        },
        Lang::Pt => StartTexts {
            in_use: "O Questkeep {version} ({path}) já está usando esta biblioteca:
{folder}

Feche-o primeiro.",
            in_use_unknown: "Outro Questkeep já está usando esta biblioteca:
{folder}

Feche-o primeiro.",
            newer_library: "Esta biblioteca foi usada por último por uma versão mais recente do Questkeep (versão da biblioteca {found}, este Questkeep suporta {supported}).

Atualize o Questkeep para abri-la.",
            failed: "Não foi possível iniciar o Questkeep:
{error}",
            download_update: "Baixar atualização",
            close: "Fechar",
            crash_loop: "O Questkeep foi iniciado e fechado várias vezes em pouco tempo. Um plugin ou tema pode ser a causa.

O modo de segurança inicia o Questkeep sem plugins e com o tema padrão, para que você possa desativar o que causa o problema. Nada é excluído e a próxima inicialização normal será como antes.

Iniciar em modo de segurança?",
            start_safe_mode: "Modo de segurança",
            start_normally: "Início normal",
        },
    }
}

/// The user's preferred display languages, most preferred first.
#[cfg(windows)]
fn system_languages() -> Vec<String> {
    windows_impl::preferred_ui_languages()
}

/// The user's languages from the usual environment variables (`LANGUAGE` lists several).
#[cfg(not(windows))]
fn system_languages() -> Vec<String> {
    ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .flat_map(|value| value.split(':').map(str::to_string).collect::<Vec<_>>())
        .filter(|tag| !tag.is_empty() && tag != "C" && tag != "POSIX")
        .collect()
}

/// The user's country (ISO 3166, e.g. `DE`) from the system's region setting, for regional
/// suggestions.
#[cfg(windows)]
pub fn system_region() -> Option<String> {
    windows_impl::user_geo_name()
}

/// The user's country from the locale environment variables (`de_DE.UTF-8` → `DE`).
#[cfg(not(windows))]
pub fn system_region() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find_map(|value| questkeep_core::price_sites::region_of_locale(&value))
}

// Each call is a plain Win32 FFI call with owned buffers.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows_impl {
    use windows_sys::Win32::Globalization::{
        GetUserDefaultGeoName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME,
    };

    /// The region set in Windows (a two-letter code; UN M.49 numbers for wider areas are skipped).
    pub fn user_geo_name() -> Option<String> {
        let mut buffer = [0u16; 16];
        // SAFETY: the buffer and its length match; the result is the written length with NUL.
        let len = unsafe { GetUserDefaultGeoName(buffer.as_mut_ptr(), buffer.len() as i32) };
        let len = usize::try_from(len).ok()?.checked_sub(1)?;
        let name = String::from_utf16_lossy(buffer.get(..len)?);
        (name.len() == 2 && name.bytes().all(|b| b.is_ascii_alphabetic())).then_some(name)
    }

    pub fn preferred_ui_languages() -> Vec<String> {
        let mut count = 0u32;
        let mut len = 0u32;
        // SAFETY: a null buffer asks for the needed length only.
        let ok = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                std::ptr::null_mut(),
                &mut len,
            )
        };
        if ok == 0 || len == 0 {
            return Vec::new();
        }
        let mut buffer = vec![0u16; len as usize];
        // SAFETY: `buffer` holds `len` UTF-16 units, as the first call asked for.
        let ok = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                buffer.as_mut_ptr(),
                &mut len,
            )
        };
        if ok == 0 {
            return Vec::new();
        }
        // A list of NUL-terminated names, ended by an empty one.
        buffer
            .split(|&c| c == 0)
            .filter(|name| !name.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| (*t).to_string()).collect()
    }

    #[test]
    fn the_chosen_language_wins() {
        assert_eq!(resolve(Some("fr"), &tags(&["de-DE"])), Lang::Fr);
    }

    #[test]
    fn without_a_choice_the_first_supported_system_language_is_used() {
        assert_eq!(resolve(None, &tags(&["ja-JP", "pt-BR", "de"])), Lang::Pt);
        assert_eq!(resolve(None, &tags(&["de_AT.UTF-8"])), Lang::De);
    }

    #[test]
    fn unknown_languages_fall_back_to_english() {
        assert_eq!(resolve(Some("xx"), &tags(&["ja-JP"])), Lang::En);
        assert_eq!(resolve(None, &[]), Lang::En);
    }

    #[cfg(windows)]
    #[test]
    fn english_popup_texts_are_the_popup_defaults() {
        assert_eq!(
            popup_texts(Lang::En),
            questkeep_tray_popup::PopupTexts::default()
        );
    }

    #[cfg(windows)]
    #[test]
    fn every_language_keeps_the_placeholders() {
        for lang in [Lang::En, Lang::De, Lang::Fr, Lang::It, Lang::Es, Lang::Pt] {
            let texts = popup_texts(lang);
            assert!(texts.update.contains("{version}"), "{lang:?}");
            assert!(texts.open_launcher.contains("{name}"), "{lang:?}");
            assert!(texts.play_with.contains("{name}"), "{lang:?}");
            assert!(menu_texts(lang).update.contains("{version}"), "{lang:?}");
        }
    }

    #[test]
    fn start_texts_keep_their_placeholders() {
        for lang in [Lang::En, Lang::De, Lang::Fr, Lang::It, Lang::Es, Lang::Pt] {
            let texts = start_texts(lang);
            for key in ["{version}", "{path}", "{folder}"] {
                assert!(texts.in_use.contains(key), "{lang:?} {key}");
            }
            assert!(texts.in_use_unknown.contains("{folder}"), "{lang:?}");
            assert!(texts.newer_library.contains("{found}"), "{lang:?}");
            assert!(texts.newer_library.contains("{supported}"), "{lang:?}");
            assert!(texts.failed.contains("{error}"), "{lang:?}");
        }
    }
}
