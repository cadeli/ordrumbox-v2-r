# Tickets — revue de l'interface

Suite de la revue critique de l'interface (ergonomie, cohérence, densité). Ce fichier transforme
les constats en tickets actionnables. Ce n'est pas une liste de bugs du moteur : la revue de code
reste dans `REVIEW.md` / `REVIEW_LOTS.md`.

Chaque ticket dit **où** (fichiers), **pourquoi** (preuve), **quoi faire** (proposition), **quand
c'est fini** (acceptation) et **comment le prouver** (tests). Les tickets marqués **décision**
demandent un arbitrage produit avant d'être codés : la proposition y est une recommandation, pas
un ordre.

## Légende

- **Priorité** : P1 = à traiter avant d'ajouter de l'UI ; P2 = à planifier ; P3 = design / dette.
- **Type** : cohérence, redondance, manquant, inadapté, esthétique, flux.
- **Effort** : S (une session), M (quelques jours), L (chantier, plusieurs fichiers ou crates).

## Vue d'ensemble

| # | Ticket | Prio | Type | Effort | Vague | Statut |
|---|--------|------|------|--------|-------|--------|
| UI-01 | Séparer « changer de vue » et « changer de mode » | P1 | cohérence | S | 1 | ✅ fait (option A) |
| UI-02 | En-tête : mode explicite, pas de repurposing silencieux | P1 | cohérence | M | 1 | à faire |
| UI-03 | Carte VIEW complète et sans trou | P1 | manquant | S | 1 | ✅ fait (SONG) |
| UI-04 | Contrôles de live toujours accessibles | P1 | manquant | M | 1 | à faire |
| UI-05 | Groove global au niveau du motif | P2 | manquant | L | 2 | à faire |
| UI-06 | Cases M/S/A/L et touches cohérentes | P2 | cohérence | S | 2 | à faire |
| UI-07 | Lever les homonymes « Auto » | P2 | cohérence | S | 2 | à faire |
| UI-08 | Un seul canal pour message, aide et toast | P2 | redondance | M | 2 | à faire |
| UI-09 | Sélecteurs de performance + filtre de liste | P2 | inadapté | M | 2 | à faire |
| UI-10 | Spins de compteurs remplacés ou draguables | P2 | inadapté | S | 2 | à faire |
| UI-11 | Plage de Length cohérente avec le modèle | P2 | inadapté | S | 2 | à faire |
| UI-12 | Retirer le logo en double | P3 | esthétique | S | 3 | à faire |
| UI-13 | Zones réservées vides (note editor, synthé) | P3 | esthétique | M | 3 | à faire |
| UI-14 | Largeur plancher de l'en-tête / reflow | P3 | esthétique | L | 3 | à faire |
| UI-15 | Lisibilité typographique à ×1 | P3 | esthétique | L | 3 | à faire |
| UI-16 | Générer un motif depuis le mode chanson | P3 | flux | M | 3 | à faire |
| UI-17 | État de sauvegarde visible au premier regard | P3 | manquant | S | 3 | à faire |
| UI-18 | Priorité du bouton Compact | P3 | flux | S | 3 | à faire |
| UI-19 | Boutons NOTE et TRACK dans la carte VIEW | P2 | manquant | S | 2 | à faire |

Ordre conseillé : **UI-01 et UI-03 sont faits**. Reprendre à **2 → 4**, puis 6, 7, 10, 11, 19
(petits et sans arbitrage), puis 8, 9 et 5 (plus structurants), enfin la vague 3. Les tickets à
arbitrage (UI-02, UI-05, UI-08, UI-13, UI-14, UI-15, UI-16) se tranchent ensemble : plusieurs
touchent la règle « aucun décalage de mise en page ». D1 est tranchée (option A) : c'est la règle
que UI-02 doit maintenant rendre lisible.

## Definition of done (commune)

- `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`,
  `cargo xtask audit` propres.
- Aucune tolérance de snapshot relâchée. Un changement de comportement voulu est noté dans
  `DEVELOPMENT.md` (« Changes of behaviour ») et son snapshot est régénéré par son test `--ignored`.
- La règle « aucun décalage de mise en page » d'`AGENTS.md` tient : un test de rects couvre le nouvel
  état (montré / caché, vide / rempli).
- Si une capture de `docs/images/screenshots/` change, elle est régénérée avec sa légende dans
  `docs/screenshots.html`.
- Un ticket = un commit (ou une petite série) ; pas de mélange avec un changement de son.

---

## Vague 1 — cohérence du modèle

### UI-01 — Séparer « changer de vue » et « changer de mode » — ✅ fait

