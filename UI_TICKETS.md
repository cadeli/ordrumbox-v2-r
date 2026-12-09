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
| UI-02 | En-tête : mode explicite, pas de réaffectation silencieuse | P1 | cohérence | M | 1 | ✅ fait (badges) |
| UI-03 | Carte VIEW complète et sans trou | P1 | manquant | S | 1 | ✅ fait (SONG) |
| UI-04 | Contrôles de live toujours accessibles | P1 | manquant | M | 1 | ✅ fait |
| UI-05 | Groove global au niveau du motif | P2 | manquant | L | 2 | ✅ fait (option A) |
| UI-06 | Cases M/S/A/L et touches cohérentes | P2 | cohérence | S | 2 | ✅ fait (option A, symboles) |
| UI-07 | Lever les homonymes « Auto » | P2 | cohérence | S | 2 | ✅ fait |
| UI-08 | Un seul canal pour message, aide et toast | P2 | redondance | M | 2 | ✅ fait (option A) |
| UI-09 | Sélecteurs de performance + filtre de liste | P2 | inadapté | M | 2 | ✅ fait (◄ ►, filtre) |
| UI-10 | Spins de compteurs remplacés ou draguables | P2 | inadapté | S | 2 | ✅ fait (écran draguable) |
| UI-11 | Plage de Length cohérente avec le modèle | P2 | inadapté | S | 2 | ✅ fait (knob log 0,25–1024) |
| UI-12 | Retirer le logo en double | P3 | esthétique | S | 3 | ✅ fait (barre de menu ; captures à refaire) |
| UI-13 | Zones réservées vides (note editor, synthé) | P3 | esthétique | M | 3 | ✅ fait (option B : NOTE, Cards du synthé) |
| UI-14 | Largeur plancher de l'en-tête / reflow | P3 | esthétique | L | 3 | ✅ fait (barre LIVE en bas, 1 236 px ; captures à refaire) |
| UI-15 | Lisibilité typographique à ×1 | P3 | esthétique | L | 3 | ✅ fait (paliers de taille du texte) |
| UI-16 | Générer un motif depuis le mode chanson | P3 | flux | M | 3 | ✅ fait (GENERATE dans la barre du bas) |
| UI-17 | État de sauvegarde visible au premier regard | P3 | manquant | S | 3 | ✅ fait (titre de fenêtre) |
| UI-18 | Priorité du bouton Compact | P3 | flux | S | 3 | ✅ fait (carte EDIT fondue dans GENERATE) |
| UI-19 | Boutons NOTE et TRACK dans la carte VIEW | P2 | manquant | S | 2 | ✅ fait (quatrième colonne) |
| UI-20 | La boucle suit le mode, pas la vue | P1 | cohérence | S | 1 | ✅ fait (option A) |

Ordre conseillé : **UI-01, UI-02, UI-03, UI-04 et UI-20 sont faits** (toute la vague 1), ainsi que **UI-05**, **UI-06**, **UI-07**, **UI-08**, **UI-09**, **UI-10**, **UI-11**, **UI-18** et **UI-19** : toute
la vague 2. Vague 3 : **UI-12**, **UI-14** et **UI-17** faits ; UI-13, UI-15 et UI-16 faits : toute la vague 3 est faite. Les tickets à
arbitrage (UI-05, UI-08, UI-13, UI-14, UI-15, UI-16) se tranchent ensemble : plusieurs
touchent la règle « aucun décalage de mise en page ». D1 (option A), D2 (badges) et D7 (option A) sont tranchées.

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
- **Où** : `crates/ordrumbox-ui/src/session_song.rs` (`toggle_song_view`),
  `crates/ordrumbox-ui/src/session_workspace.rs` (`show_mode`, `switch_mode`,
  `choose_mode`, `show_grid`, `set_workspace`),
  `crates/ordrumbox-ui/src/ui/keys.rs` (F3 / Ctrl+3),
  `crates/ordrumbox-ui/src/session_commands.rs` (`run`, `C::SongView`).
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
- **Reste** : les commandes de boucle suivent encore la vue autant que le mode (`loop_of_song`) :
  c'est **UI-20**. REC suit déjà le mode.

### UI-02 — En-tête : mode explicite, pas de réaffectation silencieuse — ✅ fait

- **Priorité** : P1 — **Type** : cohérence — **Effort** : M — **Décision tranchée : badges** (D2)
- **Où** : `crates/ordrumbox-ui/src/view/header.rs` (`SONG_BADGE`, `WAITING_BADGE`, `MODES`,
  `badge_chip`, `after_badge`, `right_badge_x`),
  `crates/ordrumbox-ui/src/session_header.rs` (`card_titles`, `card_head`, `push_badge`).
- **Constat** : la même carte changeait de nom selon l'état : `PATTERN` → `NEXT` (en attente) →
  `SONG` (vue chanson) ; `LIVE` → `ARRANGE` ; `EDIT` + `GENERATE` → `SPECTRUM`. La géométrie ne
  bougeait pas, mais le sens de la zone changeait, ce qui cassait la mémoire spatiale. Depuis UI-01,
  la vue chanson peut être ouverte en mode Pattern : les cartes visaient la chanson pendant que
  Space jouait le motif, sans que rien ne le dise.
- **Décision retenue** : badges + commutateur lisible, sans nouvelle bande (la hauteur de l'en-tête
  ne change pas).
