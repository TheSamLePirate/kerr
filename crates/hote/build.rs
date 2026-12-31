//! Révision du dépôt, notée dans les vues et les films : sans elle, une image ne dit pas quel programme l'a faite.

fn main() {
    let git = |a: &[&str]| {
        let s = std::process::Command::new("git").args(a).output().ok()?;
        let t = String::from_utf8(s.stdout).ok()?;
        s.status.success().then(|| t.trim().to_owned())
    };
    let revision = git(&["rev-parse", "--short=10", "HEAD"]).map_or("inconnue".into(), |r| {
        // Des fichiers suivis et changés : cette révision ne suffit pas à refaire le programme.
        let propre = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| s.is_empty());
        if propre { r } else { format!("{r}+") }
    });
    println!("cargo::rustc-env=KERR_REVISION={revision}");
    for f in ["HEAD", "index", "logs/HEAD"] {
        if let Some(p) = git(&["rev-parse", "--path-format=absolute", "--git-path", f]) {
            println!("cargo::rerun-if-changed={p}");
        }
    }
}
