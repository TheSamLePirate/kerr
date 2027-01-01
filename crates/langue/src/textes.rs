//! Le catalogue : d'abord le français, puis l'anglais. Entre crochets, le nombre de valeurs.

use crate::Texte;

macro_rules! textes {
    ($($(#[$d:meta])* $nom:ident $([$n:literal])? : $fr:literal, $en:literal;)*) => {
        $($(#[$d])* pub const $nom: Texte<{ 0 $(+ $n)? }> = Texte::nouveau($fr, $en);)*
        /// Tout le catalogue, pour les contrôles.
        pub const TOUS: &[(&str, [&str; 2])] = &[$((stringify!($nom), [$fr, $en])),*];
    };
}

textes! {
    // Accueil
    REPRENDRE: "Reprendre", "Resume";
    COMMENCER_ICI: "Commencer ici", "Start here";
    CHOISIR_UN_DEPART: "Choisir un départ", "Choose a start";
    SAUVEGARDER: "Sauvegarder", "Save";
    ROUVRIR_LA_SAUVEGARDE: "Rouvrir la sauvegarde", "Load the saved game";
    REGLER_L_IMAGE: "Régler l'image", "Picture settings";
    SON[1]: "Son : {0} %", "Sound: {0}%";
    SON_COUPE: "Son : coupé", "Sound: off";
    TOUCHES: "Touches", "Keys";
    PLEIN_ECRAN: "Plein écran", "Full screen";
    /// Écrit dans les deux langues : il se retrouve même quand on ne lit pas celle de l'écran.
    LANGUE: "Langue : français (English)", "Language: English (français)";
    QUITTER: "Quitter", "Quit";
    RETOUR: "Retour", "Back";

    // Tableau
    PREPARATION: "Préparation de la scène", "Preparing the scene";
    RAPPEL: "[W] [A] [S] [D]  avancer     Flèches  regarder     H  aide", "[W] [A] [S] [D]  move     Arrows  look     H  help";
    FILM_EN_COURS[1]: "Film {0}", "Recording {0}";
    DATE_UTC[1]: "Date UTC   {0}_", "UTC date   {0}_";
    VALIDER_ANNULER: "Entrée pour valider, Échap pour annuler", "Enter to confirm, Esc to cancel";
    FIN_DES_DATES: "Fin des dates calculées : choisis une autre date (T)", "End of the computed dates: choose another date (T)";
    EN_PAUSE: "En pause", "Paused";
    SECONDES_INCONNUES: "Secondes intercalaires futures inconnues", "Future leap seconds unknown";
    ALTITUDE[1]: "Altitude {0}", "Altitude {0}";
    DU_SOL[1]: "À {0} du sol", "{0} above the ground";
    VITESSE[1]: "Vitesse {0}", "Speed {0}";
    MONTE[1]: ", monte à {0}", ", climbing at {0}";
    DESCEND[1]: ", descend à {0}", ", descending at {0}";
    NORD: "N", "N";
    EST: "E", "E";
    SUD: "S", "S";
    OUEST: "O", "W";
    DEPUIS[2]: "depuis {0}, à {1}", "from {0}, {1} away";
    TOURNE_AVEC_LE_CORPS: "tourne avec le corps", "turning with the body";
    FACE_AUX_ETOILES: "face aux étoiles", "fixed to the stars";
    CHAMP[2]: "Champ {0}°, {1}", "Field of view {0}°, {1}";
    EXPOSITION[1]: ", exposition {0}", ", exposure {0}";
    MILLIONS_DE_KM[1]: "{0} millions de km", "{0} million km";
    TEMPS_REEL: "temps réel", "real time";
    FOIS_LE_TEMPS_REEL[1]: "{0} fois le temps réel", "{0} times real time";
    PAR_SECONDE[2]: "{0} {1} par seconde", "{0} {1} per second";
    MINUTES_COURT: "min", "min";
    HEURES_COURT: "h", "h";
    UN_JOUR: "jour", "day";
    DES_JOURS: "jours", "days";
    UNE_MINUTE: "une minute environ", "about a minute";
    DES_MINUTES[1]: "{0} minutes environ", "about {0} minutes";
    DES_HEURES[1]: "{0} heures environ", "about {0} hours";

    // Bandeau d'un test. Les étapes d'un test restent dans la langue où elles sont écrites.
    TEST[3]: "TEST · {0} · étape {1} sur {2}", "TEST · {0} · step {1} of {2}";
    A_VOIR[1]: "À voir : {0}", "To check: {0}";
    SIGNALER: "B  signaler un problème", "B  report a problem";
    FENETRE_REDUITE[3]: "{0} · fenêtre réduite exprès, image de {1} × {2} points", "{0} · window made small on purpose, {1} × {2} pixel picture";
    CHANGEMENT[2]: "changement {0} sur {1}", "change {0} of {1}";
    RIEN_A_SIGNALER: "Rien à signaler hors d'un test : P enregistre l'image", "Nothing to report outside a test: P saves the picture";
    PROBLEME_NOTE[1]: "Problème noté à {0}", "Problem noted at {0}";

    // Réglages de l'image
    REGLAGES_PIED: "flèches : choisir et changer     R : fermer", "arrows: choose and change     R: close";
    NIVEAU: "Niveau", "Quality";
    DEFINITION: "Définition de l'image", "Picture resolution";
    TENIR_30: "L'alléger sous 30 images par seconde", "Lighten it below 30 frames per second";
    ETOILES: "Étoiles toujours visibles", "Stars always visible";
    NUAGES: "Nuages", "Clouds";
    VOLUME: "Volume des nuages", "Cloud volume";
    FINESSE_NUAGES: "Finesse des nuages", "Cloud detail";
    OMBRES_NUAGES: "Ombres des nuages", "Cloud shadows";
    OMBRES_AIR: "Ombres des nuages dans l'air", "Cloud shadows in the air";
    RELIEF: "Relief de la Terre", "Earth relief";
    OMBRES_RELIEF: "Ombres du relief", "Relief shadows";
    DETAIL_LUNE: "Petits cratères ajoutés", "Small craters added";
    DETAIL_SOL: "Matière du sol ajoutée", "Ground texture added";
    AIR: "Atmosphère", "Atmosphere";
    REFLETS: "Reflets sur l'eau", "Reflections on water";
    VILLES: "Lumières des villes", "City lights";
    HALO: "Halo des sources vives", "Glow around bright lights";
    CONTRASTE: "Contraste", "Contrast";
    COULEUR: "Couleur", "Colour";
    OMBRES_OUVERTES: "Ombres ouvertes, comme l'œil", "Open shadows, as the eye sees";
    NEUTRE: "Image neutre, sans développement", "Neutral picture, no grading";
    ECONOME: "économe", "light";
    EQUILIBRE: "équilibré", "balanced";
    BEAU: "beau", "high";
    MAXIMUM: "maximum", "maximum";
    PERSONNEL: "personnel", "custom";
    PLEINE: "pleine", "full";
    MOITIE: "moitié", "half";
    TIERS: "tiers", "third";
    QUART: "quart", "quarter";
    PLATS: "plats", "flat";
    PAS[1]: "{0} pas", "{0} steps";
    OUI: "oui", "yes";
    NON: "non", "no";
    POUR_CENT[1]: "{0} %", "{0}%";

    // Messages
    PARTIE_SAUVEGARDEE: "Partie sauvegardée", "Game saved";
    SAUVEGARDE_IMPOSSIBLE: "Sauvegarde impossible", "Could not save";
    DOSSIER_INACCESSIBLE: "Dossier des sauvegardes inaccessible", "The saved games folder cannot be opened";
    AUCUNE_SAUVEGARDE: "Aucune sauvegarde lisible", "No readable saved game";
    PARTIE_DIFFERENTE: "La partie rouverte n'est pas celle qui a été sauvegardée", "The game loaded is not the one that was saved";
    PARTIE_ROUVERTE: "Partie rouverte", "Game loaded";
    PRECEDENTE_ROUVERTE: "Dernière sauvegarde illisible : la précédente est rouverte", "Last saved game unreadable: the one before is loaded";
    VUE_ROUVERTE: "Vue rouverte, temps arrêté : Espace pour repartir", "View reopened, time stopped: Space to go on";
    VUE_IMPOSSIBLE: "Vue impossible", "This view cannot be shown";
    VUE_NOTEE[1]: "Vue {0} notée et copiée : il suffit de coller", "View {0} saved and copied: just paste it";
    VUE_NOTEE_DANS[2]: "Vue {0} notée dans {1}", "View {0} saved in {1}";
    VUE_CITEE[4]: "Vue {0} de Kerr : {1}. Fichier : {2}. Les {3} s d'avant : vue-{0}-moment.txt, à côté", "Kerr view {0}: {1}. File: {2}. The {3} s before it: vue-{0}-moment.txt, next to it";
    VUE_PLACE[3]: "{0}, longitude {1}°, latitude géocentrique {2}°", "{0}, longitude {1}°, geocentric latitude {2}°";
    VUE_DU_SOL[1]: ", à {0} du sol", ", {0} above the ground";
    VUE_DU_CENTRE[1]: ", à {0} du centre", ", {0} from the centre";
    VUE_REGARD[1]: ", regard vers {0}", ", looking at {0}";
    TROP_DE_VUES: "trop de vues", "too many views";
    VUE_NON_NOTEE: "Vue non notée", "View not saved";
    SCENE_NON_CHARGEE: "Scène non chargée : un de ses fichiers manque ou est abîmé", "Scene not loaded: one of its files is missing or damaged";
    DATES_CALCULEES[2]: "Dates calculées du {0} au {1}", "Dates computed from {0} to {1}";
    AVANT_1972: "Dates refusées avant 1972 : le temps universel n'avançait pas encore par secondes entières", "Dates before 1972 refused: universal time did not yet move by whole seconds";
    REFUSE: "Geste refusé", "Action refused";
    VALEUR_REFUSEE: "Valeur refusée", "Value refused";
    DATE_ATTENDUE: "Date attendue : 2026-08-12 17:46", "Date expected: 2026-08-12 17:46";
    SOURIS_NON_PRISE: "Le système ne laisse pas prendre la souris", "The system will not let the mouse be captured";
    SOURIS_PRISE: "La souris tourne le regard. Tab ou Échap pour la rendre", "The mouse turns your gaze. Tab or Esc to release it";
    IMAGE_ALLEGEE[1]: "Image allégée à {0} pour tenir 30 images par seconde", "Picture lightened to {0} to keep 30 frames per second";
    IMAGE_REVENUE[1]: "Image de nouveau à {0}", "Picture back to {0}";
    REGLAGES_NON_GARDES: "Réglages non gardés", "Settings not kept";
    IMAGE_ENREGISTREE[1]: "Image : {0}", "Picture: {0}";
    IMAGE_NON_ENREGISTREE: "Image non enregistrée", "Picture not saved";
    CAUSE[2]: "{0} : {1}", "{0}: {1}";
    DISQUE_PLEIN: "disque plein", "disk full";
    ACCES_REFUSE: "accès refusé", "access denied";
    FICHIER_ABSENT: "fichier ou dossier absent", "file or folder missing";

    // Film
    ON_FILME[1]: "On filme. Place pour {0}", "Recording. Room for {0}";
    FILM_IMPOSSIBLE: "Film impossible", "Cannot record";
    FILM_FENETRE: "cet écran ne se laisse pas filmer", "this screen cannot be recorded";
    FILM_SYSTEME: "pas encore possible sur ce système", "not available on this system yet";
    FILM_PLACE: "moins de 2 Go libres sur le disque", "less than 2 GB free on the disk";
    FILM_ARRETE: "Film arrêté : l'encodeur du système a échoué", "Recording stopped: the system encoder failed";
    FILM_NON_TERMINE: "Film non terminé", "Recording not finished";
    FILM_TROP_COURT: "Film trop court : rien à garder", "Recording too short: nothing to keep";
    FILM_ECRIT[2]: "Film : {0}, {1} s", "Recording: {0}, {1} s";
    UNE_MANQUEE: ", 1 image manquée", ", 1 frame missed";
    DES_MANQUEES[1]: ", {0} images manquées", ", {0} frames missed";
    FILM_DISQUE: ", arrêté : moins de 1 Go libre", ", stopped: less than 1 GB free";

    // TARS
    T_INVITE[1]: "TARS, {0}_", "TARS, {0}_";
    T_AIDE_SAISIE: "Écris un ordre, puis Entrée. « aide » donne des exemples", "Type an order, then Enter. Type help for examples";
    T_EXEMPLES: "Essaie : va au-dessus de Paris à 18 h, puis filme. Descends à 800 m. Le 12 août. Cache les nuages. Annule", "Try: fly over London at 6 pm, then record. Climb to 3 km. August 12. Hide the clouds. Undo";
    T_INCOMPRIS[1]: "Je n'ai pas compris « {0} ». Rien n'a changé. Essaie : aide", "I did not understand \"{0}\". Nothing has changed. Try: help";
    T_RIEN: "Dis-moi où aller, quand, ou quoi montrer. Essaie : aide", "Tell me where to go, when, or what to show. Try: help";
    T_TROP_LONG: "C'est trop à la fois. Huit ordres au plus, rien n'a changé", "That is too much at once. Eight orders at most, nothing has changed";
    T_INTERROMPU: "Je m'arrête : tu as repris la main", "I stop here: you have taken over";
    T_REFUSE[1]: "Impossible : {0}. Rien n'a changé", "Impossible: {0}. Nothing has changed";
    T_REPONSE[1]: "TARS : {0}", "TARS: {0}";
    T_DATE_ABSENTE: "cette date n'existe pas cette année-là", "there is no such date that year";
    T_RIEN_A_ANNULER: "Rien à annuler", "Nothing to undo";
    T_HEURE[1]: "{0} UTC", "{0} UTC at the clock";
    T_JOUR[1]: "le {0}", "on {0}";
    T_DATE[2]: "le {0} à {1} UTC", "{0} at {1} UTC";
    T_REGARDER[1]: "regard vers {0}", "looking at {0}";
    T_HAUTEUR[1]: "à {0} du sol", "{0} above the ground";
    T_REPRENDRE: "le temps reprend", "time moves again";
    T_PLUS_VITE: "le temps accélère", "time speeds up";
    T_MOINS_VITE: "le temps ralentit", "time slows down";
    T_AVANCER[1]: "plus tard de {0}", "{0} later";
    T_RECULER[1]: "plus tôt de {0}", "{0} earlier";
    T_DEPART: "retour au départ de la scène", "back to the start of the scene";
    T_FAIT: "fait", "done";
    T_FILMER: "je filme", "recording";
    T_FILM_FIN: "fin du film", "recording stopped";
    T_PHOTO: "photo", "picture";
    T_CADRAN: "cadran affiché", "dial shown";
    T_SANS_CADRAN: "cadran caché", "dial hidden";
    T_NOTER: "vue notée", "view saved";
    T_ANNULER: "retour à l'état d'avant", "back to where we were";
    T_SEMAINE: "semaine", "week";
    T_SEMAINES: "semaines", "weeks";
    T_UNE_HEURE: "heure", "hour";
    T_DES_HEURES: "heures", "hours";
    T_MINUTE: "minute", "minute";
    T_MINUTES: "minutes", "minutes";
    T_SECONDE: "seconde", "second";
    T_SECONDES: "secondes", "seconds";
    R_PLACE[3]: "Au-dessus de {0}, {1}, à {2} du sol", "Over {0}, {1}, {2} above the ground";
    R_LOIN[2]: "Près de {0}, à {1} d'altitude", "Near {0}, {1} up";
    R_HEURE[2]: "Le {0}, {1} UTC", "{0}, {1} UTC";

    // Mesures
    IMAGES_PAR_SECONDE[1]: "{0} images/s", "{0} frames/s";
    PERIODE[2]: "période {0} ms, pire {1}", "period {0} ms, worst {1}";
    PROCESSEUR[1]: "processeur {0} ms", "processor {0} ms";
    GPU[1]: "GPU {0} ms", "GPU {0} ms";
    GESTE_A_IMAGE[1]: "geste à image {0} ms", "input to picture {0} ms";
    ETAPE_CORPS: "corps", "bodies";
    ETAPE_CIEL: "ciel", "sky";
    ETAPE_HALO: "halo", "glow";
    ETAPE_SORTIE: "sortie", "output";
    MESURE_DEFINITION[1]: "définition {0}", "resolution {0}";

    // Aide : touches. Une lettre entre crochets droits est une place sur le clavier, pas un caractère.
    T_DEPLACER: "[W] [A] [S] [D]", "[W] [A] [S] [D]";
    T_MONTER: "[E]  [Q]", "[E]  [Q]";
    T_FLECHES: "Flèches", "Arrows";
    T_MAJ: "Maj", "Shift";
    T_GLISSER: "Glisser", "Drag";
    T_CLIC_DROIT: "Clic droit", "Right button";
    T_MOLETTE: "Molette", "Wheel";
    T_CLIC: "Clic sur un corps", "Click on a body";
    T_CHAMP: "[X]  [Z]", "[X]  [Z]";
    T_ENTREE: "Entrée", "Enter";
    T_ESPACE: "Espace", "Space";
    T_ECHAP: "Échap", "Esc";

    // Aide : effets
    A_DEPLACER: "avancer vers où l'on regarde, aller à gauche, reculer, à droite", "move where you look, go left, back, right";
    A_MONTER: "monter, descendre", "go up, go down";
    A_FLECHES: "tourner le regard", "look around";
    A_MAJ: "tenue avec ces touches : quatre fois plus vite", "held with these keys: four times faster";
    A_GLISSER: "tourner autour du corps ; près du sol, tourner la tête", "turn around the body; near the ground, turn your head";
    A_CLIC_DROIT: "glisser pour tourner la tête, à toute hauteur", "drag to turn your head, at any height";
    A_TAB: "la souris tourne le regard sans appuyer ; Tab ou Échap la rend", "the mouse looks around without pressing; Tab or Esc releases it";
    A_MOLETTE: "approcher, reculer", "move closer, move away";
    A_CLIC: "aller vers lui", "go to it";
    A_CORPS: "aller vers la Terre, la Lune, le Soleil", "go to Earth, the Moon, the Sun";
    A_VISER: "regarder ce corps sans bouger", "look at this body without moving";
    A_SUIVANT: "corps suivant", "next body";
    A_SOLIDAIRE: "tourner avec le corps, ou rester face aux étoiles", "turn with the body, or stay fixed to the stars";
    A_CHAMP: "resserrer, élargir le champ", "zoom in, zoom out";
    A_EXPOSER: "image plus claire, plus sombre", "brighter, darker picture";
    A_REGLER: "régler l'image : nuages, ombres, étoiles, qualité", "picture settings: clouds, shadows, stars, quality";
    A_PAUSE: "pause", "pause";
    A_VITESSE: "plus vite, moins vite", "faster, slower";
    A_REEL: "vitesse réelle", "real speed";
    A_DATE: "choisir la date", "choose the date";
    A_SAUVER: "sauvegarder, rouvrir", "save, load";
    A_SCENE: "scène suivante", "next scene";
    A_DEPART: "revenir au départ de la scène", "back to the start of the scene";
    A_IMAGE: "enregistrer l'image", "save the picture";
    A_FILMER: "filmer le jeu, sans les textes ; Y encore pour finir", "record the game, without the texts; Y again to stop";
    A_NOTER: "noter cette vue et les 30 s d'avant : à coller dans le chat", "save this view and the 30 s before it: ready to paste in the chat";
    A_CADRAN: "montrer, cacher le cap, la vitesse et la position", "show, hide heading, speed and position";
    A_TARS: "parler à TARS : où aller, quand, quoi montrer", "talk to TARS: where to go, when, what to show";
    A_MASQUER: "masquer les textes, mesures, plein écran", "hide the texts, measurements, full screen";
    A_ACCUEIL: "accueil : départs, sauvegarde, réglages, quitter", "home: starts, saved game, settings, quit";
    A_FERMER: "fermer cette aide", "close this help";
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::collections::BTreeMap;

    /// Ceux qui se disent vraiment pareil.
    const PAREILS: [&str; 15] = [
        "T_INVITE",
        "T_MINUTE",
        "T_MINUTES",
        "NORD",
        "EST",
        "SUD",
        "ALTITUDE",
        "MINUTES_COURT",
        "HEURES_COURT",
        "MAXIMUM",
        "GPU",
        "T_DEPLACER",
        "T_MONTER",
        "T_CHAMP",
        "A_PAUSE",
    ];

    #[test]
    fn rien_n_est_reste_dans_l_autre_langue() {
        for (nom, [fr, en]) in TOUS {
            assert!(*fr != *en || PAREILS.contains(nom), "{nom} : non traduit ?");
            // Le nom de l'autre langue s'écrit dans l'autre langue.
            let en = en.replace("français", "");
            let accent = en.chars().find(|c| "àâçéèêëîïôùûœÀÉÈÊ«»".contains(*c));
            assert_eq!(accent, None, "{nom} : {en}");
            // L'anglais ne met pas d'espace devant les signes doubles, le français si.
            assert!(
                ![" :", " ;", " ?", " !", " %"].iter().any(|s| en.contains(s)),
                "{nom} : {en}"
            );
            for (i, _) in fr.match_indices([':', ';', '?', '!', '%']) {
                assert!(
                    fr[..i].ends_with(' ') || nom.starts_with("DATE_A"),
                    "{nom} : {fr}"
                );
            }
            for t in [*fr, en.as_str()] {
                assert!(!t.ends_with(' ') && !t.ends_with('.'), "{nom} : {t}");
            }
        }
    }

    /// Deux textes qui se lisent pareil dans une langue et pas dans l'autre : une des deux traductions s'est trompée de sens.
    #[test]
    fn un_meme_francais_a_un_meme_anglais() {
        let mut vus: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
        for (nom, [fr, en]) in TOUS {
            if let Some((autre, dit)) = vus.insert(fr, (nom, en)) {
                assert_eq!(dit, *en, "{nom} et {autre}");
            }
        }
    }
}
