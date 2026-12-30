# État du projet

Mis à jour le 30 décembre 2026. Aucun jalon clos.

## J00 · Spécification — ouvert

| Travail | État |
|---|---|
| Source gelée, inventaire importé, références vérifiées ligne à ligne | Fait, [détail](J00-GEL.md) |
| Ressources : présence et intégrité | Vérifié, [détail](J00-RESSOURCES.md) |
| Ressources : droits par usage, reconstruction sur machine propre | Relevé partiel des mentions, le reste non fait |
| Parcours du jeu lancé : menus vivants, chemins cachés, droits effectifs | Non fait |
| Découpage des 363 titres de défauts en cas reproductibles | Un cas : SEC-EC130-01 |
| Atlas artistique, films témoins, références matérielles Mac et Windows | Non fait |
| Décisions de Sam | [Ouvertes](DECISIONS.md#ouvertes-à-trancher-par-sam) |

## J01 · Noyau — en cours, avancé sans attendre la clôture de J00

Seulement ce qui ne dépend d'aucune décision ouverte.

| Contrat du plan | État |
|---|---|
| Unités, hauteurs et leurs références, repères typés | Fait |
| Temps exact, UTC, TAI, TT, TDB | Fait, conforme à SPICE sous 2 µs sur 164 dates |
| Géodésie WGS 84 | Fait, conforme à PROJ sous 0,1 mm sur 317 points |
| Identités et références périmées | Fait |
| Sessions isolées, pause, gel, pas explicite, régime borné, retard déclaré | Fait |
| Ordres : schéma, droits, expiration, idempotence, refus sans effet, annulation, coupure | Fait |
| Relecture au bit près depuis le journal | Fait, dans les limites ci-dessous |
| Première famille : corps libre képlérien | Fait, conforme à une solution à 50 chiffres |
| Axes continus : bornes, source, expiration, retour au neutre | À faire |
| Résultat inconnu d'une opération externe, réconciliation | À faire |
| Files de travail par classe, quotas, vieillissement | À faire |
| Arrêt sur événement dans un pas (contact, changement de domaine) | À faire |
| Lecture d'une contribution par une autre dans le même pas | À faire |
| Sauvegarde versionnée | À faire, J03 l'exige |

**Critère de sortie, partie sans écran.** Deux sessions entrelacées à 60 et 144 Hz jouent la même partie, avec refus, annulation, pause, coupure et changement de date. Leur état final et celui de la relecture sont identiques au bit près, sur ARM, sur x86-64 (Rosetta) et en version optimisée. Un ordre altéré de 1 µm/s est détecté.

## Limites connues

- **Windows : construit, jamais exécuté.** L'exécutable x64 GNU se lie. Ni MSVC, ni lancement sous Windows. L'accord x86-64 vient de macOS.
- La relecture part d'une copie de session. L'ajout ou le retrait d'une entité en cours de route n'est pas rejoué : elle le refuse avec un motif.
- L'exploration exhaustive couvre les suites de cinq gestes parmi neuf, avec une machine d'essai. Elle ne dit rien des suites plus longues.
- Aucune mesure de performance n'a été faite.
- Le corps libre ignore atmosphère, relief et perturbations.

## Suite proposée

1. Finir J01 : axes continus, événements dans le pas, sauvegarde versionnée.
2. J02 : intégration continue Mac et Windows MSVC, puis adaptateur graphique minimal.
3. J00 en parallèle : parcourir le jeu lancé et confronter ses menus au registre.