- **Priorité** : P1 — **Type** : cohérence — **Effort** : S — **Décision tranchée : A**
- **Où** : `crates/ordrumbox-ui/src/session_song.rs:169` (`toggle_song_view`),
  `crates/ordrumbox-ui/src/session_workspace.rs:61` (`show_mode`), `:71` (`switch_mode`), `:99`
  (`choose_mode`), `:117` (`show_grid`), `:123` (`set_workspace`),
  `crates/ordrumbox-ui/src/ui/keys.rs` (F3 / Ctrl+3),
  `crates/ordrumbox-ui/src/session_commands.rs:248`.
- **Constat** : ouvrir la vue chanson changeait aussi ce que Space déclenche, alors que les autres
  vues (F4, F5, F6, F12) ne changent pas le mode. `set_workspace` documente pourtant « the view does
  not change the mode » ; `toggle_song_view` appelait `choose_mode(PlayMode::Song)` avant lui.
- **Preuve** : `toggle_song_view` → `choose_mode(PlayMode::Song)` puis `set_workspace(Workspace::Song)` ;
  `show_grid` ne touche pas au mode.
- **Décision retenue** : **A**. Une vue ne change jamais le mode. Le commutateur PATT/SONG
  (`switch_mode` → `set_mode`) est la seule autorité : il choisit le mode, sa vue, et fait jouer la
  chanson au plus vite. F3 n'ouvre que le panneau ; si un motif joue, il continue.
- **Ce qui a changé** :
  - `toggle_song_view` : `choose_mode(PlayMode::Song)` supprimé ; la doc dit « the view only ».
  - Message quand un motif joue : « The pattern plays on: the SONG switch (top left) plays the
    song ».
  - Tests réécrits : `opening_the_song_while_a_pattern_plays_leaves_it_playing`,
    `opening_the_song_view_lets_a_pattern_play_on_and_says_how_to_hear_the_song`,
    `the_mode_switch_goes_between_the_pattern_and_the_song` (les vues, chanson comprise,
    laissent le mode).
  - Un test de plus vérifie que le bouton SONG de la carte VIEW ouvre le panneau sans changer le
    mode (`the_song_view_button_shows_the_panel_without_choosing_the_mode`).
- **Acceptation** : ✔ F3 puis Space joue la même chose qu'avant F3 ; le commutateur PATT/SONG est le
  seul à changer le mode ; aucune vue ne modifie le mode en silence.
- **Reste** : le comportement de `loop_of_song` (`is_song_mode() || song_view_open()`) et de REC
  reste à aligner sur la même règle quand UI-02 rendra le mode explicite : la vue chanson ouverte
  en mode Pattern doit dire clairement quels commandes visent la chanson.

### UI-02 — En-tête : mode explicite, pas de repurposing silencieux

- **Priorité** : P1 — **Type** : cohérence — **Effort** : M — **Décision**
- **Où** : `crates/ordrumbox-ui/src/view/header.rs:23-59` (`SONG_TITLE`, `ARRANGE_TITLE`,
  `SPECTRUM_TITLE`, `WAITING_TITLE`, `HeaderCard::title`),
  `crates/ordrumbox-ui/src/session_song_cards.rs`,
  `crates/ordrumbox-ui/src/session_header.rs:132-145` (cartes montrées en mode chanson).
- **Constat** : la même carte change de nom selon l'état : `PATTERN` → `NEXT` (en attente) →
  `SONG` (mode chanson) ; `LIVE` → `ARRANGE` ; `EDIT` + `GENERATE` → `SPECTRUM`. La géométrie ne
  bouge pas, mais le sens de la zone change, ce qui casse la mémoire spatiale.
- **Proposition** :
  - Rendre le mode lisible **une fois**, à un endroit dédié : le commutateur PATT/SONG agrandi, ou
    une bande de mode au-dessus des cartes.
  - Les titres de cartes décrivent leur **contenu** ; quand une carte change de domaine
    (`PATTERN`→`SONG`, `LIVE`→`ARRANGE`), un **badge de mode** la précède. `NEXT` devient un badge
    d'état, jamais un titre.
  - Ne pas fusionner deux cartes en une (`EDIT` + `GENERATE` → `SPECTRUM`) : c'est UI-16.
- **Acceptation** : le mode courant est lisible sans survol ; `NEXT` n'est jamais un titre ; aucune
  carte ne change de domaine sans badge ; place et taille restent stables.
- **Tests** : `header_cards_have_one_title_each` (nouveau, table `HeaderCard::title` stable) ;
  `the_header_cards_are_apart_on_the_metal_and_hold_their_controls` reste vert ;
  captures de `header.png` et `song-panel.png` régénérées.
