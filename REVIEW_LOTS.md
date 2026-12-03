# Lots de correction — revue de code

Les 346 constats de `REVIEW.md` regroupés en 20 lots de travail, du plus urgent au moins urgent.
Un lot = un sujet. Tous les lots se font sur la même branche (`review-lot1`). Les numéros renvoient aux constats de `REVIEW.md`.

Doublons repérés dans la revue (un seul correctif) : **145 = 223** (répéter un clip court),
**251 = 334** (relâchement à l'instant 0), **274 = 293** (nom par défaut d'un pattern),
**40 = 310** (globales de l'app). Le commit `264d43d` (« fix bugs ») a touché la zone du constat 339
(contournement de l'enveloppe de hauteur) : à revérifier avant de le traiter.

## Vue d'ensemble

| # | Lot | Priorité | Constats | Snapshots |
|---|-----|----------|---------:|-----------|
| 1 | Données perdues ou écrasées ✅ | P1 critique | 11 | non |
| 2 | Plantages, robustesse MCP, sécurité ✅ | P1 critique | 6 | non |
| 3 | Son faux en lecture et à l'export ✅ | P1 critique | 14 | **oui, audio** |
| 4 | MIDI : import, export, ports ✅ | P2 haute | 9 | oui (MIDI) |
| 5 | Transport et morceau : UI ↔ moteur ✅ | P2 haute | 8 | possible |
| 6 | Une commande = une étape d'annulation ✅ | P2 haute | 6 | non |
| 7 | Noms uniques et désignation par MCP ✅ | P2 haute | 11 | non |
| 8 | Erreurs avalées au chargement ✅ | P2 haute | 25 | possible (Issue) |
| 9 | Génération et composition ✅ | P3 moyenne | 18 | **oui** |
| 10 | Interaction UI ✅ | P3 moyenne | 11 | tables de test |
| 11 | Éditeur de synthé et préréglages ✅ | P3 moyenne | 16 | possible |
| 12 | Une source unique dans `core` ✅ | P4 dette | 33 | non (sauf écart) |
| 13 | Types : `enum`, `Option`, structs | P4 dette | 20 | non |
| 14 | Performance du chemin audio | P4 dette | 13 | **≤ 2e-5** |
| 15 | Globales et logique dans l'app | P4 dette | 5 | non |
| 16 | Découplage et taille des fichiers | P5 structure | 36 | non |
| 17 | UI : géométrie et dessin recopiés | P5 structure | 26 | non |
| 18 | Tests : helpers partagés | P6 hygiène | 16 | non |
| 19 | Outillage : `xtask` et `probe` | P6 hygiène | 8 | non |
| 20 | Docs, héritage JS, petites choses | P6 hygiène | 54 | non |

Ordre conseillé : 1 → 2 → 3, puis 12 avant 7–9 (ils s'appuient sur les fonctions uniques de `core`),
puis le reste. Le lot 14 se fait seul, mesuré en release, jamais mêlé à un changement de son.

---

## P1 — Critique

### Lot 1 — Données perdues ou écrasées ✅

L'utilisateur perd du travail ou un fichier, souvent sans message.

- **169** `store::write_atomic` sans `sync_all` avant `rename`, `.tmp` laissé en cas d'échec.
- **312** `export_folder` écrit les échantillons par `fs::write`, hors `write_atomic`.
- **185** `App::fail` sort sans `save_if_changed` ni `save_resume`.
- **136** `save_resume` à la sortie : son échec va dans un `message` que personne ne lit.
  (La lecture avalée de la ligne 66 de `session_resume.rs` reste au lot 8, avec 114.)
- **2** `move_aside` s'arrête au milieu sans dire où sont les fichiers déjà déplacés.
- **60** un réglage `demos` abîmé fait revenir les démos supprimées, puis l'enregistre.
- **305** un dossier sans WAV lisible remplace un kit du même nom (même d'usine) par un kit vide.
- **321** deux `kick.wav` de dossiers différents dans un kit : le second écrase le premier
  (même collision pour « My Kit » / « My_Kit »).
- **332** « duplicate » d'un préréglage écrase la copie `<clé>_copy` existante.
- **168** deux patterns peuvent garder le même id ; le second n'est plus atteignable.
- **150** WAV > 4 Gio : l'en-tête déborde sans erreur (`u32::try_from`).

Approche : commencer par `write_atomic` (169, 312), dont tout le reste dépend. Chaque correctif
avec son test (dossier `scratch_dir`).

### Lot 2 — Plantages, robustesse MCP, sécurité ✅

- **269** panique sur un nom de carte non ASCII dans l'éditeur de synthé (`g[..3]`).
- **42** `Control::Volume(40)` / `Mute(64)` paniquent : l'invariant n'est pas tenu par le type.
- **52** `panic!` d'invariant non marqué dans `master.rs` / `returns.rs` ; `master.rs` sans test des clés.
- **144** le pont MCP peut exécuter deux fois le même appel après un délai de réponse.
- **106** un lot JSON-RPC (tableau) reste sans réponse ; le client attend.
- **149** l'URL de release lue chez GitHub est ouverte sans contrôle de préfixe.

### Lot 3 — Son faux en lecture et à l'export ✅

Changements de son voulus : snapshots audio à réécrire par leur test `--ignored`, et une ligne
par constat dans `DEVELOPMENT.md`, « Changes of behaviour ».

- **183** fin d'un morceau à clip fractionnaire jamais jouée (`length_measures` arrondit, l'écran non).
- **239** deux clips voisins du même motif rejouent le même tirage (`HitsCache` indexé par motif).
- **85** delay à 0 s : lit l'échantillon le plus ancien de la ligne (écho de 2 s).
- **203** un verrou de note laisse le filtre (et la réverb) branchés jusqu'à la fin de la passe.
- **204** une LFO ou un couloir d'automation efface le verrou au tick suivant.
- **241** enveloppe de filtre à déclin nul : pointe d'un échantillon.
- **251 / 334** un relâchement à l'instant 0 n'est jamais pris (`-1.0` comme « aucun ») → `Option<f64>`.
- **333** `synth_patch` borne la vélocité puis se sert de la valeur brute.
- **262** Q de 20 à 24 : le bouton va à 24, le DSP borne à 20 (en littéral, 5 fois).
- **225** couloir Groove : temps sur piste droite, multiplicateur sur piste swinguée.
- **304** les exports perdent les retours dès qu'un kit change (`RenderSetup` refait avec les défauts).
- **322** une édition faite avant que le moteur prenne un `Play` n'est pas entendue dans la 1re passe.
- **107** `normalizeKit` vise 0 dB au lieu de −3 dB (contrat des kits).

---

## P2 — Haute

### Lot 4 — MIDI : import, export, ports ✅

- **147** l'export MIDI ignore le mode auto (le WAV le suit).
- **148** l'export MIDI écrit toujours 4/4 ; le chiffrage doit venir de `beat_count`.
- **167** l'import perd en silence les notes de batterie sans instrument.
- **320** la piste 0 d'un fichier de format 1 est sautée sans un mot.
- **306** (plausible) notes tenues sur l'instrument externe à la fermeture de la sortie.
- **307** (plausible) sans sortie audio, les notes reçues s'empilent puis partent d'un coup.
- **154**, **170**, **193** `DRUM_CHANNEL` ×2, `root_note` ×2, extensions MIDI ×2 : à faire avec ce lot.

### Lot 5 — Transport et morceau : UI ↔ moteur ✅

Le moteur et l'écran ne parlent plus du même motif ou de la même mesure.

- **163** déplacer un motif ne prévient ni le `Controller` ni `pattern_loop`.
- **165** F (motif au hasard) ne change pas le motif qui joue (et marque la bibliothèque modifiée).
- **164** le curseur de lecture d'un motif passe au motif suivant.
- **146** supprimer par MCP une chanson placée avant celle qui joue en décale une autre.
- **292** curseur du morceau faux sur un morceau de longueur fractionnaire.
- **303** le pied de page compte mal les mesures d'un morceau qui boucle sur une région.
- **145 / 223** répéter un clip de moins d'une mesure le pose sur lui-même (`ceil`), et le message ment.

À faire après le lot 3 (183 fixe la longueur de boucle unique dont 292 et 303 ont besoin).

### Lot 6 — Une commande = une étape d'annulation ✅

- **57** + **70** + **120** accord et suite d'accords : une étape par note ; la construction
  d'accord et `RollChord::intervals` vont dans `logic` (`Editor::add_chord`).
- **126** Compact tracks : une étape par piste (`compact_pattern` doit faire son `batch`).
- **166** automation sur une piste sans couloir : deux étapes.
- **222** `roll_delete_note` peut supprimer une autre note que `n`.

### Lot 7 — Noms uniques et désignation par MCP ✅

La règle d'un nom (normalisation, unicité) dans `Editor`/`core`, partagée par l'UI et les outils.

- **63** + **20** une seule normalisation du nom de piste (`trim().to_uppercase()`, ~10 copies) dans `core`.
- **128** renommer une piste dans l'UI accepte un nom pris ; MCP le refuse.
- **186** l'UI crée des patterns de même nom (`NewPat_3`, `<nom> copy`).
- **187** `addNotesToPattern` / `updateTrack` créent une piste au nom vide.
- **87** + **274 / 293** le nom montré d'un pattern, écrit de quatre façons : `Pattern::name_or_id`.
- **324** le message « at most {MAX_TRACKS} tracks » écrit sept fois.
- **1** `slugify` peut finir par un tiret.
- **21** `unique_id` impose le défaut `"pattern"` à tous ses appelants.

### Lot 8 — Erreurs avalées au chargement ✅

Règle « Errors » : une valeur illisible prend son défaut **et** l'`Issue` est montrée.

*Réglages lus une seule fois* (règle la dépendance à l'ordre du démarrage) :
**14**, **27**, **45**, **54**, **114**, **13**, **208**.

*Fichiers et records* :
- **105** les `Issue` d'un projet ouvert (Ouvrir, Importer, `openProject`) sont jetées.
- **73** `scales.json` qui n'est pas un objet ; **74** LFO non typé, forme inconnue ; **95** arpège ;
  **15** macros hors 0–100 ; **115** `beatCount` jusqu'à 1 024 ; **224** `retriggerRate` ≤ 0 ;
  **230** `Chance` hors 0–1 ; **244** `Groove` borné en temps ; **206** types de reverb/saturation ;
  **280** `"autoScale": ""` lu de deux façons.
- **205** mapping de kit : entrées écartées sans message ; **337** import de préréglages.
- **191** sélecteur de fichiers ; **299** `select_shared` ; **270** dossier des projets relu à chaque
  image, erreur tue ; **316** lignes d'état sans résumé.
- **96** `set_pattern_beat_count(f64)` retombe sur 4 en silence → entier, refus hors plage.

---

## P3 — Moyenne

### Lot 9 — Génération et composition ✅

Change les notes générées : snapshots de génération à réécrire et à noter.

- **58** des instruments mélodiques pris pour des batteries (deux sources de « drum »).
- **86** `randomizeTrack` ignore `composeLock` ; le refus va dans l'`Editor`.
- **184** la variation empile 2–3 notes sur le même pas.
- **188** hauteur calée sur la gamme hors de ±`pitch_range`.
- **240** un pas joué toujours reste interdit après l'apprentissage.
- **323** « Add random note » sort de l'étendue de la piste.
- **189** l'extension du fichier compte comme un mot (`BA.wav` → basse).
- **90** + **116** + **177** générateurs en `&mut dyn FnMut() -> f64` → `&mut Rng` ;
  débloque **6**, **8**, **273**, **288** (indices tirés à la main, poids filtrés différemment).
- **173** basse et mélodie écrites en double ; **245** swing/groove ; **246**, **254** `as usize` sur
  des valeurs de fichier.

### Lot 10 — Interaction UI ✅

- **221** note de hauteur fractionnaire non sélectionnable dans le piano roll.
- **59** l'ancre de zone ne suit pas les pistes.
- **227** changer de vue pendant un glisser laisse le glisser en cours.
- **127** défilement au pavé tactile perdu (cumuler le reste dans `Ui`).
- **279** une lettre s'arrête sur une commande grisée du menu.
- **190** une lettre ne saute jamais sur un lecteur (Windows).
- **226** aide de la barre de défilement du morceau fausse.
- **61** `Format::value` tronque au lieu d'arrondir (tables de test à refaire).
- **65** deux grilles d'arrondi pour un même contrôle ; **88** la règle des pas tronque au lieu
  d'arrondir ; **285** un arpège en tableau lu de deux façons.

### Lot 11 — Éditeur de synthé et préréglages ✅

L'éditeur recopie la voix et le modèle ; les copies ont divergé.

- Bugs : **249** deux définitions de « ligne libre » de la matrice (et **256**, `"off"`/`"NOT"` épars),
  **250** `_resetEnv` écrit, jamais lu, enregistré, **260** bande LFO de la courbe du filtre,
  **261** le scope ne sonne pas comme la voix.
- Copies : **264**, **271**, **272**, **338**, **339**, **340**.
- Types et noms : **341**, **343**, **257**, **266**, **255**.

---

## P4 — Dette qui prépare les bugs

### Lot 12 — Une source unique dans `core` ✅

Une règle qui doit rester la même partout : une fonction ou une constante, dans la caisse la plus
basse. À faire tôt : les lots 7–11 s'en servent.

- Notes et MIDI : **3** `step_percent` ×4, **4** + **232** `NOTE_NAMES` ×5, **5** C3 = 48 ×3 (la 3e copie est au constat 257, lot 11),
  **108** plage du piano roll, **34** + **64** touche/rangée d'une note, **66** `absolute_step`.
- Pas et temps : **30** + **78** `steps_per_beat()` / `beat_count()` accesseurs, **109**, **192**,
  **195**, **231** `step_to_beat`.
- Tempo : **31** `DEFAULT_BPM` ×5, **89** + **265** plage 20–300 en dur dans les messages et le catalogue MCP.
- Audio : **35** taille de bloc 128, **129** seuil d'interrupteur ×7, **130** dB → gain ×3, **336** deux
  `clamp` qui diffèrent sur NaN, **62** `lfo::wave`/`waveform` sous deux noms, **243**, **68** avance
  circulaire ×3 dans `strip/lines.rs`, **131** l'aperçu d'échantillon refait l'enveloppe de la voix.
- Divers : **32** vélocité de repli 0,8 (NaN = manquant), **91**, **113**, **175** + **327** `wrap`
  d'indice, **55** `saturating_add_signed` et page de `beat_window` ×3, **196**, **210**.

### Lot 13 — Types : `enum`, `Option`, structs

« A choice is an `enum`, absence is an `Option`. »

- Sentinelles et magiques : **33** modes en `f32`, **38**, **253**, **17** `Option<Option<f64>>` (et ce que le lot 11 a laissé du **341** : `SynthPatch::filter_slope`, `Layout::cell_rect`, `bar_at`).
- Chaînes pour des choix : **137**, **138**, **214**, **263** (`_toolbarAuto`), **276**, **284**, **295**.
- `bool` pour des choix : **75**, **197**.
- Tuples pour des structs : **44** (`PatternLoop` existe), **49**, **76**.
- Modèle : **9** macros dans `extra` → champs typés, **71** `ScaleList` à `Vec` parallèles,
  **77** `LoopLength`, **100** valeurs de retour de l'`Editor`.

### Lot 14 — Performance du chemin audio

Sans changement de son : snapshots ≤ 2e-5, mesures en release (`cargo test --release`, `probe`).
Mesurer avant et après chaque constat ; abandonner ce qui ne gagne rien.

- `match` ou décision par échantillon : **16** + **335** (LFO, coefficients SVF), **46** unison,
  **92** étages du strip, **211** `SampleVoice`, **213** `Strip::run`, **47** callback cpal.
- Calculs constants refaits : **229** `TAPE_BIAS.tanh()`, **242** deux `exp` par échantillon.
- Boucles : **48** interpolation cubique, **93** anneau du scope, **212** `end_notes` sur 2 048 notes.
- Hors fil audio : **117** autocorrélation O(n²) sur le fil de l'UI.

### Lot 15 — Globales et logique dans l'app

- **40 / 310** `static` partagés (`NOTES`, `MESSAGES`, `OPEN`, `CLOCK`, `FOLLOW`…) → `Arc` passés
  à la closure de `audio::build` ; l'audit doit aussi voir `static X: Mutex<…>` et les atomiques.
- **198** encodeur BMP et table des vues dans `ordrumbox-app`.
- **11** + **72** `update::command` sert à tout : son propre module ; `check_audio` hors de l'historique.

---

## P5 — Structure

### Lot 16 — Découplage et taille des fichiers

- Modules à deux sujets : **10** `engine/midi.rs`, **155** `update.rs`, **234**, **298**.
- Champs des autres et `pub` par habitude : **12**, **51**, **157**, **216** (ceux du mixer : lot 17, constat 296).
- Drapeaux `bool` et `dyn` : **43**, **158**, **215**.
- Fichier et format : **41** clé de fichier = libellé, **207** `KitSample` sans `json_record!`,
  **171** `read_if_present` + `to_json_pretty` ×9.
- Place des types : **94**, **135**, **153**, **156** ré-exports de `dsp` par `engine`, **176**,
  **209** `Cursor`/`StepAt`.
- Vue qui change l'état : **297**, **314**. Choix de l'éditeur principal ×5 : **308**.
- Taille et copies : **315**, **325**, **342**, **172**, **174**, **112** (`session_project_files.rs`),
  **151** (`wav.rs`, en-têtes et boucles écrits deux fois).
- Noms : **50**, **118**, **140**, **178**, **217**, **328**.

### Lot 17 — UI : géométrie et dessin recopiés

Un test de clic et son dessin doivent partager le même rectangle.

- Hit-tests recopiés : **37** notices, **110** menu, **111**, **286** grille, **326**.
- Ascenseurs et cadres : **133**, **152**. Raccourcis ×2 : **67**, **132**.
- Fonctions qui ne font que rendre une couleur du thème : **110**, **134**, **194**, **233**, **309**.
- Tables de l'UI qui redisent le modèle : **281**, **282**, **283**, **311**.
- Copies : **36**, **275**, **287**, **294**, **296**, **313**.
- Littéraux : **99**, **125**, **235**.

---

## P6 — Hygiène

### Lot 18 — Tests : helpers partagés

`fixtures()` / `snapshot_path()` / comparaison ligne à ligne réécrits dans ~12 fichiers, `rms`/`db` ×5,
dossiers temporaires faits à la main. Comparer les lignes **avant** leur nombre.

**7**, **39**, **69**, **80** (650 lignes de tables dans `control.rs`), **97**, **98**, **119**,
**122**, **143**, **162**, **182**, **202**, **302**, **319**, **331**, **346**.

### Lot 19 — Outillage : `xtask` et `probe`

- **228** l'audit du graphe laisse passer `[dependencies.foo]`.
- **124** angles morts de l'heuristique ; **53** fichier non UTF-8 sauté, message sans nom de fichier.
- **252** `probe choke` ignore `--presets` et le `kits.json` de `--kits`.
- **23**, **28**, **56**, **103**.

### Lot 20 — Docs, héritage JS, petites choses

À faire au fil des autres lots, fichier par fichier, ou en une passe finale.

- Héritage de l'app JS : **29**, **79**, **179**, **200**, **219**, **289**.
- Docs fausses, orphelines ou absentes : **81**, **121**, **141**, **160**, **180**, **199**, **218**,
  **236**, **247**, **258**, **267**, **277**, **290**, **300**, **317**, **329**, **344**.
- Petites choses : **18**, **19**, **22**, **24**, **25**, **26**, **82**, **83**, **84**, **101**,
  **102**, **104**, **123**, **142**, **161**, **181**, **201**, **220**, **237**, **238**, **248**,
  **259**, **268**, **278**, **291**, **301**, **318**, **330**, **345**.
- Boucles d'indices au lieu de `zip` / `enumerate` : **139**, **159**.

---

## Pour chaque lot

- `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo xtask audit`,
  `cargo test --workspace` verts avant de fermer.
- Un bug corrigé arrive avec le test qui l'aurait vu.
- Un snapshot réécrit seulement pour un changement voulu, noté dans `DEVELOPMENT.md`.
- Cocher le constat dans `REVIEW.md` (ou le retirer) au même commit.
