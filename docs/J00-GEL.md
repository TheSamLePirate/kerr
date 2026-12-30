# J00 · Gel de référence et registre

**Révision gelée.** `f38338a4e5891f6877e8a7b2fa0b1c4dde2173bf`, 30 décembre 2026, 19 h 36. `origin/main` était à `0e3b57d74`, deux révisions plus loin. Le dossier de travail du jeu restait à `1970b4258`, avec des notes locales non validées. Rien n'y a été modifié.

**Registre.** `registre/inventaire.tsv` est engendré depuis les annexes A à G, I et J du plan. Les annexes D (chemins de code) et H (symboles) restent des index de recherche.

| Fichier | Contenu | Tenu par |
|---|---|---|
| `inventaire.tsv` | 5 436 entrées, source et ligne | `kerr-controle importer` |
| `complements.tsv` | Entrées postérieures à l'import | La main |
| `decisions.tsv` | Classement, jalon, motif, statut | La main, « approuve » réservé à Sam |
| `preuves.tsv` | Essais du code neuf et portée exacte | La main |

**Vérifié.** Les treize comptes publiés par le plan sont retrouvés. Les 5 434 entrées qui citent le dépôt gelé y sont à la ligne dite : le nom est comparé pour les réglages, scènes, outils, actes, axes, fenêtres et explorateurs, et seule l'existence de la ligne ou du fichier est contrôlée pour le reste. Aucun essai du jeu ne manque, hors ceux de l'invité Linux.

**Non vérifié.** Les menus vivants, les noms calculés en jeu, les chemins cachés, les droits effectifs, les états dégradés. Une lecture statique ne les voit pas : il faut parcourir le jeu lancé.

**Clôture.** `kerr-controle sortie-j00` échoue tant qu'une entrée n'a pas de décision approuvée. Aujourd'hui 5 sur 5 438 le sont, celles de Linux OBC.
