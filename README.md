# Kerr

Simulation native en Rust, de l'orbite au sol. Mac Apple Silicon et Windows x64. Refonte de
[Black Hole GPU](https://github.com/TheSamLePirate/black-hole-gpu), qui sert de référence et n'est jamais modifié d'ici. Le plan vit à côté, dans `../analyse-refonte-kerr`.

**État au 30 décembre 2026.** J00 ouvert, J01 écrit, J02 en cours. Aucun jalon clos. Rien à voir à l'écran : le noyau tourne sans fenêtre.
Détail et suite : [docs/ETAT.md](docs/ETAT.md).

| Paquet | Rôle |
|---|---|
| `crates/mesures` | Unités, temps exact, repères, identités, relevé d'état, fonctions mathématiques identiques partout |
| `crates/monde` | WGS 84, géodésie, repère tangent |
| `crates/session` | Autorité du temps et des ordres, transactions, journal, relecture |
| `crates/services` | Règles des opérations externes et des files de travail |
| `crates/hote` | Horloge, fils d'exécution et disque réels |
| `crates/rendu` | Périphérique graphique et épreuves des adaptateurs |
| `crates/simulation` | Familles de simulation. Aujourd'hui : corps libre képlérien |
| `hotes/banc` | Hôte sans écran, partie de sortie J01 |
| `hotes/sonde` | Quel adaptateur tourne, et rend-il les bons résultats |
| `outils/controle` | Registre J00 et frontières entre paquets |
| `registre/` | Inventaire, décisions, preuves |
| `oracles/` | Tables de référence PROJ, SPICE et mpmath |

```sh
sh verifier.sh                          # contrôles locaux, la CI fait Linux et Windows
cargo run -p kerr-banc -- j01           # deux sessions, 60 et 144 Hz, puis relecture
cargo run -p kerr-sonde                 # adaptateur graphique de cette machine
cargo run -p kerr-controle -- verifier  # état du registre
```

## Reproduire les oracles

```sh
uv run --with spiceypy==6.0.0 --with mpmath==1.3.0 oracles/generer.py ../black-hole-gpu/assets/kernels/naif0012.tls
```

Le noyau NAIF attendu a pour SHA-256 `678e32bd…a039b`. PROJ 9.7.1.

## Licence

GNU GPL, version 2 ou, au choix, toute version ultérieure ([LICENSE](LICENSE)). © 2026 TheSamLePirate. Les raisons et le sort de chaque ressource sont dans [docs/DECISIONS.md](docs/DECISIONS.md) (D-013, D-014). Aucune ressource de l'ancien jeu n'est présente ici.
