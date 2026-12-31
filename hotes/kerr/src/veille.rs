//! Rester éveillé : macOS endort une application dont la fenêtre n'a pas le clavier. Au bout de 26 secondes, le jeu tombait
//! de 115 à 9 images par seconde.

/// À garder tant que le jeu tourne. L'écran, lui, peut toujours s'éteindre.
#[cfg(target_os = "macos")]
pub fn rester_eveille() -> impl Sized {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
    let quoi = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep | NSActivityOptions::LatencyCritical;
    NSProcessInfo::processInfo()
        .beginActivityWithOptions_reason(quoi, &NSString::from_str("Kerr dessine en temps réel"))
}

#[cfg(not(target_os = "macos"))]
pub fn rester_eveille() -> impl Sized {}
