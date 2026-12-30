# Kerr · Consignes

Répondre et documenter en français. Le plan fait foi : [`../analyse-refonte-kerr/plan-rust/README.md`](../analyse-refonte-kerr/plan-rust/README.md) et ses consignes [`../analyse-refonte-kerr/CLAUDE.md`](../analyse-refonte-kerr/CLAUDE.md). Commencer par [docs/ETAT.md](docs/ETAT.md), puis [docs/DECISIONS.md](docs/DECISIONS.md).

- `../black-hole-gpu` est une référence en lecture seule. La lire à la révision gelée (`git show f38338a4e:chemin`).
- `sh verifier.sh` passe avant de conclure.
- L'état accepté ne lit ni horloge système, ni bibliothèque mathématique du système (`kerr_mesures::math`), ni préférence d'affichage.
- Une contribution prépare un état candidat avec `&self`. Elle n'a aucun état partagé modifiable.
- Une dépendance entre paquets se déclare dans `outils/controle/src/frontieres.rs`, avec sa raison.
- Tout défaut corrigé laisse un témoin sain et un témoin fautif, reliés dans `registre/preuves.tsv`.
- Ne jamais marquer « approuve » dans `registre/decisions.tsv` sans décision explicite de Sam.
- Mettre à jour `docs/ETAT.md` à chaque lot : fait, vérifié, non vérifié.
