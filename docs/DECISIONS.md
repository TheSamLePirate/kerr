# Décisions

Une décision par entrée, datée. Une décision remplacée reste, avec le numéro de celle qui la remplace.

## Techniques, prises le 30 décembre 2026

**D-001 · Projet neuf dans `../kerr`.** Sam a demandé de commencer. Le jeu actuel et le dossier d'analyse restent séparés.

**D-002 · Gel de référence `f38338a4e`.** C'est l'instantané du plan. Les deux révisions suivantes (`0640efa65`, `0e3b57d74`) entrent au registre comme cas de non-régression DN-1 et DN-2.

**D-003 · Fonctions mathématiques en Rust pur.** `f64::sin` et ses voisines appellent la bibliothèque du système, dont les derniers bits varient d'une plateforme à l'autre. L'état accepté utilise `libm`, version fixée. Clippy refuse les méthodes concernées. Coût en vitesse : non mesuré.

**D-004 · Temps en entiers de 1/705 600 000 s.** Les cadences d'image et audio usuelles tombent juste. Aucun cumul d'arrondi, quel que soit le découpage.

**D-005 · UTC sans certitude après juin 2027.** Le Bulletin C 72 fixe TAI − UTC à 37 s jusque-là. Au-delà, le dernier décalage est prolongé et la conversion se déclare `Extrapolee`. Cela concerne la date de départ du jeu actuel, 2067.

**D-006 · Refus sans effet par construction.** `preparer(&self)` rend un état candidat. La session publie tout l'ordre ou rien. Coût : une copie de la contribution visée par ordre discret. Une famille volumineuse partagera ses données immuables.

**D-007 · Un automate déclare sa génération d'autorité.** Retour arrière l'incrémente : toute suite préparée avant est refusée, même si elle arrive plus tard. Un ordre de TARS ou d'automatisation sans génération est refusé.

**D-008 · Changer de date avec des manœuvres en attente demande un choix.** Elles ont été calculées pour l'ancienne date. L'ordre est refusé tant que l'auteur ne dit pas de les annuler.

**D-009 · Une seule dépendance externe dans le noyau.** `libm`. `proptest` ne sert qu'aux essais.

**D-010 · Sauvegarde lisible sans son schéma.** Valeurs nommées, version par entité, empreinte du contenu. Une entité inconnue est conservée au lieu de rendre la partie illisible. Un fichier de chaque version reste dans les essais et ne se régénère jamais.

**D-011 · Un axe non renouvelé revient au neutre.** Chaque axe déclare sa durée de validité, en temps simulé pour rester rejouable. Joueur, puis équipage, puis automates.

**D-012 · Dépôt public `TheSamLePirate/kerr`.** Décision de Sam, 30 décembre 2026, qui remplace le choix privé du même jour : les essais longs profitent de GitHub Actions sans quota de minutes.

**D-013 · Licence GPL 2.0 ou ultérieure.** Sam m'a laissé le choix. L'A320 et le H145 de FlightGear sont sous GPL v2, et le jeu actuel en a porté des systèmes entiers (`src/a320/systems/nasal`). Reprendre ces systèmes sous une licence plus permissive n'est pas possible. « Ou ultérieure » garde la porte ouverte aux éléments GPL v3. Le code écrit pour Kerr reste celui de Sam, qui peut le proposer aussi sous une autre licence. Ceci est une lecture des licences, pas un avis juridique.

**D-014 · Règle d'entrée d'une ressource.** Rien n'entre au dépôt sans auteur, source, licence et recette écrits dans `contenu/ORIGINES.tsv`, contrôlé à chaque vérification. Conséquences :

| Ressource | Décision |
|---|---|
| FlightGear : A320, H145, EC130, navette, navigation, approches, Boeing | Reprise possible sous GPL, avec leurs crédits |
| Police A320, GPL v3 seule | Non reprise. Police libre de remplacement ou dessin neuf |
| Porte-avions, avions et navires sans licence consignée, salissure d'objectif | Non repris tant que l'origine manque. Remplacement prévu |
| CC BY, CC BY-SA, ODbL, domaine public | Reprise avec crédit, partage à l'identique où il est exigé |

**D-015 · wgpu 31, Metal et Direct3D 12 seulement.** Vulkan et OpenGL ne sont pas compilés : un repli non éprouvé ne doit pas pouvoir être choisi en silence. Linux sert aux essais sans écran, pas au rendu. Les limites exigées sont celles de WebGPU par défaut, sans lancer de rayons matériel.

**D-016 · Une épreuve graphique prouve aussi qu'elle voit.** Chaque épreuve est jouée saine, puis avec un défaut injecté qu'elle doit refuser. Faute d'adaptateur, la sonde rend un code à part, ni succès ni échec.

**D-017 · Pas de PC Windows.** Décision de Sam, 30 décembre 2026 : « Je n'ai pas de PC windows, on s'en passera. » Windows x64 reste une cible, compilée et essayée par la CI avec le rendu logiciel de Microsoft. Le premier relevé D3D12 matériel prévu par J03 est retiré de ses critères. Aucune performance ni compatibilité avec un pilote réel n'est annoncée sous Windows tant que personne ne l'a essayé.

**D-018 · Éphéméride DE440 extraite, de 1972 à 2149.** 4,2 Mo de coefficients entiers : Soleil, planètes, Terre et Lune. Hors de ces dates, le monde refuse. Écart au noyau complet : moins de 30 cm pour le Soleil, la Terre et la Lune.

**D-019 · La Terre tourne selon les mesures de l'IERS.** Précession IAU 2006, nutation 2000B, UT1 et pôle mesurés tous les dix jours jusqu'au 25 novembre 2026. Ensuite la dernière valeur est prolongée et la rotation se déclare `Prolongee`. Prendre UT1 égal à UTC aurait décalé le sol de 420 m au plus, avec un saut de 465 m à chaque seconde intercalaire.

## Ouvertes, à trancher par Sam

| Sujet | Ce que j'ai supposé en attendant | Bloque |
|---|---|---|
| Jeu complet dans le navigateur, ou seulement Crew ? | Crew web, jeu natif | Hôtes de J04 |
| Budgets de Q02 et taux d'images manquées toléré | Valeurs proposées par le plan | J03 |
| Dates avant 1972, Apollo comprise : quel modèle de temps ? | Refusées avec un motif | J03 |
| Classement des 5 433 entrées proposées du registre | Règles par famille | Clôture de J00 |
