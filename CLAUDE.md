# Kerr · Consignes

Répondre et documenter en français. Le plan fait foi : [`../analyse-refonte-kerr/plan-rust/README.md`](../analyse-refonte-kerr/plan-rust/README.md) et ses consignes [`../analyse-refonte-kerr/CLAUDE.md`](../analyse-refonte-kerr/CLAUDE.md). Commencer par [docs/ETAT.md](docs/ETAT.md) et les dernières entrées de [docs/JOURNAL.md](docs/JOURNAL.md), puis [docs/DECISIONS.md](docs/DECISIONS.md).

- `../black-hole-gpu` est une référence en lecture seule. La lire à la révision gelée (`git show f38338a4e:chemin`).
- Une fois par copie du dépôt : `git config core.hooksPath .githooks` (format, clippy, frontières et registre avant chaque commit).
- `sh verifier.sh` passe avant de conclure.
- Seul `crates/hote` lit l'heure et crée des fils.
- L'état accepté ne lit ni horloge système, ni bibliothèque mathématique du système (`kerr_mesures::math`), ni préférence d'affichage.
- Une contribution prépare un état candidat avec `&self`. Elle n'a aucun état partagé modifiable.
- Une dépendance entre paquets se déclare dans `outils/controle/src/frontieres.rs`, avec sa raison.
- Tout défaut corrigé laisse un témoin sain et un témoin fautif, reliés dans `registre/preuves.tsv`.
- Ne jamais marquer « approuve » dans `registre/decisions.tsv` sans décision explicite de Sam.

- **Tout test qui ouvre l'application s'explique à l'écran** (demande de Sam, 31 décembre 2026) : ce que fait l'étape, ce qu'on doit voir, le temps écoulé et la durée estimée. Un parcours sans `titre` ni `etape` est refusé par le programme. Sam cite l'instant affiché, ou appuie sur B pour garder l'instant et l'écran : lire les lignes « SIGNALÉ » après chaque test.

## Façon de travailler (décision de Sam, 30 décembre 2026)

- **Un commit par phase ou par sous-unité**, poussé sur `main`. Chaque commit passe ses essais seul. Le message dit ce qui change et ce qui le prouve.
- **Suivi au niveau AAA.** Chaque lot met à jour, dans son propre commit, [docs/ETAT.md](docs/ETAT.md) (tableau courant) et [docs/JOURNAL.md](docs/JOURNAL.md) (entrée datée : contribution au jalon, preuve et où la voir, défauts trouvés, limites, suite). Distinguer proposé, écrit, vérifié, mesuré. Une vérification omise se dit.
- **Les essais longs ou gourmands vont sur GitHub Actions**, pas sur les Mac de Sam : mutations, explorations profondes, endurance, matrices de cibles. Sur les Mac : ce qui tient en une minute environ. Aucune tâche programmée de nuit.
- **Tout ce qui dessine sur ce Mac ou sur kerr-mini passe par la file du labo** (demande de Sam, 31 décembre 2026) : fenêtre du jeu, `kerr-capture`, `kerr-sonde`, essais de `kerr-rendu`. `sh outils/file.sh "<étiquette>" <minutes> [--calm] -- <commande>`, `--calm` pour une mesure de vitesse. `validation.sh`, `reference.sh`, `autonomie.sh` et `verifier.sh` le font seuls, `kerr-controle file` le vérifie. Une seule prise courte pour toute une série d'images. Compiler avant, hors de la file, en `nice` et quatre cœurs au plus. Sur le Mac mini : `~/.kerr-lab/bin/file-labo --host kerr-mini …`. Ne jamais poser de verrou à la main.
- S'il faut vraiment une longue série locale : une à la fois, `-j 1`, `nice -n 15`, en prévenant les autres sessions.
