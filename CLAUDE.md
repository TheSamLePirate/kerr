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

## Avant chaque choix technique (demande de Sam, 31 décembre 2026)

1. **Commencer par Black Hole GPU.** Le jeu web poursuivait déjà les mêmes ambitions. Rechercher à la révision gelée l’idée, les usages, le code réellement exécuté (y compris les shaders assemblés), les essais, images, mesures et incidents. Distinguer les acquis à préserver, les défauts déjà corrigés à rejouer et les limites dues au Web, au compilateur ou à l’architecture. Réévaluer ces choix dans Kerr. Le passage au natif ne garantit aucun gain.
2. **Toujours faire une recherche technique externe** avant de choisir, d’implémenter ou de revoir une technique. Consulter les travaux récents et les références établies, les publications, les dépôts GitHub, leurs sources, limites et licences. Exemples pour le rendu, [Cloud Lab](https://github.com/lovisdotio/cloud-lab) et [ProcThreeTree](https://github.com/SamG-Coder/ProcThreeTree). Chercher aussi les alternatives apparues depuis la dernière étude. Vérifier séparément les droits du code, des données et des ressources générées.
3. **Filtrer selon les capacités réellement requises.** Chercher une voie commune au Mac mini M1 et au M1 Max sous Metal et à Windows x64 sous D3D12, avec wgpu/WGSL. Aucun besoin obligatoire de RTX, DXR, CUDA ou de lancer de rayons matériel. Distinguer la préparation hors ligne du coût en jeu. Examiner ce que l’on peut partager et chiffrer mémoire, transferts, compilation à froid, coût de mise à jour et stabilité en mouvement. Une idée publiée pour un GPU haut de gamme peut avoir une variante portable.
4. **Justifier le choix dans le cahier ou le journal du lot.** Dater les sources et révisions, comparer à l’existant et à une alternative crédible, expliquer les rejets et indiquer l’essai qui ferait changer d’avis. Séparer résultats publiés, estimations et mesures de Kerr. Vérifier sur les deux Mac et sur Windows matériel avant de conclure, à qualité égale puis à coût égal. Voir les études sur [le rendu continu](../analyse-refonte-kerr/plan-rust/17-analyse-rendu-continu.md), [les nuages et les arbres](../analyse-refonte-kerr/plan-rust/18-recherche-rendu.md) et [la ville à 300 km/h](../analyse-refonte-kerr/plan-rust/19-ville.md).

## Façon de travailler (décision de Sam, 30 décembre 2026)

- **Un commit par phase ou par sous-unité**, poussé sur `main`. Chaque commit passe ses essais seul. Le message dit ce qui change et ce qui le prouve.
- **Suivi au niveau AAA.** Chaque lot met à jour, dans son propre commit, [docs/ETAT.md](docs/ETAT.md) (tableau courant) et [docs/JOURNAL.md](docs/JOURNAL.md) (entrée datée : contribution au jalon, preuve et où la voir, défauts trouvés, limites, suite). Distinguer proposé, écrit, vérifié, mesuré. Une vérification omise se dit.
- **Les essais longs ou gourmands vont sur GitHub Actions**, pas sur les Mac de Sam : mutations, explorations profondes, endurance, matrices de cibles. Sur les Mac : ce qui tient en une minute environ. Aucune tâche programmée de nuit.
- **Le Mac mini est réservé à d'autres sessions** (Sam, 31 décembre 2026 au soir), jusqu'à ce qu'il le rende : aucun dessin, calcul ni mesure de Kerr n'y tourne. Écrire « non mesuré sur kerr-mini » et ajouter le relevé à faire dans `docs/ETAT.md`.
- **Tout ce qui dessine sur ce Mac ou sur kerr-mini passe par la file du labo** (demande de Sam, 31 décembre 2026) : fenêtre du jeu, `kerr-capture`, `kerr-sonde`, essais de `kerr-rendu`. `sh outils/file.sh "<étiquette>" <minutes> [--calm] -- <commande>`, `--calm` pour une mesure de vitesse. `validation.sh`, `reference.sh`, `autonomie.sh` et `verifier.sh` le font seuls, `kerr-controle file` le vérifie. Une seule prise courte pour toute une série d'images. Compiler avant, hors de la file, en `nice` et quatre cœurs au plus. Sur le Mac mini, rien ne tourne hors de la file (règle du coordinateur des sessions, après une copie qui a faussé un relevé), ni copie, ni décompression, ni duplication : `sh outils/mini.sh copier …` puis `sh outils/mini.sh lancer …`. Seule une lecture d'état se fait à côté. Prévenir, et attendre la réponse avant d'agir. Ne jamais poser de verrou à la main.
- S'il faut vraiment une longue série locale : une à la fois, `-j 1`, `nice -n 15`, en prévenant les autres sessions.