- **Décision** : bande de mode dédiée, ou commutateur agrandi + badges ? (recommandé : badges et
  commutateur lisible, sans nouvelle bande).

### UI-03 — Carte VIEW complète et sans trou — ✅ fait (SONG ; NOTE/TRACK en UI-19)

- **Priorité** : P1 — **Type** : manquant — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/panel/tabs.rs:51-77` (`ViewButton::ALL`),
  `crates/ordrumbox-ui/src/view/header.rs:286` (rangée des vues),
  `crates/ordrumbox-ui/src/session_header.rs:192` (`view_buttons`).
- **Constat** : la carte VIEW n'avait que cinq boutons utiles (GRID, ROLL, SYNTH, MIX, KIT). `Song`
  avait une largeur nulle (le commutateur de mode servait de bouton) et l'éditeur de notes (F7)
  comme l'éditeur de pistes (F2) n'ont **aucun** bouton.
- **Correction** :
  - `SONG` a un bouton réel, dans la dernière colonne libre de la deuxième ligne :
    `[grid, roll, synth]` / `[mixer, kit, song]`. Aucun bouton existant ne bouge, et la carte garde
    exactement sa largeur (le maximum des deux lignes ne change pas).
  - L'entrée à largeur nulle (`Rect::new(..., 0, 0)`) et le `ViewButton::Song => continue` ont
    disparu : `ViewButton::ALL` et `HeaderControls::views` ont la même longueur, chaque rect est
    non nul.
  - L'état allumé suit `workspace.view_button()` : SONG s'allume dans la vue chanson, sans changer
    le mode (UI-01).
- **Acceptation** : ✔ aucune entrée de largeur nulle ; chaque vue a un bouton, un libellé, un état
  allumé et une touche ; la carte garde sa largeur au changement de mode.
- **Tests** : `every_view_has_a_button_of_its_own` (nouveau, balaie les échelles et les rects) ;
  `the_song_view_button_shows_the_panel_without_choosing_the_mode` (nouveau) ;
  `the_header_cards_are_apart_on_the_metal_and_hold_their_controls` et le test de largeur
  `session_panel` restent verts.
- **Reste** : NOTE (F7) et TRACK (F2) ne sont pas des `Workspace` : ce sont des panneaux qui se
  replient sur l'éditeur, pas des vues. Les mettre dans la carte VIEW demande une troisième ligne
  (donc une hauteur d'en-tête plus grande) : c'est UI-19, à trancher avec UI-14.
- **Captures** : le bouton SONG apparaît dans `header.png`, `window-grid.png` et toutes les vues qui
  montrent l'en-tête ; les captures sont à régénérer (aucune géométrie n'a bougé).

### UI-04 — Contrôles de live toujours accessibles

- **Priorité** : P1 — **Type** : manquant — **Effort** : M
- **Où** : `crates/ordrumbox-ui/src/mixer.rs` (master, seul endroit),
  `crates/ordrumbox-ui/src/menu/build.rs:299-300` (métronome F9, tap tempo F8),
  `crates/ordrumbox-ui/src/view/header.rs` (aucun de ces contrôles).
- **Constat** : le volume master, le silence général (« panic »), le métronome et le tap tempo ne
  sont pas accessibles depuis la grille. Pour une app de live, ce sont des contrôles de premier
  plan, pas des réglages de préférences.
- **Proposition** :
  - Ajouter à la carte PLAY (ou à une petite carte « OUT » collée à VIEW) : un **master** (knob ou
    fader), un **mute/PANIC** qui coupe toutes les voix, et deux **LED/boutons** métronome et tap.
  - Le master reste la valeur du mixer (une seule source) ; l'afficher en double est admis (comme
    mute/solo), mais la valeur doit être la même.
  - Le panic appelle une méthode existante du moteur (ou l'ajoute) : couper les voix sans toucher
    aux notes.
- **Acceptation** : depuis la grille, on baisse le master et on coupe le son sans ouvrir le mixer ;
  métronome et tap tempo sont visibles et allumés/éteints ; rien ne bouge au changement de vue.
- **Tests** : un test d'items qui trouve `Id::Master` (existe) et `Id::Panic` (à créer) dans la vue grille ; un test moteur
  du panic (aucune voix après) ; un scénario d'annulation si le master est une étape d'undo (sinon
  le documenter comme réglage).
- **Risques** : largeur de l'en-tête (UI-14) ; ne pas ajouter de contrôle qui allonge la rangée sans
  repli.

---

## Vague 2 — contrôles et découverte

### UI-05 — Groove global au niveau du motif

- **Priorité** : P2 — **Type** : manquant — **Effort** : L — **Décision**
- **Où** : `crates/ordrumbox-core/src/track.rs` (`groove`, `grooveAmount` par piste),
  `crates/ordrumbox-ui/src/editors/tables.rs:347` (`grooveAmount`),
  `crates/ordrumbox-ui/src/editors/tabs.rs:274-300` (onglet Loop de la piste).
- **Constat** : le groove est par piste et rangé dans l'onglet « Loop » de l'éditeur de piste. Il
  n'existe pas de swing global au niveau du motif, alors que c'est un contrôle classique de boîte à
  rythmes et qu'il est ici invisible.
- **Proposition (décision)** :
  - **A (recommandé)** : un groove de motif (preset + amount) dans la carte GENERATE, appliqué à
    toutes les pistes qui n'ont pas d'override ; l'onglet Loop garde l'override par piste.
  - **B** : pas de global ; déplacer le groove par piste hors de « Loop » (carte TIMING) et le rendre
    visible dans l'en-tête de piste.
- **Acceptation** : on règle un swing pour tout le motif en un contrôle ; l'override par piste reste
  possible et visible ; le rendu audio correspond.
- **Tests** : tests `Groove` de `core` ; nouveau test de résolution globale/piste ; snapshots audio
  si le rendu change (le noter dans `DEVELOPMENT.md`).
- **Risques** : changement de comportement (nouveau champ de motif) = format de fichier et snapshots ;
  à faire seul, jamais mêlé à un autre ticket.

### UI-06 — Cases M/S/A/L et touches cohérentes

- **Priorité** : P2 — **Type** : cohérence — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/grid.rs:155-160` (cases `M`, `S`, `A`, `L`),
  `crates/ordrumbox-ui/src/ui/keys.rs:94-105` (`S` = solo, `M` = mute, `L` = **ToggleAccent**,
  pas de `A`).
