//! French / English UI strings. Keys are plain &str to keep it lightweight.

use crate::config::Language;
use chrono::{Datelike, Timelike};

pub fn t(lang: Language, key: &str) -> &'static str {
    use Language::*;
    match (key, lang) {
        ("back", Fr) => "Retour",
        ("back", En) => "Back",
        ("select", Fr) => "Choisir",
        ("select", En) => "Select",
        ("change", Fr) => "Modifier",
        ("change", En) => "Change",
        ("nothing_playing", Fr) => "Rien en lecture",
        ("nothing_playing", En) => "Nothing playing",
        ("nothing_hint", Fr) => "Lance une chanson dans Spotify sur ton Mac",
        ("nothing_hint", En) => "Play a song in Spotify on your Mac",
        ("ad", Fr) => "Publicité",
        ("ad", En) => "Advertisement",
        ("games", Fr) => "Jeux",
        ("games", En) => "Games",
        ("turn", Fr) => "Tourner",
        ("turn", En) => "Turn",
        ("play", Fr) => "Jouer",
        ("play", En) => "Play",
        ("game_one", Fr) => "jeu",
        ("game_one", En) => "game",
        ("game_many", Fr) => "jeux",
        ("game_many", En) => "games",
        ("ra_menu", Fr) => "Menu RetroArch",
        ("ra_menu", En) => "RetroArch menu",
        ("ra_menu_sub", Fr) => "Émulateurs, manettes",
        ("ra_menu_sub", En) => "Cores, controllers",
        ("no_games", Fr) => "Aucun jeu trouvé",
        ("no_games", En) => "No games found",
        ("no_games_hint", Fr) => "Ajoute des jeux dans roms/<console>/ puis synchronise",
        ("no_games_hint", En) => "Add games to roms/<console>/ then sync",
        ("core_missing", Fr) => "Émulateur manquant",
        ("core_missing", En) => "Missing emulator",
        ("settings", Fr) => "Paramètres",
        ("settings", En) => "Settings",
        ("on", Fr) => "Oui",
        ("on", En) => "On",
        ("off", Fr) => "Non",
        ("off", En) => "Off",
        ("never", Fr) => "Jamais",
        ("never", En) => "Never",
        ("pi_only", Fr) => "Sur le Pi seulement",
        ("pi_only", En) => "Pi only",
        ("confirm", Fr) => "Appuie encore pour confirmer",
        ("confirm", En) => "Press again to confirm",
        ("saved_fail", Fr) => "Impossible d'enregistrer",
        ("saved_fail", En) => "Could not save",
        ("never_seen", Fr) => "Jamais vu",
        ("never_seen", En) => "Never seen",
        ("connected", Fr) => "Connecté",
        ("connected", En) => "Connected",
        ("last_seen", Fr) => "Vu il y a",
        ("last_seen", En) => "Seen",
        ("ago", Fr) => "",
        ("ago", En) => " ago",
        ("unknown", Fr) => "Inconnue",
        ("unknown", En) => "Unknown",
        // Sections
        ("sec_auto", Fr) => "Automatisation",
        ("sec_auto", En) => "Automation",
        ("sec_screen", Fr) => "Écran et veille",
        ("sec_screen", En) => "Screen and sleep",
        ("sec_lang", Fr) => "Langue et heure",
        ("sec_lang", En) => "Language and time",
        ("sec_input", Fr) => "Manettes",
        ("sec_input", En) => "Controllers",
        ("wiimote_hold", Fr) => "Wiimote tenue",
        ("wiimote_hold", En) => "Wii Remote held",
        ("sideways", Fr) => "À l'horizontale",
        ("sideways", En) => "Sideways",
        ("upright", Fr) => "À la verticale",
        ("upright", En) => "Upright",
        ("wiimote", Fr) => "Wiimote",
        ("wiimote", En) => "Wii Remote",
        ("not_detected", Fr) => "Non détectée",
        ("not_detected", En) => "Not detected",
        ("connected_f", Fr) => "Connectée",
        ("connected_f", En) => "Connected",
        ("sec_mac", Fr) => "Mac et réseau",
        ("sec_mac", En) => "Mac and network",
        ("sec_system", Fr) => "Système",
        ("sec_system", En) => "System",
        // Settings
        ("auto_open", Fr) => "Ouvrir Spotify à la lecture",
        ("auto_open", En) => "Open Spotify on play",
        ("auto_close", Fr) => "Fermer Spotify après pause",
        ("auto_close", En) => "Close Spotify after pause",
        ("hb_shutdown", Fr) => "Éteindre si le Mac dort",
        ("hb_shutdown", En) => "Power off when Mac sleeps",
        ("boot_start", Fr) => "Démarrer au boot du Pi",
        ("boot_start", En) => "Start at Pi boot",
        ("ambient", Fr) => "Horloge flottante après",
        ("ambient", En) => "Floating clock after",
        ("black", Fr) => "Écran noir après",
        ("black", En) => "Black screen after",
        ("overscan", Fr) => "Marge d'écran",
        ("overscan", En) => "Screen margin",
        ("language", Fr) => "Langue",
        ("language", En) => "Language",
        ("clock_style", Fr) => "Style de l'horloge",
        ("clock_style", En) => "Clock style",
        ("clock_fmt", Fr) => "Format de l'heure",
        ("clock_fmt", En) => "Clock format",
        ("bridge", Fr) => "Bridge Mac",
        ("bridge", En) => "Mac bridge",
        ("address", Fr) => "Adresse du Pi",
        ("address", En) => "Pi address",
        ("token", Fr) => "Jeton",
        ("token", En) => "Token",
        ("reboot", Fr) => "Redémarrer le Pi",
        ("reboot", En) => "Reboot the Pi",
        ("poweroff", Fr) => "Éteindre le Pi",
        ("poweroff", En) => "Power off the Pi",
        ("quit", Fr) => "Quitter le launcher",
        ("quit", En) => "Quit the launcher",
        ("version", Fr) => "Version",
        ("version", En) => "Version",
        _ => "?",
    }
}

