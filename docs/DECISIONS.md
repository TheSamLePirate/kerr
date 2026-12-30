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

**D-012 · Dépôt privé `TheSamLePirate/kerr`.** Accord de Sam pour pousser et pour envoyer les essais longs sur GitHub Actions. Privé par prudence, à cause des questions de licence ouvertes ci-dessous.

## Ouvertes, à trancher par Sam

| Sujet | Ce que j'ai supposé en attendant | Bloque |
|---|---|---|
| Licence du nouveau jeu. L'A320, les hélicoptères, la navette et la navigation dérivent de FlightGear, sous GPL ([détail](J00-RESSOURCES.md)) | Aucune ressource importée | J05, J08 |
| Astronaute CGTrader : le contrat autorise-t-il un second projet ? | Non importé | J09 |
| PC Windows minimal : GPU intégré AMD ou Intel, mémoire, cible | Aucun | J03, premier essai matériel |
| Jeu complet dans le navigateur, ou seulement Crew ? | Crew web, jeu natif | Hôtes de J04 |
| Budgets de Q02 et taux d'images manquées toléré | Valeurs proposées par le plan | J03 |
| Dates avant 1972, Apollo comprise : quel modèle de temps ? | Refusées avec un motif | J03 |
| Classement des 5 433 entrées proposées du registre | Règles par famille | Clôture de J00 |