- **Constat** : les cases de la grille ressemblent à des raccourcis. `M` et `S` le sont, `L` fait
  autre chose (accent) et `A` ne fait rien. C'est le pire des deux mondes : une lettre affichée qui
  ment.
- **Proposition** :
  - **A (recommandé)** : garder `M`/`S` comme touches, et libeller les deux autres `AUTO` et `LOCK`
    (mots, pas lettres) ; l'aide au survol dit la touche quand elle existe.
  - **B** : ajouter `A` et `L` comme touches (avec un modificateur compatible AZERTY) et mettre à
    jour les hints.
- **Acceptation** : toute lettre seule affichée sur une case est une touche qui fait ce qu'elle dit ;
  `ToggleAccent` a un autre affichage ou une autre touche ; l'aide de la case dit la touche.
- **Tests** : `ui/tests.rs` sur `shortcut` (M/S/A/L) ; un test de table `box_label → commande` ;
  hints de `session_hints.rs`.
- **Risques** : AZERTY (A et Z sont des touches de jeu) ; ne pas prendre `A` sans modificateur.

### UI-07 — Lever les homonymes « Auto »

- **Priorité** : P2 — **Type** : cohérence — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/grid.rs` (case `A` = mode auto d'Evolve),
  `crates/ordrumbox-ui/src/view/header.rs` (`AutoAssign`, « every track back on auto-assign »),
  `crates/ordrumbox-ui/src/editors/tabs.rs:343` (option « Auto » de l'onglet Generate),
  `crates/ordrumbox-ui/src/control_help.rs:275`.
- **Constat** : « Auto » désigne trois choses : le mode auto d'une piste (case `A`, Evolve),
  l'auto-assignation d'échantillon (Auto-assign), et l'option Auto de l'onglet Generate.
- **Proposition** : renommer dans l'UI (et les tooltips) — `Evolve` pour le mode de piste,
  `Auto sample` pour l'assignation, `Generate` / `Automatic` (ou `Engine`) pour l'option. Un mot =
  un concept.
- **Acceptation** : aucune étiquette « Auto » ne recouvre deux concepts ; chaque tooltip dit lequel.
- **Tests** : un test de table des libellés (unicité) ou, à défaut, une section de `README.md` /
  `docs/user-manual.html` mise à jour ; hints cohérents.

### UI-08 — Un seul canal pour message, aide et toast

- **Priorité** : P2 — **Type** : redondance — **Effort** : M — **Décision**
- **Où** : `crates/ordrumbox-ui/src/session_toast.rs:15-21` (`FLASH` 1 s, `MESSAGE_SHOWN` 4 s,
  `TOAST_LIMIT` 5), `crates/ordrumbox-ui/src/view/draw.rs:63-102` (pied de page),
  `crates/ordrumbox-ui/src/session_hints.rs`.
- **Constat** : une action affiche un toast (1 s) **et** remplace la ligne d'aide pendant 4 s. Après
  chaque clic, le survol n'apprend plus rien, et la même information est donnée deux fois.
- **Proposition (décision)** :
  - **A (recommandé)** : le pied de page ne sert qu'à l'aide (et à la chanson) ; les messages
    d'action ne vivent que dans les toasts (ou une pile de messages discrète).
  - **B** : le pied de page garde le message, mais l'aide revient dès le premier mouvement de
    pointeur, et le toast disparaît (un seul canal).
- **Acceptation** : après une action, survoler un contrôle affiche son aide immédiatement ; un même
  texte n'apparaît pas deux fois ; les erreurs persistantes gardent une ligne à elles.
- **Tests** : tests de `Flash`/`message_shown` ; un test de `view::draw` sur la priorité
  message/aide ; scénario « action puis survol ».
- **Risques** : les toasts sont désactivables (View > Toasts) ; l'option A doit laisser une trace
  quand ils sont coupés.

### UI-09 — Sélecteurs de performance + filtre de liste

- **Priorité** : P2 — **Type** : inadapté — **Effort** : M
- **Où** : `crates/ordrumbox-ui/src/session_header.rs:172-188` (motif, kit en `Kind::Select`),
  `crates/ordrumbox-ui/src/panel/dropdown.rs:8` (`LIST_ROWS = 14`),
  `crates/ordrumbox-ui/src/session_header.rs:270` (style, presets de synthé).
- **Constat** : choisir un motif, un kit, un style ou un preset — les actions les plus fréquentes —
  passe par une liste déroulante de 14 lignes, sans filtre, et rien n'indique quel motif joue.
- **Proposition** :
  - Un **sélecteur visible** de motifs (rangée de pads ou de banques) dans la carte PATTERN ou sous
    la grille, avec le motif qui joue marqué.
  - **Filtre au clavier** dans toute liste déroulante : taper filtre les libellés, Entrée choisit,
    Échap efface. Vaut pour motifs, kits, styles, presets, échantillons.
  - Garder la liste pour les cas longs, mais jamais comme seul accès.
- **Acceptation** : changer de motif se fait en un clic ou une touche sans ouvrir de liste ; le motif
  qui joue est visible dans le sélecteur ; une liste longue se filtre en tapant.
- **Tests** : test du sélecteur (rects stables, élément joué marqué) ; tests de `Dropdown` sur le
  filtre (clavier, sélection, échap) ; captures de `grid.png` / `header.png`.
- **Risques** : espace dans l'en-tête (UI-14) ; ne pas dupliquer la source de vérité du motif.

### UI-10 — Spins de compteurs remplacés ou draguables

- **Priorité** : P2 — **Type** : inadapté — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/editors/note.rs` (`NoteRow::Count`, `Column::Spins`),
  `crates/ordrumbox-ui/src/editors/tables.rs:410-428` (Cycle, Retrigger, Euclidean…),
  `crates/ordrumbox-ui/src/panel.rs` (`Kind::Spin`).
