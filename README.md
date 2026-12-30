# Kerr

Simulation native en Rust, de l'orbite au sol. Mac Apple Silicon et Windows x64. Refonte de
[Black Hole GPU](https://github.com/TheSamLePirate/black-hole-gpu), qui sert de référence et n'est jamais modifié d'ici. Le plan vit à côté, dans `../analyse-refonte-kerr`.

**État au 31 décembre 2026.** J00 ouvert, J01 et J02 écrits, J03 en cours. Aucun jalon clos. Première scène jouable : Terre, Lune et Soleil.
Détail et suite : [docs/ETAT.md](docs/ETAT.md).

| | |
|---|---|
| ![Lune, région de Tycho](docs/images/tycho.jpg) | ![Vallée de Schröter](docs/images/schroter.jpg) |
| ![Europe de nuit](docs/images/europe-nuit.jpg) | ![Terre](docs/images/terre.jpg) |

Images du moteur. Données NASA : LRO, Blue Marble, Black Marble.

| Paquet | Rôle |
|---|---|
| `crates/mesures` | Unités, temps exact, repères, identités, relevé d'état, fonctions mathématiques identiques partout |
| `crates/monde` | WGS 84, géodésie, positions et orientation des astres |
| `crates/session` | Autorité du temps et des ordres, transactions, journal, relecture |
| `crates/services` | Règles des opérations externes et des files de travail |
| `crates/hote` | Horloge, fils d'exécution et disque réels |
| `crates/rendu` | Périphérique graphique, moteur des scènes, épreuves des adaptateurs |
| `crates/contenu` | Manifestes de scène, décodage et préparation des ressources |
| `crates/vue` | Caméra, passages d'un corps à l'autre, cliché immuable |
| `crates/jeu` | La partie sans fenêtre : scène, session, vue, commandes, sauvegarde |
| `crates/simulation` | Familles de simulation. Aujourd'hui : corps libre képlérien |
| `hotes/kerr` | L'application : fenêtre, gestes, fichiers |
| `hotes/capture` | Image d'une scène, sans fenêtre |
| `hotes/banc` | Hôte sans écran, partie de sortie J01 |
| `hotes/sonde` | Quel adaptateur tourne, et rend-il les bons résultats |
| `outils/controle` | Registre J00 et frontières entre paquets |
| `contenu/` | Données livrées, leur origine et les scripts qui les fabriquent |
| `registre/` | Inventaire, décisions, preuves |
| `oracles/` | Tables de référence PROJ, SPICE, ERFA et mpmath |

```sh
sh verifier.sh                          # contrôles locaux, la CI fait Linux et Windows
cargo run -p kerr-banc -- j01           # deux sessions, 60 et 144 Hz, puis relecture
cargo run --release -p kerr             # le jeu, H pour l'aide
sh contenu/telecharger.sh               # tuiles fines de la Terre et de la Lune, facultatives
sh outils/autonomie.sh                  # preuve d'autonomie sur Mac, ouvre une fenêtre
cargo run --release -p kerr-capture -- eclipse-2026 image.png
cargo run -p kerr-sonde                 # adaptateur graphique de cette machine
cargo run -p kerr-controle -- verifier  # état du registre
```

## Reproduire les oracles

```sh
uv run --with spiceypy==6.0.0 --with mpmath==1.3.0 oracles/generer.py ../black-hole-gpu/assets/kernels/naif0012.tls
uv run --with spiceypy==6.0.0 --with pyerfa==2.0.1.5 oracles/astres.py ../black-hole-gpu/assets/kernels <eopc04.1962-now>
```

`eopc04.1962-now` vient de <https://hpiers.obspm.fr/iers/eop/eopc04/>. Le noyau NAIF attendu a pour SHA-256 `678e32bd…a039b`. PROJ 9.7.1.

## Licence

GNU GPL, version 2 ou, au choix, toute version ultérieure ([LICENSE](LICENSE)). © 2026 TheSamLePirate. Les raisons et le sort de chaque ressource sont dans [docs/DECISIONS.md](docs/DECISIONS.md) (D-013, D-014). L'origine de chaque contenu est dans [contenu/ORIGINES.tsv](contenu/ORIGINES.tsv), celle du code dérivé dans [AVIS-TIERS.md](AVIS-TIERS.md).