const DAYS_FR: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS_FR: [&str; 12] = [
    "janvier", "février", "mars", "avril", "mai", "juin",
    "juillet", "août", "septembre", "octobre", "novembre", "décembre",
];
const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
];

/// "vendredi 30 octobre" / "Friday, October 30" (home panel).
pub fn short_date<D: Datelike>(lang: Language, d: &D) -> String {
    let wd = d.weekday().num_days_from_monday() as usize;
    let m = d.month0() as usize;
    match lang {
        Language::Fr => format!("{} {} {}", DAYS_FR[wd], d.day(), MONTHS_FR[m]),
        Language::En => format!("{}, {} {}", DAYS_EN[wd], MONTHS_EN[m], d.day()),
    }
}

pub fn clock_style_name(lang: Language, s: crate::config::ClockStyle) -> &'static str {
    use crate::config::ClockStyle::*;
    match (s, lang) {
        (Glass, Language::Fr) => "Verre",
        (Glass, Language::En) => "Glass",
        (Plasma, _) => "Plasma",
        (Waves, Language::Fr) => "Vagues",
        (Waves, Language::En) => "Waves",
        (Retro, Language::Fr) => "Rétro",
        (Retro, Language::En) => "Retro",
        (Spiro, Language::Fr) => "Spirographe",
        (Spiro, Language::En) => "Spirograph",
    }
}

/// "vendredi 30 octobre 2026" / "Friday, October 30, 2026".
pub fn long_date<D: Datelike>(lang: Language, d: &D) -> String {
    let wd = d.weekday().num_days_from_monday() as usize;
    let m = d.month0() as usize;
    match lang {
        Language::Fr => format!("{} {} {} {}", DAYS_FR[wd], d.day(), MONTHS_FR[m], d.year()),
        Language::En => format!("{}, {} {}, {}", DAYS_EN[wd], MONTHS_EN[m], d.day(), d.year()),
    }
}

/// Returns (time, suffix): ("14:05", "") or ("2:05", "PM").
pub fn time<T: Timelike>(h24: bool, t: &T) -> (String, &'static str) {
    if h24 {
        (format!("{}:{:02}", t.hour(), t.minute()), "")
    } else {
        let (pm, h) = t.hour12();
        (format!("{}:{:02}", h, t.minute()), if pm { "PM" } else { "AM" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn dates() {
        let d = NaiveDate::from_ymd_opt(2026, 10, 30).unwrap();
        assert_eq!(long_date(Language::Fr, &d), "vendredi 30 octobre 2026");
        assert_eq!(short_date(Language::Fr, &d), "vendredi 30 octobre");
        assert_eq!(short_date(Language::En, &d), "Friday, October 30");
        assert_eq!(long_date(Language::En, &d), "Friday, October 30, 2026");
    }

    #[test]
    fn twelve_hour() {
        let t = chrono::NaiveTime::from_hms_opt(14, 5, 0).unwrap();
        assert_eq!(time(false, &t), ("2:05".to_string(), "PM"));
        assert_eq!(time(true, &t), ("14:05".to_string(), ""));
    }
}