- **Ce qui a changé** :
  - **Mode** : le mode choisi (`PATT` ou `SONG`) est un badge rose au bout droit de la bande de la
    carte PLAY, dans toutes les vues ; il dit ce que PLAY, Space, BPM et REC visent. Le commutateur
    garde son cadre rose.
  - **Domaine** : en vue chanson, un badge rose `SONG` précède le titre de chaque carte qui agit sur
    la chanson : la carte du motif (qui tient la liste des chansons, le badge seul en titre),
    `SPECTRUM` et `ARRANGE`. KIT, VIEW et PLAY n'en ont pas.
  - **NEXT** n'est plus un titre : la carte garde `PATTERN`, et un badge `NEXT` clignote (plein vert
    / creux grisé) au bout droit de sa bande ; la liste reste encadrée.
  - `WAITING_TITLE` et `SONG_TITLE` ont disparu (`WAITING_BADGE`, `SONG_BADGE`) ; le titre d'une carte
    vient de `card_head`, qui ne renvoie jamais un badge.
  - Docs : `README.md` (l'en-tête) et `docs/user-manual.html` (carte PLAY, carte PATTERN, ARRANGE).
- **Acceptation** : ✔ le mode courant est lisible sans survol (badge PLAY) ; ✔ `NEXT` n'est jamais un
  titre ; ✔ aucune carte ne change de domaine sans badge ; ✔ aucun contrôle ne bouge (seuls des textes
  et des puces dans les bandes de titre).
- **Tests** : `header_cards_have_one_title_each` (titres distincts, aucun n'est un badge ni un mode) ;
  `the_song_view_badges_its_cards_and_the_play_card_says_the_mode` (vue chanson en mode Pattern puis
  Song, retour à la grille) ; `the_badges_fit_their_bands_beside_the_titles` (toutes les échelles :
  chaque puce dans sa bande, sans toucher le titre) ;
  `the_header_cards_are_apart_on_the_metal_and_hold_their_controls` reste vert.
- **Reste** :
  - Captures `header.png`, `song-panel.png` (et les vues qui montrent l'en-tête) à régénérer ; le
    rendu a été vérifié avec `ORDRUMBOX_SCREENSHOT`, mais les captures de `docs/` ne sont pas
    refaites.
  - `loop_of_song` suit encore la vue autant que le mode (reste de UI-01) : c'est **UI-20**.

### UI-03 — Carte VIEW complète et sans trou — ✅ fait (SONG ; NOTE/TRACK en UI-19)

- **Priorité** : P1 — **Type** : manquant — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/panel/tabs.rs` (`ViewButton::ALL`),
  `crates/ordrumbox-ui/src/view/header.rs` (`header_controls`, rangée des vues),
  `crates/ordrumbox-ui/src/session_header.rs` (`view_buttons`).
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

### UI-04 — Contrôles de live toujours accessibles — ✅ fait

- **Priorité** : P1 — **Type** : manquant — **Effort** : M
- **Où** : `crates/ordrumbox-ui/src/mixer.rs` (master, seul endroit),
  `crates/ordrumbox-ui/src/menu/build.rs` (`play_menu` : métronome F9, tap tempo F8),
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
- **Tests** : un test d'items qui trouve `Id::Master` (existe) et `Id::Panic` (à créer) dans la
  vue grille ; un test moteur du panic (aucune voix après) ; un scénario d'annulation si le master est une étape d'undo (sinon
  le documenter comme réglage).
- **Risques** : largeur de l'en-tête (UI-14) ; ne pas ajouter de contrôle qui allonge la rangée sans
  repli.
- **Ce qui a changé** :
  - Carte PLAY : un knob **MASTER** à côté du BPM (`Id::Master("volume")`, la valeur du mixer, même
    spec en style knob : `Spec::styled`) ; dans la bande de titre, **PANIC**, **CLICK** (métronome,
    allumé quand il joue) et **TAP**, à des rects fixes (`HeaderControls::panic/metronome/tap`) que
    le badge de mode ne recouvre pas. `KNOB_W` passe de 46 à 40 pour garder la largeur de la carte.
  - Panic : `Session::panic` (bouton, menu **Play > Panic**, `Command::Panic`) → `Controller::panic`
    → drapeau de l'`Inbox`, pris avant les commandes du bloc → `Engine::panic` : voix samples et
    synthé coupées net (`silence`), notes live en attente oubliées, notes MIDI tenues terminées, filtres
    du bus master remis à zéro (`MasterBus::clear` : sans ça, le passe-haut à 35 Hz rendait la chute en
    « thump » sur plusieurs ms). La passe, la position et les queues d'écho/réverb continuent.
  - Le master est un **réglage** (sauvé avec le master, message « (not undoable) »), comme au mixer.
- **Tests** : `panic_cuts_every_voice_and_the_pass_plays_on` (moteur),
  `panic_cuts_the_sound_and_the_pass_plays_on` (scénario), `the_live_controls_stay_in_the_header_in_every_view`,
  `the_header_master_is_the_mixer_master_a_setting_not_an_undo_step`, rects dans la bande
  (`view/tests.rs`, `the_badges_fit_their_bands_beside_the_titles`).
- **Reste** : la capture `docs/images/screenshots/header.png` (et `window-grid.png`) montre l'ancienne
  carte PLAY ; à reprendre à la main.

---

## Vague 2 — contrôles et découverte

### UI-05 — Groove global au niveau du motif

- **Priorité** : P2 — **Type** : manquant — **Effort** : L — **Décision**
- **Où** : `crates/ordrumbox-core/src/track.rs` (`groove`, `grooveAmount` par piste),
  `crates/ordrumbox-ui/src/editors/tables.rs` (`LOOP_PROPS`, `grooveAmount`),
  `crates/ordrumbox-ui/src/editors/tabs.rs` (`loop_tab`, onglet Loop de la piste).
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
- **Fait** (option A) : `Pattern::groove` / `groove_amount` (clés `groove`, `grooveAmount`) et
  `Pattern::groove_of` ; le groove de piste devient `Option<Groove>` (absent = celui du motif). Carte GENERATE :
  liste de groove + bouton `GRV` (`view/header.rs`, `session_groove.rs`) ; onglet Loop : entrée `Pattern` en tête,
  et bouger l'Amount d'une piste qui suit le motif lui donne ce groove en propre (`Editor::update_track`).
  Outil MCP `setPatternGroove`. Sept presets ajoutés (Pushed, Ghost notes, Funk 16th, House 16th, Samba, Loose,
  Drunk). Aucun snapshot n'a changé. Tests : `a_track_plays_its_own_groove_else_the_pattern_s` (core),
  `a_track_plays_the_pattern_s_groove_unless_it_has_its_own` (engine),
  `the_pattern_groove_is_set_in_one_step_and_a_track_amount_makes_it_its_own` (logic),
  `the_header_sets_the_pattern_groove_which_a_track_plays_until_it_has_its_own` (ui, rects inchangés).
- **Reste** : les captures `docs/images/screenshots/header.png` et `window-grid.png` ne montrent pas encore la
  liste de groove ni le bouton GRV.

### UI-06 — Cases M/S/A/L et touches cohérentes — ✅ fait (option A, symboles)

- **Priorité** : P2 — **Type** : cohérence — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/grid.rs` (`draw_switches` : cases `M`, `S`, `A`, `L`),
  `crates/ordrumbox-ui/src/ui/keys.rs` (`shortcut` : `S` = solo, `M` = mute, `L` = **ToggleAccent**,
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
- **Correction** (option A, adaptée à la place) : les mots `AUTO` / `LOCK` ne tiennent pas dans une
  case (au plus 14 px par unité d'échelle, une lettre de 8) ; les deux cases sans touche portent un
  symbole, dessiné dans `font/symbols.rs` : `↻` (`font::AUTO_MODE`) pour le mode auto, un cadenas
  (`font::LOCKED`) pour le verrou. `TrackBox::label` dit ce que montre chaque case ; `M` et `S`
  restent des lettres, car ce sont leurs touches. `L` reste l'accent, sans case qui le contredise.
  L'aide au survol nomme la case (`MUTE`, `SOLO`, `AUTO`, `LOCK`) et dit sa touche quand elle en a
  une (« M: the cursor's track »).
- **Tests** : `ui/tests.rs`, `a_letter_on_a_switch_box_is_its_key` (une lettre seule sur une case
  est la touche de sa commande, et une case sans touche ne montre pas de lettre) ; le test des
  symboles de `font.rs` couvre les deux nouveaux.

### UI-07 — Lever les homonymes « Auto » — ✅ fait

- **Priorité** : P2 — **Type** : cohérence — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/grid.rs` (case `A` = mode auto d'Evolve),
  `crates/ordrumbox-ui/src/view/header.rs` (`AutoAssign`, « every track back on auto-assign »),
  `crates/ordrumbox-ui/src/editors/tabs.rs` (`simple_generation` : option « Auto » de l'onglet
  Generate),
  `crates/ordrumbox-ui/src/control_help.rs` (`setting_help`, `autoMode`).
- **Constat** : « Auto » désigne trois choses : le mode auto d'une piste (case `A`, Evolve),
  l'auto-assignation d'échantillon (Auto-assign), et l'option Auto de l'onglet Generate.
- **Proposition** : renommer dans l'UI (et les tooltips) — `Evolve` pour le mode de piste,
  `Auto sample` pour l'assignation, `Generate` / `Automatic` (ou `Engine`) pour l'option. Un mot =
  un concept.
- **Acceptation** : aucune étiquette « Auto » ne recouvre deux concepts ; chaque tooltip dit lequel.
- **Tests** : un test de table des libellés (unicité) ou, à défaut, une section de `README.md` /
  `docs/user-manual.html` mise à jour ; hints cohérents.
- **Ce qui a changé** : cinq sens de « Auto » trouvés, un mot chacun.
  - Mode de piste : **Evolve** partout (interrupteur de l'onglet Generate, aide de la case `↻`,
    `TrackState::Auto.label()`, **Pattern > Track in Evolve**, **Live > Evolve (every track)**, aides de
    Groovy, Engine, Drift).
  - Assignation : **Auto sample** (LED de l'onglet Sound, **Auto sample on every track** / Shift+J,
    messages et pas d'annulation, aide d'ASSIGN).
  - Bouton du kit « instrument depuis le nom de fichier » : `AUTO` → **NAME** (aide *From name*) ; `GUESS`
    ne tenait pas dans `KIT_AUTO_W` (40 px, 4 lettres).
  - Density < 0 : `Auto` → **Form** (la section de la forme décide).
  - Automation : `RE-AUTO` → **RESUME**, et **Play > Re-enable automation** → **Resume automation**
    (`SongButton::ResumeAutomation`, `Command::ResumeAutomation`).
  - Au passage : les hints de Shift+D / Shift+S disaient « in auto mode (again: off) », faux depuis que
    ces touches écrivent une fois ; ils disent « new lines in the style ».
  - Docs : `README.md`, `docs/user-manual.html`, `docs/screenshots.html` (dont les cases `A` / `L`
    restées de l'avant-UI-06), `CHANGELOG.md`.
- **Tests** : `no_label_says_auto_for_two_things` (`control_help.rs`) : le mot de chaque concept, et aucun
  libellé de bouton, d'état ou d'aide qui dise « auto » seul.
- **Reste** : les noms de code (`auto_mode`, `Id::AutoAll`, `KitAutoInstrument`) et le contrat MCP
  (`autoMode`, `togglePatternAuto`, « auto mode » dans `INSTRUCTIONS`) ne changent pas : ce sont des
  clés de fichier et d'API. **Live > Perform auto** garde « auto » au sens de « tout seul », sans
  homonyme dans l'UI. Les captures (`grid.png`, `track-editor-gen.png`, kit) montrent encore les anciens
  libellés.

### UI-08 — Un seul canal pour message, aide et toast

- **Priorité** : P2 — **Type** : redondance — **Effort** : M — **Décision**
- **Où** : `crates/ordrumbox-ui/src/session_toast.rs` (`FLASH` 1 s, `MESSAGE_SHOWN` 4 s,
  `TOAST_LIMIT` 5), `crates/ordrumbox-ui/src/view/draw.rs` (`draw_footer`),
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
- **Fait (option A)** : `Flash::shown` (`session_toast.rs`) ne donne une échéance au message du pied de page
  que toasts coupés ; toasts actifs, `message_shown` est vide et le pied de page montre l'aide dès l'action.
  Rallumer les toasts rend le pied de page à l'aide. Seul canal du message, un toast reste 2 s (`FLASH`, 1 s avant). Le journal d'actions garde tous les messages ; les bandes
  d'erreurs de démarrage ne changent pas.
  - Tests : `with_toasts_on_a_message_leaves_the_footer_to_the_help`,
    `with_toasts_off_a_message_only_goes_on_the_status_line` (`ui/tests.rs`).
  - Docs : `docs/user-manual.html` (§ 6, View > Toasts), `CHANGELOG.md`, `DEVELOPMENT.md`.

### UI-09 — Sélecteurs de performance + filtre de liste — ✅ fait (◄ ►, filtre)

- **Priorité** : P2 — **Type** : inadapté — **Effort** : M
- **Où** : `crates/ordrumbox-ui/src/session_header.rs` (`header_selects` : motif, kit en
  `Kind::Select`),
  `crates/ordrumbox-ui/src/panel/dropdown.rs` (`LIST_ROWS = 14`),
  `crates/ordrumbox-ui/src/session_header.rs` (`generation_items` : style ; presets de synthé).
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
- **Fait** :
  - **Filtre** (`panel/dropdown/filter.rs`) : dans toute liste ouverte, taper garde les lignes qui contiennent le
    texte (casse ignorée), la première surlignée ; le texte s'affiche sur le contrôle qui a ouvert la liste (ou sur
    le titre d'un menu) ; Backspace retire une lettre, Échap efface, un second Échap ferme ; « no match » quand rien
    ne reste. La liste garde ses rangées : rien ne bouge en tapant. Remplace le saut à la première lettre.
  - **Recherche à plat** (`Dropdown::with_search`) : les listes à groupes (motifs par style, instruments par
    catégorie, presets de synthé par instrument et style) cherchent dans tous les motifs, instruments ou presets.
  - **Sélecteur** : boutons **◄ ►** dans la carte PATTERN (motif précédent / suivant en un clic, comme `[` `]`),
    sous la liste, à largeur d'en-tête égale (NEW, DUP, INFO rétrécis). Le motif qui joue est marqué d'un ►
    vert dans la liste PATTERN, sur son style et sur sa ligne (`with_marked`).
  - Tests : `typing_keeps_the_lines_that_hold_it_whatever_the_case`,
    `a_long_list_filtered_scrolls_among_its_matches`, `a_menu_of_submenus_searches_its_every_leaf` (`filter.rs`),
    `typing_in_the_pattern_list_searches_every_pattern` (`session_pattern_tags.rs`), ◄ ► dans
    `the_header_cards_run_the_pattern_commands_and_set_its_key_and_scale` (`session_panel.rs`).
  - Docs : `README.md`, `docs/user-manual.html` (listes, carte PATTERN), `CHANGELOG.md`, `DEVELOPMENT.md`.
- **Reste** : pas de rangée de pads de motifs (place dans l'en-tête, UI-14) ; la capture `header.png` ne montre pas
  ◄ ►.

### UI-10 — Spins de compteurs remplacés ou draguables

- **Priorité** : P2 — **Type** : inadapté — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/editors/note.rs` (`NoteRow::Count`, `Column::Spins`),
  `crates/ordrumbox-ui/src/editors/tables.rs` (`NOTE_GROUPS` : Cycle, Retrigger, Euclidean…),
  `crates/ordrumbox-ui/src/panel.rs` (`Kind::Spin`).
- **Constat** : des compteurs 1–16 se règlent aux flèches ou à la molette ; aller à 12 demande
  beaucoup de clics. Un knob/slider serait plus rapide.
- **Proposition** : rendre l'écran du spin **draguable** comme une valeur (glissement vertical,
  Shift = fin), en gardant les flèches pour la précision ; ou remplacer les compteurs par des knobs
  quand la place le permet.
- **Acceptation** : un compteur se règle à 12 en un glissement ; les flèches et la molette marchent
  toujours ; rien ne bouge dans la carte.
- **Tests** : tests de `control` sur le drag d'un spin ; `editors/tests.rs` sur les items.
- **Ce qui a changé** : l'écran de **tout** spin (note editor, synthé) se drague : un pas tous les 8 px
  vers le haut ou le bas (24 px avec Shift ; changer Shift en cours de geste repart du choix atteint,
  sans saut), tenu aux deux bouts. Un clic sans pas ouvre la liste au relâchement (et non plus à
  l'appui). Flèches, molette et touches inchangées ; les knobs n'ont pas été retenus (place, et rien
  ne bouge dans la carte).
  - Code : `session_spin.rs` (nouveau : `SpinDrag`, `hold_spin`, `spin_drag_move`, `release_spin`,
    `stepped_choice`), `session_panel_input.rs` (`press_spin` tient l'écran, `mouse_move`,
    `mouse_up`), `session_chrome.rs` (`Widgets::spin_drag`, `is_held` : pas de tooltip ni de survol
    de grille pendant le geste), `session_hints.rs` (le hint du spin dit le drag).
  - Un drag d'un compteur de note est un seul pas d'undo (`UndoStep::Joined`) ; sur un spin du
    synthé ou une liste de piste, chaque pas en est un, comme à la molette.
  - Docs : `README.md`, `docs/user-manual.html`, `CHANGELOG.md`.
- **Tests** (faits) : `stepped_choice` en table ; `a_spin_dragged_by_its_screen_reaches_twelve_in_one_gesture`
  (12 en un glissement, rect inchangé, un pas d'undo, Shift plus fin) ;
  `a_spin_screen_clicked_without_a_drag_opens_its_list` (liste au clic, flèches et molette intactes).

### UI-11 — Plage de Length cohérente avec le modèle

- **Priorité** : P2 — **Type** : inadapté — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/editors/tables.rs` (`MAX_LENGTH_SLIDER = 16.0`),
  `crates/ordrumbox-core/src/note.rs` (`MAX_LENGTH_STEPS = 1024.0`),
  `crates/ordrumbox-ui/src/editors/tables.rs` (`note_range` pour le MCP).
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
- **Ce qui a changé** (première option) : le knob Length va de 0,25 à `MAX_LENGTH_STEPS` (1024),
  en logarithmique (`Spec::log`, 1 pas au sixième de l'arc) ; la saisie au clic droit (« type a
  value ») prend toute la plage. Avant, une note de 64 pas étirée au piano roll affichait 64 mais
  revenait à 16 au moindre geste sur le knob. `note_range` (MCP) n'a plus de cas particulier : c'est
  la plage du knob. La lane LENGTH reste linéaire de 0,25 à 16 (`MAX_LENGTH_LANE`, ex-
  `MAX_LENGTH_SLIDER`) : une note plus longue remplit sa barre.
  - Code : `editors/tables.rs` (`LENGTH_KEY`, `MAX_LENGTH_LANE`, `is_log_knob`, `lane_prop` : la
    plage des barres de chaque lane, qui remplace trois copies de `LANES.get(..).and_then(note_prop)`
    dans `session_lane.rs`, `view/grid.rs`, `piano_roll/draw.rs`), `editors/note.rs` (knob log).
  - Docs : `README.md`, `docs/user-manual.html`, `CHANGELOG.md`.
- **Tests** (faits) : `the_length_knob_sets_what_the_model_plays_and_its_lane_keeps_its_scale`
  (plage, note de 64 affichée telle quelle, arc log, saisie bornée à 1024, rects inchangés, lane à
  16) ; `the_tool_list_parses_with_the_settings` vérifie `lengthSteps` 0,25–1024 dans le schéma MCP.

### UI-12 — Retirer le logo en double — ✅ fait

- **Fait** : un seul logo, dans la barre de menu à gauche de la bibliothèque, visible dans toutes
  les vues (sinon la marque n'apparaissait plus que dans About). Plus de logo dans la lane de la
  grille ni dans la tête du synthé, plus de carte à l'emblème (la carte Master finit sa rangée). La lane garde sa hauteur minimale (62, `MIN_LANE`) :
  à 26 (nom + liste seuls) ses barres et celles du piano roll devenaient trop basses pour la souris ;
  `min_window_size` ne change pas. Reste : régénérer `grid.png`, `synth-editor.png`, `header.png` et `window-grid.png` depuis l'app.

- **Priorité** : P3 — **Type** : esthétique — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/grid.rs` (`draw_lane_logo`),
  `crates/ordrumbox-ui/src/view/layout/lane.rs` (`LANE_LOGO_HEIGHT`, `LANE_LOGO_GAP`),
  `crates/ordrumbox-ui/src/synth_paint.rs` (`LOGO`, `EMBLEM` : logo à droite de la barre de preset),
  `crates/ordrumbox-ui/src/synth_view.rs` (`EMBLEM_GROUP`, la carte à l'emblème).
- **Constat** : le logo orDrumbox s'affiche dans la lane de la grille et **deux fois** dans l'éditeur
  de synthé (le logo à droite de la barre de preset, plus la carte à l'emblème), en plus d'About.
  Trois marques décoratives qui prennent la place du contenu.
- **Proposition** : garder la marque dans About et l'icône de fenêtre ; retirer celle de la lane
  (l'espace revient à la liste des réglages), le logo de la tête du synthé et la carte à l'emblème
  (l'espace revient aux contrôles).
- **Acceptation** : aucune marque décorative dans le chrome (hors About et icône de fenêtre) ; la
  lane et la tête du synthé gagnent l'espace ; la mise en page ne bouge pas au changement d'état.
- **Tests** : réécrire `the_lane_logo_and_list_keep_their_places` (view/tests.rs) et
  `the_list_stays_put_and_the_bars_take_the_room_left` (`session_lane.rs`) ; captures `grid.png`,
  `synth-editor.png` (et `header.png`, `window-grid.png` pour la barre de menu) régénérées ; `min_window_size`
  éventuellement modifié.

### UI-13 — Zones réservées vides (note editor, synthé) — ✅ fait (option B, D3)

- **Fait** : le note editor se repliait déjà par l'utilisateur (bouton NOTE, F7, UI-19), mémorisé dans
  `resume`. Le synthé a maintenant un bouton **Cards** dans sa barre de preset : la liste de ses cartes
  (▼ montrée, ► repliée), un choix replie la carte jusqu'à sa tête (LED et titre ; les familles
  oscillateurs, LFO et enveloppes à leur nom), ou la déplie (`synth_fold.rs`, `session_synth_fold.rs`).
  Une rangée toute repliée rend sa hauteur ; une carte repliée dans une rangée d'autres reste aussi haute
  qu'elle. Choix de vue, pas d'étape d'annulation ; mémorisé dans `resume.synthFolded`. Aucun état du
  preset ne replie une carte. Un bouton ▼ dans la tête de chaque carte a été écarté : les familles n'ont
  pas de tête libre (les contrôles de VCO1 vont jusqu'au coin). `min_window_size` couvre toujours le
  synthé déplié. Tests : `synth_fold.rs`, `session_synth_fold.rs`.

- **Priorité** : P3 — **Type** : esthétique — **Effort** : M — **Décision**
- **Où** : `crates/ordrumbox-ui/src/editors/note.rs` (doc de `card_width` : « without one, they
  are empty »),
  `crates/ordrumbox-ui/src/synth_view.rs` (`CARDS_H = 552`),
  `crates/ordrumbox-ui/src/editors/tests.rs` (`the_rows_stay_put_without_a_sample`),
  `crates/ordrumbox-ui/src/session_synth.rs` (`every_card_fits_the_smallest_window`).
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

### UI-14 — Largeur plancher de l'en-tête / reflow — ✅ fait (barre LIVE en bas)

- **Fait** : la carte LIVE a quitté l'en-tête pour une **barre live** d'une rangée au pied de la fenêtre,
  au-dessus de la ligne d'aide (`view/live_bar.rs`, `session_live_bar.rs`) : LED Perform, LIVE, les douze
  triggers en trois groupes, VAR en slider, LED Evolve ; ARRANGE et ses boutons en vue chanson. L'en-tête
  passe de 1 504 à 1 236 px à ×1 : la fenêtre tient en 1 280 sans scroll horizontal, sans deuxième rangée
  de cartes. La barre coûte 28 px de haut. Captures de `docs/images/screenshots/` à refaire.

- **Priorité** : P3 — **Type** : esthétique — **Effort** : L — **Décision**
- **Où** : `crates/ordrumbox-ui/src/view/header.rs` (`Cards`, `header_controls`,
  `HeaderControls::width`), `crates/ordrumbox-ui/src/view/layout.rs` (`min_window_size`),
  `crates/ordrumbox-app/src/main.rs` (`INITIAL_SIZE`), `crates/ordrumbox-ui/src/scroll.rs`
  (`MIN_WINDOW`).
- **Constat** : l'en-tête est une seule rangée de six cartes qui ne se replie pas ; la largeur
  minimale de la mise en page en découle (1 504 px à ×1, `header_controls(Scale::ONE).width` ;
  1 568 avant que la carte EDIT ne rejoigne GENERATE, UI-18). Sur un portable 1 280, on scrolle
  horizontalement ; il n'y a aucun reflow.
- **Proposition (décision)** :
  - **A (recommandé)** : en-tête sur **deux rangées** sous une largeur seuil (transport + motif +
    vues au-dessus ; génération (QUANT et CLEAR compris) + live + kit en dessous). `HEADER_CONTROLS_HEIGHT` devient
    fonction de la largeur ; `min_window_size` descend vers ~1 000 px.
  - **B** : cartes repliables (une carte se réduit à sa bande de titre) avec un état mémorisé.
- **Acceptation** : à 1 280 × 800 et ×1, la mise en page tient sans scroll horizontal ; aucun
  contrôle ne bouge au changement d'état ; la mise en page reste exacte à chaque échelle entière
  (test adapté si le reflow change la règle des multiples).
- **Tests** : `whole_scales_need_whole_multiples_of_the_smallest_window` adapté ; nouveau test de
  reflow (deux largeurs, mêmes rects relatifs) ; captures régénérées.
- **Risques** : tous les calculs de `body_top`, `HEADER_CONTROLS_HEIGHT` et des captures ; à faire
  seul.

### UI-15 — Lisibilité typographique à ×1 — ✅ fait (paliers de taille du texte, D5)

- **Fait** : préférence **Text size** (Edit › Preferences) : *normal*, *large* (+25 %), *larger* (+50 %), gardée
  dans `settings.json` (`textSize`, `text_size.rs`). Elle fixe l'échelle de départ au-dessus de celle de l'écran ;
  le zoom (Ctrl±, `uiZoom`) s'y ajoute et Ctrl+0 y revient (`session_zoom.rs`). Le texte n'est donc pas
  indépendant de la structure : la police pixel est dessinée avec la mise en page, et environ 230 appels de
  texte et 55 tailles fixes en dépendent ; les découpler (l'option A à la lettre) voulait dire réécrire presque
  toutes les mises en page. Arbitrage du 2026-12-09 : des paliers, toute la mise en page grandit avec le texte,
  rien n'est tronqué. Tooltips ajoutés aux contrôles de l'en-tête et de la barre du bas qui n'en avaient pas
  (PLAY, REC, MASTER, PANIC, CLICK, TAP, la liste des motifs). Taille minimale documentée (1 280 × 852 à
  normal). Tests : `the_text_size_is_the_base_the_zoom_adds_to_and_comes_back_to`,
  `no_label_of_the_header_or_the_live_bar_is_cut_short_at_any_scale`,
  `every_control_of_the_header_and_the_live_bar_has_a_tooltip`.

- **Priorité** : P3 — **Type** : esthétique — **Effort** : L — **Décision**
- **Où** : `crates/ordrumbox-ui/src/font.rs` (`WIDTH = 6`, capitale 7 px),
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

### UI-16 — Générer un motif depuis le mode chanson — ✅ fait (GENERATE dans la barre du bas, D8)

- **Fait** : la barre live prend la hauteur de l'en-tête (80 px à ×1) et tient deux cartes dans toutes les
  vues : GENERATE (inchangée, `session_generate_card.rs`) puis LIVE sur deux rangées (LED Perform et titre,
  LED Evolve au bout de la bande ; triggers 8 + 4, VAR) ou ARRANGE en vue chanson. L'en-tête garde une carte
  SPECTRUM fixe, dans toutes les vues, assez large pour que l'en-tête reste à 1 280 px (les éditeurs du
  corps sont mis en page pour cette largeur). En vue chanson, GENERATE agit sur le motif sélectionné.
  Coût : la fenêtre minimale passe de 1 280 × 800 à 1 280 × 852 ; la taille des tests de session passe de
  680 à 732 de haut. Captures de `docs/images/screenshots/` à refaire (en-tête, barre, chanson).
  Test : `the_song_view_generates_the_pattern_selected_without_leaving_it`.

- **Priorité** : P3 — **Type** : flux — **Effort** : M — **Décision**
- **Où** : `crates/ordrumbox-ui/src/session_header.rs` (`shown_cards` : la vue chanson remplace
  la carte GENERATE, QUANT et CLEAR compris, par le spectre), `crates/ordrumbox-ui/src/session_song_cards.rs`,
  `crates/ordrumbox-ui/src/session_generate.rs`.
- **Constat** : en mode chanson, les outils de génération disparaissent au profit d'un spectre ; il
  faut revenir en mode Pattern pour régénérer une ligne, ce qui casse le flux « j'arrange et
  j'ajuste ».
- **Proposition** : garder la carte GENERATE (avec QUANT et CLEAR) disponible en mode chanson, et déplacer le
  spectre dans une carte secondaire ou dans le pied de page. Si la place manque, un tiroir
  « Pattern tools » s'ouvre depuis la carte PATTERN.
- **Acceptation** : depuis la vue chanson, on peut régénérer la ligne du motif sélectionné sans
  changer de mode ; le spectre reste visible quelque part.
- **Tests** : scénario « vue chanson + commande de génération » ; un test d'items qui trouve
  `Id::Generate*` en mode chanson.

### UI-17 — État de sauvegarde visible au premier regard — ✅ fait (titre de fenêtre)

- **Fait** : le titre de fenêtre porte le nom du projet, suivi de l'état quand les éditions ne sont pas
  sur disque : « Nom — orDrumbox 2.x », « Nom • modified — … », « Nom • save failed — … », « Nom • not
  saved — … » (`Session::window_title`, `LibraryState::title_mark`). L'app le remet à jour après chaque
  image, seulement s'il a changé. La barre de menu garde le rappel (échec en rouge, déjà `ALERT`).
  Pas de « Saving… » : l'écriture est synchrone sur le fil de l'UI, aucune image ne la verrait ;
  *modified* dit déjà qu'une sauvegarde suit d'une seconde. Tests : `session_library_file.rs`.

- **Priorité** : P3 — **Type** : manquant — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/menu/draw.rs` (`draw_library`),
  `crates/ordrumbox-ui/src/session_saving.rs` (`library_state`),
  `crates/ordrumbox-app/src/main.rs` (`resumed`, `with_title` : « orDrumbox BUILD »).
- **Constat** : le nom du projet et son état (saved / modified / failed) sont un point de 4 px et un
  mot à l'extrême droite d'une barre de 14 px. Le titre de fenêtre ne porte ni le nom ni l'état.
- **Proposition** : mettre le nom du projet et l'état dans le **titre de fenêtre** (« Projet —
  orDrumbox », « Projet • modifié ») et garder la barre de menu comme rappel ; afficher « Saving… »
  pendant une écriture, « Save failed » en rouge.
- **Acceptation** : le nom du projet est visible dans le titre ; l'état « modifié / enregistré /
  échec » est lisible sans ouvrir le menu ; l'échec reste visible.
- **Tests** : test de `library_state` (déjà couvert) ; test du titre de fenêtre si l'app expose la
  construction du titre ; capture de la barre de menu.

### UI-18 — Priorité du bouton Compact — ✅ fait (carte EDIT fondue dans GENERATE)

- **Priorité** : P3 — **Type** : flux — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/session_header.rs` (`EDIT_BUTTONS`, `generation_items`,
  `shown_cards`), `crates/ordrumbox-ui/src/view/header.rs` (`HeaderCard`, `header_controls`,
  `spectrum_card`).
- **Constat** : « Compact » (couper chaque boucle de piste à sa partie répétée) est une opération de
  niche, à côté de Quantize/Humanize/Clear qui sont du quotidien, dans la carte la plus en vue.
- **Correction** (plus loin que la proposition, qui gardait HUMAN) :
  - HUMAN et COMPACT quittent l'en-tête ; **Edit › Humanize...** et **Edit › Compact tracks**
    restent (un clic de plus que le bouton).
  - Avec deux boutons, la carte EDIT ne valait plus sa marge : `HeaderCard::Edit` disparaît, et
    QUANT au-dessus de CLEAR devient une colonne de la carte GENERATE, entre scale/key et le groove
    (`edit_buttons: [Rect; 2]`). L'en-tête passe de sept à six cartes et de 1 568 à 1 504 px à ×1.
  - En vue chanson, le spectre prend la place de la carte GENERATE seule (`spectrum_card`), donc
    un peu plus étroit qu'avant.
  - Docs : `README.md`, `docs/user-manual.html` (tableau de l'en-tête), `docs/screenshots.html`.
- **Acceptation** : ✔ l'en-tête ne garde que les opérations quotidiennes (QUANT, CLEAR) ; ✔ Humanize
  et Compact restent au menu Edit ; ✔ aucun contrôle ne bouge au changement d'état.
- **Tests** : `the_header_cards_are_apart_on_the_metal_and_hold_their_controls` vérifie QUANT et
  CLEAR dans GENERATE ; `the_header_cards_run_the_pattern_commands_and_set_its_key_and_scale`
  (QUANT ouvre la carte de quantize) reste vert.
- **Reste** : les captures `docs/images/screenshots/header.png`, `window-grid.png` et
  `song-panel.png` montrent encore la carte EDIT ; à régénérer.

### UI-19 — Boutons NOTE et TRACK dans la carte VIEW — ✅ fait (quatrième colonne)

- **Priorité** : P2 — **Type** : manquant — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/view/header.rs` (rangée des vues, deux lignes),
  `crates/ordrumbox-ui/src/session_panel_edit.rs` (`toggle_track_editor`,
  `toggle_note_editor`), `crates/ordrumbox-ui/src/menu/build.rs` (`view_menu`).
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
- **Ce qui a changé** (ni A ni B : une quatrième colonne) : `TRACK` sur la première ligne, `NOTE` sur
  la seconde, après `SYNTH` et `SONG`. La hauteur de l'en-tête ne change pas et rien n'attend UI-14 ;
  la carte VIEW, la dernière, s'élargit de 44 px (×1) et `min_window_size` avec elle (1504 → 1548 à
  ×1 ; une fenêtre plus petite défile, `scroll.rs`). `SONG` passe de 36 à 40 px pour que la colonne
  soit alignée ; aucun autre bouton ne bouge.
  - Les deux boutons sont des `Id::Command(TrackEditor | NoteEditor)` (pas des `ViewButton` : pas de
    `Workspace`), allumés comme les coches du menu View (`is_track_editor_shown`, qui suit le panneau
    de la vue chanson à part, et `panes.note_editor`).
  - Code : `view/header.rs` (`HeaderControls::track_editor`, `note_editor`), `session_header.rs`
    (`PANEL_BUTTONS`, `view_buttons`), `control_help.rs` (aide au survol).
  - Docs : `README.md`, `docs/user-manual.html`, `CHANGELOG.md`.
- **Tests** (faits) : `the_track_and_note_buttons_fold_their_panels_from_every_view` (grille, piano
  roll, chanson : clic, état allumé, rect inchangé, mode intact ; vue simple : les boutons de vue ne
  bougent pas) ; `every_track_editor_tab_fits_the_smallest_window` vérifie que les deux boutons tiennent
  dans la largeur minimale ; l'aide des deux commandes est couverte.
- **Captures** : `header.png` et toutes les vues qui montrent l'en-tête sont à régénérer.

### UI-20 — La boucle suit le mode, pas la vue — ✅ fait (option A)

- **Priorité** : P1 — **Type** : cohérence — **Effort** : S
- **Où** : `crates/ordrumbox-ui/src/session_transport.rs` (`loop_of_song`, `has_loop` et les
  commandes de boucle qui l'appellent), `crates/ordrumbox-ui/src/session_song_loop.rs`
  (`loop_measures_span`).
- **Constat** : `loop_of_song` vaut `is_song_mode() || song_view_open()`. Ouvrir la vue chanson en
  mode Pattern fait donc viser la boucle de la chanson aux commandes de boucle, alors que Space joue
  le motif. C'est ce que D1 interdit : une vue qui change en silence ce que vise une commande. Reste
  de UI-01 et UI-02, sans ticket jusqu'ici.
- **Proposition** :
  - **A (recommandé)** : `loop_of_song` ne dépend que du mode (`is_song_mode()`), comme REC. La vue
    chanson ouverte en mode Pattern montre la boucle de la chanson sans la commander.
  - **B** : garder la règle actuelle, mais badger les commandes de boucle (`SONG`) quand elles
    visent la chanson en mode Pattern, comme les cartes de UI-02.
- **Acceptation** : en mode Pattern, poser, effacer ou basculer la boucle agit sur la boucle du
  motif, vue chanson ouverte ou non (A) ; ou la cible est badgée (B). Aucun contrôle ne bouge.
- **Tests** : scénario « mode Pattern, vue chanson ouverte, commande de boucle » qui vérifie la
  boucle touchée ; idem en mode Song ; tests de `session_song_loop.rs` toujours verts.
- **Risques** : changement de comportement voulu, à noter dans `DEVELOPMENT.md` (« Changes of
  behaviour ») ; `README.md` et `docs/user-manual.html` si la boucle y est décrite.
- **Ce qui a changé** (option A) :
  - `loop_of_song` a disparu. Un `LoopTarget` (`Pattern`, `Song`, `menu_action.rs`) dit quelle boucle
    vise une commande : `toggle_loop`, `clear_loop` et `loop_menu` le prennent en paramètre.
  - Ctrl+L, Play > Loop et Play > Clear the loop visent `mode_loop()` (le mode seul) ; la coche du
    menu suit la même boucle (`is_loop_playing`).
  - Les boutons LOOP et CLEAR de la carte ARRANGE (badgée `SONG`) et le menu de la règle de la
    chanson visent toujours la chanson ; le menu de la règle de la grille et du piano roll, le motif.
  - « Play > Loop the song » devient « Play > Loop », actif sans chanson.
  - Docs : `README.md`, `docs/user-manual.html`, `DEVELOPMENT.md` (« Changes of behaviour »).
- **Tests** : `the_loop_commands_follow_the_mode_and_the_song_view_keeps_its_own`
  (`session_song_loop.rs`).
- **Reste** : un seul drapeau `is_loop_on` sert aux deux boucles ; couper celle du motif coupe aussi
  celle de la chanson. Hors de UI-20.

---

## Décisions de design à trancher

Ces points conditionnent plusieurs tickets ; les trancher avant de coder évite des allers-retours.

- **D1 — Vue vs mode** (UI-01) : **tranchée** — une vue ne change jamais le mode ; le commutateur
  PATT/SONG est la seule autorité (option A) ; UI-02 rend ce mode lisible (badge de la carte PLAY).
- **D2 — Identité de l'en-tête** (UI-02, UI-16) : **tranchée** — badges (`SONG` avant le titre des
  cartes de la chanson, le mode au bout de la bande PLAY, `NEXT` en badge d'état), sans bande dédiée.
- **D3 — Espace réservé** (UI-13, UI-14) : **tranchée** — un mode compact par panneau (option B) : c'est
  l'utilisateur qui replie le note editor ou le synthé, jamais l'état ; le repli est mémorisé.
- **D4 — Largeur** (UI-14) : **tranchée** — la carte LIVE descend dans une barre live au pied de la fenêtre,
  ni deuxième rangée ni cartes repliables.
- **D5 — Typographie** (UI-15) : **tranchée** — une préférence « taille du texte » (option A), faite en
  paliers (normal / large / larger) qui fixent l'échelle de départ du zoom : la mise en page grandit avec le texte.
- **D8 — Génération en vue chanson** (UI-16) : **tranchée** — la carte GENERATE quitte l'en-tête pour la
  barre du bas, à côté de LIVE / ARRANGE, dans toutes les vues ; la barre prend la hauteur de l'en-tête ; le
  spectre garde une carte fixe dans l'en-tête, dans toutes les vues.
- **D6 — Groove** (UI-05) : **tranchée** — groove de motif (liste + bouton GRV dans la carte GENERATE),
  override par piste dans l'onglet Loop (entrée *Pattern* par défaut) (option A).
- **D7 — Feedback** (UI-08) : **tranchée** — pied de page réservé à l'aide (et à la chanson), messages en
  toasts ; toasts coupés, le message reprend le pied de page 4 s (option A).

## Ce qui n'est pas un ticket

- Les constats de `REVIEW.md` (bugs, règles `AGENTS.md`, dette) restent dans leur backlog.
- Les choix de sound design, de génération musicale et de format de fichier ne sont pas traités ici.
- « 7 thèmes de couleurs » et « 12 triggers Perform » ne sont pas des tickets : le premier est du
  confort à coût de test, le second est le cœur du live. On les garde, on documente leur coût.