- **Constat** : des compteurs 1–16 se règlent aux flèches ou à la molette ; aller à 12 demande
  beaucoup de clics. Un knob/slider serait plus rapide.
- **Proposition** : rendre l'écran du spin **draguable** comme une valeur (glissement vertical,
  Shift = fin), en gardant les flèches pour la précision ; ou remplacer les compteurs par des knobs
  quand la place le permet.
- **Acceptation** : un compteur se règle à 12 en un glissement ; les flèches et la molette marchent
  toujours ; rien ne bouge dans la carte.
- **Tests** : tests de `control` sur le drag d'un spin ; `editors/tests.rs` sur les items.

### UI-11 — Plage de Length cohérente avec le modèle

- **Priorité** : P2 — **Type** : inadapté — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/editors/tables.rs:435` (`MAX_LENGTH_SLIDER = 16.0`),
  `crates/ordrumbox-core/src/note.rs:120` (`MAX_LENGTH_STEPS = 1024.0`),
  `crates/ordrumbox-ui/src/editors/tables.rs:440` (`note_range` pour le MCP).
- **Constat** : le knob Length va de 0,25 à 16 pas, alors que le modèle autorise 1024. Une note plus
  longue ne se règle qu'en étirant dans le piano roll ; le MCP, lui, accepte 1024. L'UI et le contrat
  ne disent pas la même chose.
- **Proposition** : soit aligner la plage de l'UI sur le modèle (avec une saisie directe au clic
  droit pour les grandes valeurs), soit assumer 16 pas et l'afficher (`16+`) en renvoyant au piano
  roll, en alignant `note_range` du MCP sur la même limite.
- **Acceptation** : l'UI et `note_range` acceptent la même plage, ou la limite est explicite et
  documentée ; une note longue reste éditable.
- **Tests** : `editors/tests.rs` sur la plage ; test du catalogue MCP (`mcp/catalog.rs`) sur
  `lengthSteps`.

### UI-12 — Retirer le logo en double

- **Priorité** : P3 — **Type** : esthétique — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/grid.rs:235` (`draw_lane_logo`),
  `crates/ordrumbox-ui/src/view/layout/lane.rs:11-15` (`LANE_LOGO_HEIGHT`, `LANE_LOGO_GAP`),
  `crates/ordrumbox-ui/src/synth_paint.rs:12-30` (logo à droite de la barre de preset),
  `crates/ordrumbox-ui/src/synth_view.rs:51` (`EMBLEM_GROUP`, la carte à l'emblème).
- **Constat** : le logo orDrumbox s'affiche dans la lane de la grille et **deux fois** dans l'éditeur
  de synthé (le logo à droite de la barre de preset, plus la carte à l'emblème), en plus d'About.
  Trois marques décoratives qui prennent la place du contenu.
- **Proposition** : garder la marque dans About et l'icône de fenêtre ; retirer celle de la lane
  (l'espace revient à la liste des réglages), le logo de la tête du synthé et la carte à l'emblème
  (l'espace revient aux contrôles).
- **Acceptation** : aucune marque décorative dans le chrome (hors About et icône de fenêtre) ; la
  lane et la tête du synthé gagnent l'espace ; la mise en page ne bouge pas au changement d'état.
- **Tests** : réécrire `the_lane_logo_and_list_keep_their_places` (view/tests.rs) et
  `session_lane.rs:398` ; captures `grid.png`, `synth-editor.png` régénérées ; `min_window_size`
  éventuellement modifié.

### UI-13 — Zones réservées vides (note editor, synthé)

- **Priorité** : P3 — **Type** : esthétique — **Effort** : M — **Décision**
- **Où** : `crates/ordrumbox-ui/src/editors/note.rs:103` (« without one, they are empty »),
  `crates/ordrumbox-ui/src/synth_view.rs:168` (`CARDS_H = 552`),
  `crates/ordrumbox-ui/src/editors/tests.rs:191` (`the_rows_stay_put_without_a_sample`),
  `crates/ordrumbox-ui/src/session_synth.rs:629` (`every_card_fits_the_smallest_window`).
- **Constat** : la règle « aucun décalage » réserve en permanence les zones les plus hautes. Le note
  editor affiche des cartes vides sans note ; le synthé réserve cinq rangées même quand tout n'est
  pas utile. L'espace est pris sur la grille.
- **Proposition (décision)** :
  - **A** : garder la règle (elle protège la mémoire spatiale) et **remplir** les zones vides d'un
    contenu utile (dernière note, valeurs grisées, « select a note »).
  - **B** : ajouter un mode compact par panneau (le note editor et le synthé se replient), en
    assumant que c'est l'utilisateur qui change la mise en page, pas l'état.
- **Acceptation** : soit aucune zone vide permanente, soit un mode compact existe et son état est
  mémorisé ; dans les deux cas, aucun contrôle ne bouge sur un changement d'état.
- **Tests** : conserver `the_rows_stay_put_without_a_sample` ; ajouter le test du mode compact ;
  captures régénérées si la mise en page change.

### UI-14 — Largeur plancher de l'en-tête / reflow

- **Priorité** : P3 — **Type** : esthétique — **Effort** : L — **Décision**
- **Où** : `crates/ordrumbox-ui/src/view/header.rs:247-373` (`Cards`, `header_controls`,
  `width`), `crates/ordrumbox-ui/src/view/layout.rs:208` (`min_window_size`),
  `crates/ordrumbox-app/src/main.rs:34` (`INITIAL_SIZE`), `crates/ordrumbox-ui/src/scroll.rs:14`
  (`MIN_WINDOW`).
- **Constat** : l'en-tête est une seule rangée de sept cartes qui ne se replie pas ; la largeur
  minimale de la mise en page en découle (≈1 410 px à ×1, calcul sur `header_controls`). Sur un
  portable 1 280, on scrolle horizontalement ; il n'y a aucun reflow.
- **Proposition (décision)** :
  - **A (recommandé)** : en-tête sur **deux rangées** sous une largeur seuil (transport + motif +
    vues au-dessus ; édition + génération + live + kit en dessous). `HEADER_CONTROLS_HEIGHT` devient
    fonction de la largeur ; `min_window_size` descend vers ~1 000 px.
  - **B** : cartes repliables (une carte se réduit à sa bande de titre) avec un état mémorisé.
- **Acceptation** : à 1 280 × 800 et ×1, la mise en page tient sans scroll horizontal ; aucun
  contrôle ne bouge au changement d'état ; la mise en page reste exacte à chaque échelle entière
  (test adapté si le reflow change la règle des multiples).
- **Tests** : `whole_scales_need_whole_multiples_of_the_smallest_window` adapté ; nouveau test de
  reflow (deux largeurs, mêmes rects relatifs) ; captures régénérées.
- **Risques** : tous les calculs de `body_top`, `HEADER_CONTROLS_HEIGHT` et des captures ; à faire
  seul.

### UI-15 — Lisibilité typographique à ×1

- **Priorité** : P3 — **Type** : esthétique — **Effort** : L — **Décision**
- **Où** : `crates/ordrumbox-ui/src/font.rs:22` (`WIDTH = 6`, capitale 7 px),
  `crates/ordrumbox-ui/src/scale.rs`, `crates/ordrumbox-ui/src/session_zoom.rs`.
- **Constat** : la police fait 6 px de large, 7 px de haut ; le seul levier est le zoom global
  (Ctrl+±), qui agrandit toute la structure. À ×1 sur un écran non HiDPI, les libellés et les
  abréviations (NRG, CPLX, VAR, PATT, RETRIG, PERCS, EUCLIDEAN) sont difficiles à lire.
- **Proposition (décision)** :
  - **A** : une préférence « taille du texte » (petit / normal / grand) qui change la police et la
    mise en page, indépendamment du zoom.
  - **B** : une seconde taille de police (déjà esquissée par `SMALL_QUARTERS`) pour les libellés
    secondaires, et un zoom minimal à ×1,25.
  - **C** : assumer le pixel font, mais garantir un tooltip pour chaque libellé abrégé et documenter
    la taille minimale d'écran.
- **Acceptation** : à l'échelle par défaut, les libellés principaux sont lisibles sur un écran
  96 dpi ; la taille est réglable ou la limite est documentée ; aucun texte n'est tronqué.
- **Tests** : `fit`/`text_width` sur les nouvelles tailles ; captures ; un test de non-troncature des
  libellés de l'en-tête.

### UI-16 — Générer un motif depuis le mode chanson

- **Priorité** : P3 — **Type** : flux — **Effort** : M — **Décision**
- **Où** : `crates/ordrumbox-ui/src/session_header.rs:132-145` (le mode chanson remplace EDIT +
  GENERATE par le spectre), `crates/ordrumbox-ui/src/session_song_cards.rs`,
  `crates/ordrumbox-ui/src/session_generate.rs`.
- **Constat** : en mode chanson, les outils de génération disparaissent au profit d'un spectre ; il
  faut revenir en mode Pattern pour régénérer une ligne, ce qui casse le flux « j'arrange et
  j'ajuste ».
- **Proposition** : garder la carte GENERATE (et EDIT) disponible en mode chanson, et déplacer le
  spectre dans une carte secondaire ou dans le pied de page. Si la place manque, un tiroir
  « Pattern tools » s'ouvre depuis la carte PATTERN.
- **Acceptation** : depuis la vue chanson, on peut régénérer la ligne du motif sélectionné sans
  changer de mode ; le spectre reste visible quelque part.
- **Tests** : scénario « vue chanson + commande de génération » ; un test d'items qui trouve
  `Id::Generate*` en mode chanson.

### UI-17 — État de sauvegarde visible au premier regard

- **Priorité** : P3 — **Type** : manquant — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/menu/draw.rs:169` (`draw_library`),
  `crates/ordrumbox-ui/src/session_saving.rs:149` (`library_state`),
  `crates/ordrumbox-app/src/main.rs:232` (titre de fenêtre = « orDrumbox BUILD »).
- **Constat** : le nom du projet et son état (saved / modified / failed) sont un point de 4 px et un
  mot à l'extrême droite d'une barre de 14 px. Le titre de fenêtre ne porte ni le nom ni l'état.
- **Proposition** : mettre le nom du projet et l'état dans le **titre de fenêtre** (« Projet —
  orDrumbox », « Projet • modifié ») et garder la barre de menu comme rappel ; afficher « Saving… »
  pendant une écriture, « Save failed » en rouge.
- **Acceptation** : le nom du projet est visible dans le titre ; l'état « modifié / enregistré /
  échec » est lisible sans ouvrir le menu ; l'échec reste visible.
- **Tests** : test de `library_state` (déjà couvert) ; test du titre de fenêtre si l'app expose la
  construction du titre ; capture de la barre de menu.

### UI-18 — Priorité du bouton Compact

- **Priorité** : P3 — **Type** : flux — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/session_header.rs:43-46` (`EDIT_BUTTONS` : QUANT, HUMAN, CLEAR,
  COMPACT), `crates/ordrumbox-ui/src/session_edit.rs:176` (`compact_tracks`).
- **Constat** : « Compact » (couper chaque boucle de piste à sa partie répétée) est une opération de
  niche, à côté de Quantize/Humanize/Clear qui sont du quotidien, dans la carte la plus en vue.
- **Proposition** : sortir Compact de la carte EDIT (menu Pattern, ou un menu « More »), garder
  QUANT/HUMAN/CLEAR ; si la place libérée ne sert pas, ne pas la remplir.
- **Acceptation** : la carte EDIT ne contient que des opérations quotidiennes ; Compact reste
  accessible en deux clics au plus ; rien ne bouge.
- **Tests** : test d'items de `EDIT_BUTTONS` ; menu et aide mis à jour.

### UI-19 — Boutons NOTE et TRACK dans la carte VIEW

- **Priorité** : P2 — **Type** : manquant — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/header.rs` (rangée des vues, deux lignes),
  `crates/ordrumbox-ui/src/session_panel_edit.rs:25` (`toggle_track_editor`), `:33`
  (`toggle_note_editor`), `crates/ordrumbox-ui/src/menu/build.rs:170-171`.
- **Constat** : l'éditeur de pistes (F2) et l'éditeur de notes (F7) n'ont aucun bouton dans
  l'en-tête ; ils ne se découvrent que par le menu View ou le clavier.
- **Proposition** : deux boutons `TRACK` et `NOTE` qui appellent `toggle_track_editor` et
  `toggle_note_editor`, allumés quand le panneau est ouvert. Ce ne sont pas des `ViewButton` :
  ils ne changent pas de `Workspace`.
  - **A** : les ajouter sur une troisième ligne de la carte VIEW (hauteur d'en-tête +1 ligne) ;
  - **B (recommandé si UI-14 passe)** : les loger sur la deuxième ligne quand l'en-tête s'élargit
    ou se replie, sans nouvelle ligne.
- **Acceptation** : les deux panneaux s'ouvrent et se ferment au pointeur depuis n'importe quelle
  vue ; l'état allumé suit le panneau ; aucun contrôle ne bouge sur un changement d'état ou de mode.
- **Tests** : test d'items (`Id` des deux boutons) dans la grille, le piano roll et la vue chanson ;
  test de rects si la hauteur change ; captures régénérées.
- **Risques** : hauteur de l'en-tête (`HEADER_CONTROLS_HEIGHT`), `min_window_size`, captures ; à
  traiter avec UI-14 plutôt qu'avant.

---

## Décisions de design à trancher

Ces points conditionnent plusieurs tickets ; les trancher avant de coder évite des allers-retours.

- **D1 — Vue vs mode** (UI-01) : **tranchée** — une vue ne change jamais le mode ; le commutateur
  PATT/SONG est la seule autorité (option A). UI-02 doit maintenant rendre ce mode lisible.
- **D2 — Identité de l'en-tête** (UI-02, UI-16) : badges de mode + commutateur lisible (recommandé),
  ou bande de mode dédiée ; dans tous les cas, jamais de changement de domaine silencieux.
- **D3 — Espace réservé** (UI-13, UI-14) : garder la règle « aucun décalage » et remplir les zones
  vides, ou ajouter un mode compact par panneau.
- **D4 — Largeur** (UI-14) : en-tête à deux rangées (recommandé) ou cartes repliables.
- **D5 — Typographie** (UI-15) : taille de texte réglable, seconde taille de police, ou pixel font
  assumée avec tooltips partout.
- **D6 — Groove** (UI-05) : groove de motif avec override par piste (recommandé), ou groove par piste
  seulement, mais sorti de l'onglet Loop et rendu visible.
- **D7 — Feedback** (UI-08) : pied de page réservé à l'aide (messages en toasts), ou pied de page qui
  garde le message mais rend l'aide au premier mouvement de pointeur.

## Ce qui n'est pas un ticket

- Les constats de `REVIEW.md` (bugs, règles `AGENTS.md`, dette) restent dans leur backlog.
- Les choix de sound design, de génération musicale et de format de fichier ne sont pas traités ici.
- « 7 thèmes de couleurs » et « 12 triggers Perform » ne sont pas des tickets : le premier est du
  confort à coût de test, le second est le cœur du live. On les garde, on documente leur coût.
