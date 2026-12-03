# Revue de code exhaustive

Fichiers `.rs` lus en entier, du moins récemment modifié au plus récent
(date du dernier commit). Constats seulement, rien n'est corrigé.

Classement :
- **Bug** : comportement faux ou contrat rompu.
- **Règle** : règle d'`AGENTS.md` enfreinte (découplage, erreurs, réutilisation, nommage, chemin audio…).
- **Nettoyage** : détail sans effet sur le comportement.

`cargo xtask audit --no-clippy` : 0 erreur, 0 avertissement au début de la revue.

## Méthode (pour reprendre)

- Ordre : `REVIEW_ORDER.txt` (une ligne par fichier : date du dernier commit, lignes, chemin), figé au
  début de la revue. Le n° d'un fichier est son n° de ligne. Ne pas recalculer l'ordre.
- Lots d'environ 5 000 lignes : `awk 'NR>=104 {c+=$2; print NR, c, $0}' REVIEW_ORDER.txt` donne le cumul
  (remplacer 104 par le premier fichier du lot).
- Relever seulement, ne rien corriger. Chaque fichier est lu en entier ; les appelants sont vérifiés
  quand un constat en dépend.
- Grille : les règles d'`AGENTS.md` (découplage, erreurs, réutilisation, nommage, chemin audio, Rust
  moderne, taille), plus les bugs.
- Constats numérotés à la suite d'un lot à l'autre ; une section « Lot N » par lot, et le tableau
  d'avancement mis à jour.
- À vérifier au lot de `dsp/src/synth.rs` : le constat 16 (`lfo::wave` par échantillon).

## Avancement

| Lot | Fichiers | Lignes | Période | État |
|-----|----------|--------|---------|------|
| 1 | 1–34 | ~5 000 | 31/10 → 16/11 | fait |
| 2 | 35–71 | ~5 000 | 16/11 → 24/11 | fait |
| 3 | 72–103 | ~5 000 | 24/11 → 25/11 | fait |
| 4 | 104–134 | ~5 000 | 25/11 | fait |
| 5 | 135–157 | ~5 200 | 25/11 | fait |
| 6 | 158–175 | ~5 200 | 25/11 | fait |
| 7 | 176–191 | ~5 150 | 25/11 | fait |
| 8 | 192–206 | ~6 120 | 25/11 | fait |
| 9 | 207–218 | ~4 860 | 25/11 | fait |
| 10 | 219–229 | ~5 150 | 25/11 | fait |
| 11 | 230–259 | ~5 560 | 25/11 → 26/11 | fait |
| 12 | 260–273 | ~5 560 | 26/11 | fait |
| 13 | 274–292 | ~4 770 | 26/11 → 27/11 | fait |
| 14 | 293–311 | ~5 850 | 27/11 | fait |
| 15 | 312–333 | ~5 050 | 27/11 → 28/11 | fait |
| 16 | 334–344 | ~5 030 | 28/11 | fait |
| 17 | 345–358 | ~4 930 | 28/11 → 29/11 | fait |
| 18 | 359–374 | ~4 930 | 29/11 → 30/11 | fait |
| 19 | 375–386 | ~5 510 | 30/11 | fait |
| 20 | 387–396 | ~4 910 | 30/11 → 02/12 | fait |

---

## Lot 1

Fichiers : `probe/src/report.rs`, `probe/src/fft.rs`, `logic/src/compose/{score,sample,meter,mutate}.rs`,
`core/src/ids.rs`, `logic/tests/strict_smf/mod.rs`, `core/src/style.rs`, `ui/src/startup_error.rs`,
`core/tests/{damaged_files,instruments,song_json,sub_positions}.rs`, `engine/tests/analysis.rs`,
`logic/tests/composition.rs`, `probe/tests/presets.rs`, `logic/src/block.rs`, `dsp/src/lfo.rs`,
`ui/src/session_update.rs`, `app/tests/common/mod.rs`, `ui/src/test_support.rs`, `ui/src/user_data.rs`,
`dsp/src/synth/filter.rs`, `ui/src/session_generators.rs`, `dsp/src/slope.rs`, `ui/src/session_roll_length.rs`,
`engine/src/midi.rs`, `ui/src/midi_settings.rs`, `dsp/src/svf.rs`, `probe/src/kit.rs`, `dsp/src/denormal.rs`,
`app/src/window_icon.rs`, `app/build.rs`.

Sans constat : `strict_smf/mod.rs`, `damaged_files.rs`, `instruments.rs`, `presets.rs`, `block.rs`,
`svf.rs`, `denormal.rs`, `slope.rs`, `window_icon.rs`, `build.rs`.

### Bugs

1. [corrigé, lot de correction 7] **`core/src/ids.rs:31` — `slugify` peut finir par un tiret.** La doc promet « no dash at either end »,
   mais `truncate(MAX_SLUG_LEN)` coupe après coup. Exemple : 47 × `a` puis ` b` donne `aaa…a-b`
   (49 caractères), tronqué en `aaa…a-` (48). Il faut tronquer puis retirer un tiret final, ou cesser
   d'ajouter des caractères à 48.
2. [corrigé, lot de correction 1] **`ui/src/user_data.rs:96-100` — `move_aside` s'arrête au milieu sans dire où sont les fichiers.** Si
   un `fs::rename` échoue après d'autres, une partie des fichiers est déjà dans `backups/<stamp>-<why>`.
   L'erreur ne nomme pas ce dossier (et `restore` n'ajoute le chemin que pour l'échec de la copie).
   L'utilisateur voit sa bibliothèque à moitié vidée, sans savoir où est le reste.

### Règles enfreintes

**Réutilisation**

3. [corrigé, lot de correction 12] **Le calcul de `step_percent` est recopié.** `editor::step_percent` existe (`logic/src/editor.rs:64`,
   utilisé par `block.rs:182`), mais la même formule est réécrite dans `compose/mutate.rs:57` et
   `quantize.rs:67`. Une 4e version vit dans le core, `Note::derived_step_percent` (`core/src/note.rs:210`),
   avec un repli différent (0 → 4 au lieu de `max(1)`). Une règle qui doit rester la même partout :
   une seule fonction, dans `core`.
4. [corrigé, lot de correction 12] **`NOTE_NAMES` en 4 copies** : `engine/src/analysis.rs:15`, `probe/src/kit.rs:7`,
   `ui/src/note_drag.rs:52`, `ui/src/editors/values.rs:197`. À mettre dans `core`.
5. [corrigé, lot de correction 12] **La même valeur sous deux noms** : `C3_KEY` (`engine/src/midi.rs:32`) et `C3_MIDI_NOTE`
   (`logic/src/midi/import.rs:29`), toutes deux 48.0. Une constante, un nom, dans `core`.
6. [corrigé, lot de correction 9] **`compose/mutate.rs:40`** tire un indice à la main (`(rng.next_f64() * len) as usize`) alors que
   `Rng::pick` / `Rng::below` existent.
7. **Helpers de test en double.**
   - `user_data.rs:161` (`folder`) recopie `test_support::scratch_dir`, dans la même crate.
   - Le bloc `fixtures()` / `snapshot_path()` / comparaison ligne à ligne est réécrit dans 9 fichiers de
     `tests/` (`analysis.rs`, `composition.rs`, `sub_positions.rs`…).
   - Dans cette comparaison, l'`assert_eq!` sur le nombre de lignes passe avant celui des lignes : si
     une ligne est ajoutée, on ne voit pas la première différence.
8. [corrigé, lot de correction 9] **`compose/sample.rs:14` / `:26` — `take` et `pick` ne filtrent pas les poids de la même façon.**
   `take` écarte les poids non finis, `pick` non. Un poids infini donne `NaN` dans `pick`, qui renvoie
   alors le dernier indice. La même règle (« un poids utilisable ») devrait être écrite une fois.

**Découplage**

9. **`core/src/style.rs:25-71` — `Macros` n'est pas à sa place.**
   - Le module des styles porte aussi les macros d'un pattern, donc il a deux raisons de changer.
   - `Macros::of` lit le champ brut `pattern.extra`.
   - Les macros vivent dans le sac non typé `extra` et sont relues à d'autres endroits
     (`logic/src/tools/generation.rs:127`).
   - Mieux : des champs typés sur `Pattern` (ou un accesseur), et `Macros` dans un module à lui.
10. **`engine/src/midi.rs` a deux sujets.** Le routage des pistes (`Target`, `KeyMap`, `track_targets`)
    et les messages d'horloge (`ClockMessage`, `ClockEvent`, `BlockClock`) changent pour des raisons
    différentes. À séparer, par exemple en `midi_clock.rs`.
11. **`ui/src/startup_error.rs:43` utilise `crate::update::command`.** Ce constructeur de processus sans
    console n'a rien de propre à la vérification des mises à jour. Il devrait avoir son propre module.
12. **`ui/src/session_update.rs:86` lit `check.manual` directement**, un champ de `update::Check`. Un
    accesseur serait plus propre.

**Erreurs**

13. [corrigé, lot de correction 8] **`ui/src/midi_settings.rs:71` — un port mal typé est ignoré en silence.** Si `midiInput` /
    `midiOutput` n'est pas une chaîne, `.and_then(as_str)` retombe sur la valeur par défaut sans rien
    dire. Pour le même cas, `chosen_flag` (ligne 78) renvoie une erreur.
14. [corrigé, lot de correction 8] **`ui/src/session_update.rs:51` — `Err(_)` est avalé.** Le commentaire justifie : « `load_master`
    has reported the file already ». C'est donc correct seulement si l'ordre des appels au démarrage ne
    change pas, ce qui est fragile.
15. [corrigé, lot de correction 8] **`core/src/style.rs:51` — `Macros::of` corrige une valeur sans le dire.** Une macro hors de 0–100
    devient 50 sans `Issue` : un repli qui change ce que l'utilisateur a demandé, sans que ce soit
    visible.

**Chemin audio** (à confirmer au lot de `synth.rs`)

16. **`dsp/src/lfo.rs:36` — `match` à chaque échantillon.** `wave()` fait un `match` sur la forme
    d'onde, et `synth.rs:371` (`step_lfos`) l'appelle à chaque échantillon : c'est le « per-sample
    `match` » que la règle exclut. De même, `synth/filter.rs:14` calcule un `tan` par échantillon quand
    la coupure est modulée. Ce coût est peut-être assumé.

**Rust moderne / lisibilité**

17. **`probe/src/report.rs:47` et `:103` — `Option<Option<f64>>`.** Ce paramètre encode trois cas (« pas
    mesuré », « identique », « différence ») : un `enum` le dirait.
18. **`compose/score.rs:36-41` — boucle par indice et littéral répété.** On indexe en parallèle deux
    tranches sans vérifier leurs longueurs, et `1e-9` est écrit deux fois au lieu d'une constante
    nommée.
19. **`core/src/style.rs:411` — message codé en dur.** Le message dit « 100–130 used » en dur, en
    recopiant le tempo de `Style::neutral` : si celui-ci change, le message ment.
20. [corrigé, lot de correction 7] **`core/src/style.rs:216` / `:225` — deux normalisations du nom.** `part_for` fait
    `trim().to_uppercase()`, mais `melodic_variants` seulement `to_uppercase()`.
21. [corrigé, lot de correction 7] **`core/src/ids.rs:38` — défaut propre aux patterns dans une fonction générique.** `unique_id`
    remplace un candidat vide par `"pattern"`. Les chansons contournent ce défaut
    (`editor/songs.rs:245`) ; c'est à l'appelant de le choisir.

### Nettoyage

22. `compose/meter.rs:13` : `beat_count.is_multiple_of(2)` est redondant avec `beat * 2 == beat_count`.
23. `probe/src/fft.rs:24-26` : les facteurs de phase (`sin_cos`) sont recalculés pour chaque bloc
    `start`. Il suffirait de les calculer une fois par `length` (outil hors chemin audio).
24. `dsp/src/synth/filter.rs:23` : les bornes `0.0001`, `10.0` et `0.05` gagneraient à être des
    constantes nommées.
25. `engine/src/midi.rs` :
    - `BlockNote` répète `channel` et `key`, au lieu de contenir un `MidiNote` comme `NoteOut` ;
    - `KeyMap.pass` est `pub` alors que les autres champs sont privés ;
    - `drums` pourrait être un tableau fixe plutôt qu'un `Vec`.
26. `ui/src/session_generators.rs:55` : `auto_loop` clone tous les `Styles` à chaque début de boucle,
    seulement pour contourner l'emprunt.
27. [corrigé, lot de correction 8] `ui/src/midi_settings.rs` : `settings.json` est relu sur disque pour chacune des 4 valeurs.
28. `probe/src/kit.rs:97-98` : si un kit est entièrement silencieux, le résumé donne `±inf`, affiché
    `inf` dans le texte.
29. `core/tests/song_json.rs:55` : le commentaire cite `JSON.stringify` de l'app JS, qui n'est plus la
    référence.

---

## Lot 2

Fichiers : `xtask/src/audit/{duplicates,sources}.rs`, `app/src/{audio,dialog}.rs`, `ui/src/view/notice.rs`,
`ui/src/session_kit_list.rs`, `logic/src/{humanize,quantize,roll_block}.rs`, `ui/src/file_request.rs`,
`ui/src/session_output.rs`, `dsp/src/returns.rs`, `ui/src/session_record.rs`, `engine/src/engine/returns.rs`,
`engine/tests/damaged_files.rs`, `engine/src/pass/song_strips.rs`, `engine/src/controls.rs`,
`ui/src/{master,returns,settings_section}.rs`, `engine/tests/signals/mod.rs`,
`engine/src/controller/{song_loop,pattern_loop}.rs`, `ui/src/{session_color,scroll_thumb,scale}.rs`,
`engine/src/synth_preset/tags.rs`, `ui/src/session_roll_move.rs`, `ui/src/view/beat_window.rs`,
`ui/src/session_pattern_loop.rs`, `ui/src/loop_marks.rs`, `ui/src/song_view/song_loop.rs`,
`ui/src/session_labels.rs`, `dsp/src/sample.rs`, `probe/src/render.rs`, `dsp/tests/processors.rs`,
`dsp/src/synth/unison.rs`.

Sans constat : `dialog.rs`, `file_request.rs`, `scale.rs`, `scroll_thumb.rs`, `tags.rs`, `beat_window.rs`,
`controller/song_loop.rs`, `controller/pattern_loop.rs`, `song_view/song_loop.rs`.

Pas de bug trouvé dans ce lot. Le point le plus sérieux touche le chemin audio (constat 46).

### Règles enfreintes

**Réutilisation**

30. [corrigé, lot de correction 12] **Le plancher des pas par temps est écrit de deux façons.**
    - `track.steps_per_beat.max(1)` est répété 26 fois.
    - `piano_roll::steps_per_beat` (`ui/src/piano_roll.rs:122`) et `view/layout::steps_per_beat`
      (`ui/src/view/layout.rs:491`) sont deux fonctions identiques, qui bornent en plus à
      `MAX_STEPS_PER_BEAT`.
    - Selon l'endroit, une piste à 12 pas par temps (venue d'un fichier) n'a donc pas la même valeur.
    - `pattern.beat_count.max(1)` est recopié de la même façon (`quantize.rs:47`, `session_record.rs:76`,
      `session_pattern_loop.rs:77` et `:100`).
    - Mieux : des accesseurs `Track::steps_per_beat()` et `Pattern::beat_count()` dans `core`.
31. [corrigé, lot de correction 12] **Le tempo par défaut est réécrit ailleurs.** `core::song::DEFAULT_BPM` (120) existe, mais on le
    retrouve sous d'autres formes :
    - `bpm: 120.0` dans `app/src/audio.rs:106` ;
    - `FALLBACK_BPM` dans `app/src/midi_sync.rs:19` ;
    - `DEFAULT_BEAT_SECONDS = 0.5` (« 120 BPM ») dans `engine/src/engine/returns.rs:13` ;
    - `bpm: 120.0` dans `probe/src/render.rs:35`.
32. [corrigé, lot de correction 12] **La vélocité de repli 0,8 est copiée, et un NaN y sert de « manquant ».** Le même repli est écrit
    dans `logic/src/humanize.rs:32` et `logic/src/editor.rs:49` :
    `if velocity.is_finite() { velocity } else { 0.8 }`. C'est le « NaN as missing » que la règle exclut.
    Le test `core/tests/damaged_files.rs:92` montre qu'une note chargée a toujours une vélocité finie :
    le garde est donc mort, ou l'invariant n'est pas dit.
33. **Les modes et interrupteurs des réglages audio sont des `f32` magiques.**
    - `TAPE_MODE = 1.0` est défini deux fois, dans `dsp/src/returns.rs:14` et
      `engine/src/strip_settings.rs:99`.
    - `HIGHPASS = 1.0` vit dans `dsp/src/returns.rs`.
    - `filter_on`, `reverb_on`, `delay_on` et `bypass` valent 0.0 ou 1.0.
    - Le `f32` vient sans doute de la rampe d'`audio_params!`. Les constantes de mode devraient au
      moins exister une seule fois, dans `dsp` à côté de `StripSettings`, ou être un `enum` converti
      au bord.
34. [corrigé, lot de correction 12] **`logic/src/roll_block.rs:95`, `:142`, `:147` : la touche d'une note est réécrite trois fois**
    (`(transpose + n.pitch).round() as i32`), juste à côté de `note_key` (ligne 15), qui fait
    exactement ce calcul.
35. [corrigé, lot de correction 12 ; la copie de `dsp/tests/processors.rs` reste : `dsp` ne dépend pas d'`engine`] **La taille de bloc 128 a trois noms** : `engine::QUANTUM`, `BLOCK_FRAMES` dans
    `probe/src/render.rs:8` (« the engine's block size ») et `QUANTUM` dans
    `dsp/tests/processors.rs:13`. La sonde dépend d'`engine`, elle peut donc utiliser la constante.
36. **`ui/src/session_labels.rs` contient des quasi-doublons.**
    - `pasted_message` et `moved_message` ne diffèrent que par le verbe.
    - `copied_message` écrit « copied », `deleted_message` écrit « Deleted » avec une majuscule.
    - La position d'une note est formatée de deux façons : `beat_label` donne « beat 2.3 »,
      `session_pattern_loop.rs:26` (`position_text`) donne « 2.3 ».
37. **`ui/src/view/notice.rs` : la mise en page d'une notice est recalculée à trois endroits.**
    - Les fonctions concernées sont `notice_line_at` (173), `notice_button_at` (206–210) et
      `draw_notice_part` (243–251).
    - Chacune réécrit le haut des lignes (`y + 10*scale + 2*line_h`) et la position x des boutons.
    - Un test de clic recopié est une règle qui doit rester identique partout : à extraire à la 2e copie.
    - `"ESC or click: close"` est écrit deux fois (146, 227).
    - `notice_box` prend `buttons_width` et `has_buttons: bool`, qui disent la même chose, et renvoie un
      quadruplet au lieu d'un `Rect`.
38. **L'interrupteur `compBypass` est converti à la main** (`if on { 1.0 } else { 0.0 }`), dans
    `ui/src/settings_section.rs:49` et dans `ui/src/session_mcp.rs:183`.
39. **Les helpers de test sont dupliqués** (suite du constat 7).
    - `fixture()` est recopié dans `engine/tests/damaged_files.rs:24`, `snapshot_path()` dans
      `dsp/tests/processors.rs:111`.
    - Dans `check_snapshot` (`processors.rs:141`), l'assert sur la longueur passe avant la comparaison.
    - `rms` / `db` sont réécrits 5 fois, alors que `probe::measure::rms` est public :
      `engine/tests/signals/mod.rs`, `engine/tests/scenarios.rs:79`, `probe/tests/synth_audio.rs:66` et
      `:85`, `dsp/src/synth/unison.rs:192`.
    - `damaged_files.rs:117` tire un indice à la main (comme le constat 6).

**Découplage**

40. **L'app partage son état par des `static` globaux.** Ce sont :
    - `midi::NOTES` ;
    - `midi_out::{MESSAGES, OPEN, CLOCK}` ;
    - `midi_sync::{FOLLOW, FOLLOWER, EPOCH}`.

    Le fil MIDI, le callback audio (`audio.rs:114`, `:120`, `:123`) et l'UI les lisent sans qu'ils
    soient passés en paramètre. On pourrait les passer en `Arc`, déplacés dans la closure de
    `audio::build`. Aucun commentaire `audit: allow(globals)` ne les justifie, alors que `theme.rs:173`
    en a un.

    **L'audit ne les voit pas** : `xtask/src/audit/rules.rs:159` ne cherche que `static mut` et
    `thread_local`, donc un `static X: Mutex<…>` ou un atomique passe.
41. **`engine/src/controls.rs:101-108` : la clé de fichier dépend du libellé affiché.** Pour
    volume/pan/cutoff/mute, `Control::key()` (la clé dans `settings.json`) retombe sur `what()`, le
    libellé de la liste. Renommer ce libellé changerait le format du fichier. Il faut deux noms distincts.
42. [corrigé, lot de correction 2] **`engine/src/controls.rs` : le type admet des valeurs invalides.** `Control::Volume(usize)` et les
    autres variantes sont publics. `ControlMap::bind(knob, Control::Volume(40))` panique sur
    `mix.tracks[t]`, et `Mute(64)` déborde `1u64 << t`. L'invariant `t < HOST_TRACKS` est tenu par les
    appelants (`Control::all`, `from_parts`), pas par le type.
43. **Des drapeaux `bool` changent le comportement d'une fonction** (« pas de `bool` qui bascule deux
    comportements ») :
    - `set_master(…, save: bool)` et `set_returns(…, save: bool)` (`ui/src/session_output.rs:54`, `:73`) ;
    - `strip_lfo(…, silent: bool, …)` (`engine/src/strip_settings.rs:378`) ;
    - `Editor::update_note(…, coalesce: bool)` (`logic/src/editor/notes.rs:114`).

    De plus, `session_output.rs:79` écrit directement le champ `render.returns` d'une autre structure.
44. **`ui/src/session_pattern_loop.rs` : la boucle a deux représentations.**
    - `transport.pattern_loop` est un `Option<(usize, u32, u32)>`, alors que `engine::PatternLoop` est
      ce même triplet (motif, début, fin) typé.
    - `spb.map_or(4, …)` (ligne 72) code en dur un défaut de 4 pas par temps.

**Erreurs**

45. [corrigé, lot de correction 8 ; la remarque sur `Editor::update_note` va au constat 100, lot 13 : tous ses appelants vérifient déjà le type] **`settings.json` est relu et ses erreurs sont avalées** (suite des constats 14 et 27).
    - `ui/src/session_output.rs:46` et `ui/src/session_color.rs:21` font
      `if let Ok(Some(..)) = store::load_setting(..)`.
    - Ils s'appuient sur le fait que `load_master` a déjà signalé l'erreur, ce qui dépend de l'ordre au
      démarrage.
    - Le fichier est lu au moins 3 fois au démarrage.
    - Lire le fichier une seule fois et passer l'objet à chaque section réglerait les deux problèmes.

    Dans le même esprit, `Editor::update_note` « ignores values of the wrong type » sans le dire
    (`logic/src/editor/notes.rs:111`).

**Chemin audio**

46. **`dsp/src/synth/unison.rs:99` : `match` sur la forme d'onde à chaque échantillon. Confirmé.**
    - `unison_oscillator` est appelée une fois par échantillon et par oscillateur, soit 3 fois
      (`synth/sources.rs:133`), et chaque appel fait le `match wave`.
    - La doc dit « the wave is chosen once, and each choice runs its own tight loop ». La boucle serrée
      porte sur les couches, pas sur les échantillons.
    - C'est la même famille que le constat 16, qui sera vérifié au lot de `synth.rs`.
47. **`app/src/audio.rs:130-139` : `match frame` à chaque trame dans le callback cpal**, pour choisir
    mono ou stéréo. `left[i]` et `right[i]` sont indexés au lieu d'être zippés. Le nombre de canaux ne
    change pas pendant le flux : on peut choisir le cas une fois, puis faire une boucle par cas.
48. **`dsp/src/sample.rs:57` (`read`) : à confirmer avec l'appelant.** L'interpolation cubique appelle
    4 fois par échantillon la closure `at`, chaque fois avec un `get` borné et deux conversions. Ce coût
    est peut-être nécessaire aux bords, mais l'intérieur du sample pourrait passer par une tranche de 4.

**Rust moderne / lisibilité**

49. **Noms et types à préciser.**
    - `Session::recording()` (`session_record.rs:13`) est un `bool` : `is_recording()`.
    - `KitList.scroll` est un `(usize, usize)` (`session_kit_list.rs:13`) : une petite struct nommée.
    - `draw_notice_choice` prend un `focus: usize` pour deux boutons.
50. **`engine/src/pass/song_strips.rs:72` : `let is_silent = is_silent(…)` masque la fonction importée**
    dans le bras du `match`. Le code est correct, mais trompeur.
51. **Des champs sont `pub` par habitude** : `SampleBuffer` (`dsp/src/sample.rs`), `RollZone` et
    `RollBlock` (`logic/src/roll_block.rs`), `Section` (`ui/src/settings_section.rs`). Il manque aussi
    `#[must_use]` sur `SampleBuffer::{mono, frames, is_stereo}`.
52. [corrigé, lot de correction 2] **`ui/src/master.rs:30` et `ui/src/returns.rs:39` : un `panic!` d'invariant n'est pas marqué.**
    - Le `panic!` porte sur une clé inconnue, et il n'est pas marqué comme invariant.
    - La liste `KEYS` et le `match` de `field` sont tenus d'accord à la main. `returns.rs` a un test qui
      vérifie chaque clé, `master.rs` non.
    - (Les clés reçues par MCP sont validées avant : `session_mcp.rs:186`, `session_mcp_tools.rs:239`.)

### Nettoyage

53. `xtask/src/audit/duplicates.rs:39` :
    - Le message donne la ligne du premier endroit trouvé, sans nommer son fichier : pour « a.rs + b.rs »,
      on ne sait pas dans lequel chercher.
    - `sources.rs:45` et `:58` font un `unwrap_or_default()` sur un nom de fichier non UTF-8 : le fichier
      est sauté sans le dire.
54. [corrigé, lot de correction 8] `ui/src/session_color.rs:18` : `load_color_scheme` décide aussi où les réglages seront enregistrés
    (`saving.settings_file`). C'est un second rôle, caché dans une fonction de chargement.
55. [corrigé, lot de correction 12] `ui/src/session_kit_list.rs:89` : la combinaison `as isize` / `as usize` serait plus claire avec
    `saturating_add_signed`.
    - Dans `view/beat_window.rs`, la formule de page (`beat / shown * shown`) est écrite 3 fois.
56. `probe/src/render.rs:58` : la numérotation `1 + u64::from(start_frame > 0)` mérite une constante ou
    une phrase. `ui/src/loop_marks.rs:19` et `:35` : la doc parle d'`ends`, alors que le paramètre est
    `(from, to)`.

---

## Lot 3

Fichiers : `probe/tests/synth_audio.rs`, `engine/src/metronome.rs`, `ui/src/session_roll_zone_move.rs`,
`ui/src/control.rs`, `core/src/{tags,lfo,effect_types,scales,drum_taxonomy}.rs`, `logic/src/tools/{answers,arguments}.rs`,
`engine/tests/{synth_editor,json_idempotence}.rs`, `engine/src/controller/host.rs`, `core/src/automation/file.rs`,
`ui/src/{session_selection,session_tempo,session_history,session_types,session_new_demos,session_roll_menu}.rs`,
`ui/src/assign_tests.rs`, `app/tests/mcp_bridge.rs`, `dsp/src/strip/lines.rs`, `logic/src/new_demos.rs`,
`app/src/input.rs`, `engine/src/engine/{clock_out,host}.rs`, `ui/src/single_instance.rs`, `xtask/src/main.rs`,
`ui/src/ui/keys.rs`, `core/src/json/write.rs`.

Sans constat : `metronome.rs`, `tags.rs`, `effect_types.rs`, `controller/host.rs`, `engine/host.rs`, `clock_out.rs`,
`mcp_bridge.rs`, `new_demos.rs`, `input.rs`, `xtask/src/main.rs`.

Vérifié sans suite : `DelayLine::read` (`strip/lines.rs:80`) ne peut pas lire hors du tampon (`wrap` ramène
`period` à 0) ; la position MIDI (`clock_out.rs:57`) est bien gardée sur 14 bits (`midi.rs:297`).

### Bugs

57. [corrigé, lot de correction 6] **`ui/src/session_roll_menu.rs:72-131` — un accord ou une suite d'accords n'est pas une seule étape
    d'annulation.**
    - `roll_chord` appelle `editor.add_note` pour chaque note, et chaque appel enregistre sa propre étape
      (`edit_track(…, None, …)`, `logic/src/editor.rs:207`).
    - `roll_sequence_from` fait un `clean_track`, puis un `add_note` par note.
    - Résultat : après « Add maj chord », Ctrl+Z n'enlève qu'une note ; une suite de 16 notes demande
      17 annulations. La règle veut qu'une commande soit appliquée en une seule étape.
    - Une méthode de l'`Editor` qui ajoute plusieurs notes en une édition réglerait ce bug et le constat 70.
58. [corrigé, lot de correction 9] **`core/src/drum_taxonomy.rs:79-106` — des instruments mélodiques sont pris pour des batteries.**
    - `instrument_family` range dans `Perc` tout nom qu'elle ne reconnaît pas, et `Perc.is_drum()` est vrai.
    - Le catalogue (`core/data/instruments.json`) marque pourtant `drum: false` STRINGS, BRASS, GUITAR,
      SAX, ENSEMBLE, PIPE, REED, LONGBRASS, SHORTBRASS, MELO, ETHNIC, CROMAPERC.
    - En mode auto, une piste STRINGS reçoit donc une ligne de batterie (`generate/auto_mode.rs:40`, `:236`,
      `:91`), et `compose/learn.rs:75` apprend des lignes de batterie sur elle.
    - Deux sources disent « c'est une batterie » : le drapeau `drum` du catalogue et `instrument_family`.
      Il en faut une seule.
59. [corrigé, lot de correction 10] **`ui/src/session_selection.rs:91-107` — l'ancre de la zone ne suit pas les pistes.**
    - `follow_tracks` déplace le curseur, la note choisie, la zone du piano roll, le focus et la note
      détachée, mais pas `zone_anchor`. Après un réordonnancement des pistes, Shift+flèche fait grandir la
      zone depuis le coin d'une autre piste.
    - `clamp` (ligne 76) ne la retire pas non plus : une ancre au-delà des pistes donne une zone vide
      (`Zone::between` rend `None`), et Shift+flèche ne sélectionne rien tant que l'ancre n'est pas remise.
60. [corrigé, lot de correction 1] **`ui/src/session_new_demos.rs:78-95` — un réglage `demos` abîmé fait revenir les démos supprimées.**
    - Si `demos.patterns` n'est pas une liste, l'erreur est signalée, puis la liste est traitée comme vide.
    - Toutes les démos absentes de la bibliothèque sont alors ajoutées, y compris celles que l'utilisateur
      a supprimées, et le réglage est réécrit avec tous les ids.
    - Le module promet « one they deleted stays deleted », et la règle « Files » interdit de remplacer une
      valeur illisible puis d'enregistrer par-dessus. Plus sûr : en cas d'erreur, enregistrer sans rien
      ajouter, comme au premier démarrage.
    - Ligne 76 : encore un `let Ok(..) else { return }` qui compte sur `load_master` (constats 14 et 45).
61. [corrigé, lot de correction 10] **`ui/src/control.rs:337-341` — `Format::value` coupe le texte à 8 caractères, au lieu de l'arrondir.**
    - 12345.678 en `Plain` s'affiche « 12345.67 » (au lieu de 12345.68).
    - Un entier de 9 chiffres perd son dernier chiffre : 123456789 s'affiche « 12345678 », dix fois moins.
    - Les tables de test enregistrent ce comportement (« +0.33333 st », « +12345.6 st »).
    - La règle « fitted to it » demande d'ajuster la valeur, pas de la tronquer. Le défaut ne se voit que
      si une plage dépasse 8 caractères.

### Règles enfreintes

**Réutilisation**

62. [corrigé, lot de correction 12] **`core/src/lfo.rs:50` recopie `dsp/src/lfo.rs:36` sous un autre nom.**
    - `waveform` (core) et `wave` (dsp) calculent les mêmes cinq formes, avec le même quart de cycle de
      retard. `WAVE_TYPES` et `WAVE_NAMES` sont la même liste.
    - La règle admet une copie dans `core` et une dans `dsp`, mais « under the same name ».
    - En plus, la version de `core` choisit la forme par un code `f64` (`wave < 0.5`, `< 1.5`…) : le
      « magic integer » que la règle exclut. `dsp` a l'`enum Wave`.
63. [corrigé, lot de correction 7] **Le nom d'une piste est normalisé de quatre façons.**
    - `trim().to_uppercase()` est écrit environ 10 fois : `logic/src/tools.rs:191`, `:325`, `:367`,
      `midi/import.rs:50`, `midi/export.rs:72` et `:91`, `compose/learn.rs:81`, `editor/songs.rs:80`,
      `core/src/style.rs:216`, `engine/src/midi.rs:79`.
    - `same_name` (`logic/src/tools/arguments.rs:58`) fait la même chose, dans `logic`.
    - Les variantes : `instrument_family` met en majuscules sans `trim` ; `pan_from_track_name` compare
      exactement, en tenant compte de la casse ; `generate/auto.rs:398` fait un `eq_ignore_ascii_case`
      sans `trim`.
    - Ainsi « KICK » suivi d'une espace a la famille Kick mais un pan de 0. Une seule fonction, dans
      `core` (suite du constat 20).
64. [corrigé, lot de correction 12] **`ui/src/session_roll_menu.rs:50`, `:93`, `:123` : la rangée du piano roll est recalculée trois fois.**
    La formule est `(MIDDLE_C + transpose + pitch - MIDI_MIN).round() as i32`, l'inverse de `roll_pitch`.
    Même famille que le constat 34.
65. [corrigé, lot de correction 10] **`ui/src/control.rs:44-96` : quatre constructeurs identiques.** `knob`, `slider`, `fader` et `stepper`
    ne diffèrent que par `style`. Un `const fn new(style, …)` suffirait, avec les quatre en une ligne.
    - Lignes 161 et 210 : la règle d'arrondi au pas est écrite deux fois, et différemment. `clamp_step`
      arrondit depuis 0 (molette, glissé fin), `slider_at` depuis `min`. Pour `Q` (min 0.707, pas 0.01),
      un clic donne 0.717 et un glissé fin 0.72 : le même contrôle a deux grilles.
66. [corrigé, lot de correction 12] **`logic/src/tools/answers.rs`.**
    - `note_json` (ligne 30) recalcule `beat * steps_per_beat + step` au lieu d'appeler
      `core::steps::absolute_step`, déjà utilisé par `session_roll_zone_move.rs:35` et `note_positions.rs:40`.
    - `song_json` (lignes 66-74) reconstruit l'objet d'un clip que `clip_json` (ligne 87) construit déjà,
      plus `patternName`.
67. **`ui/src/ui/keys.rs` : deux tables tenues d'accord à la main.**
    - F1–F7 (lignes 74-80) répètent `view_command` (ligne 120), qui sert à Ctrl+chiffre.
    - `shift_hint` (lignes 7-19) recopie la liste des lettres avec Shift de `plain_shortcut` (95-106). Une
      commande ajoutée sans son indice (ou l'inverse) passe inaperçue.
    - Le commentaire « Solo and mute… » (ligne 102) est au-dessus de `GenerateBass`, pas de `Solo`.
68. [corrigé, lot de correction 12] **`dsp/src/strip/lines.rs:33-36`, `:59-62`, `:95-98` : l'avance circulaire de l'indice est écrite trois
    fois** (`Comb`, `Allpass`, `DelayLine`). C'est la 3e copie. De plus, `d1` / `d2` ne disent pas ce qu'ils
    sont (amortissement), et le 0.5 de l'allpass de Freeverb n'est pas une constante nommée.
69. **Helpers de test** (suite des constats 7 et 39).
    - `asset()` est réécrit dans `engine/tests/json_idempotence.rs:17` et `ui/src/assign_tests.rs:25`,
      et `factory_presets` dans `probe/tests/synth_audio.rs:125`.
    - Un dossier temporaire est fait à la main (`temp_dir` + numéro de processus) au lieu de
      `scratch_dir` : `assign_tests.rs:81`, `single_instance.rs:114`.
    - `synth_editor.rs` réécrit `fixtures` / `snapshot_path`, et vérifie le nombre de lignes avant les
      lignes (ligne 102).
    - `json_idempotence.rs:23` (`kits_text`) recopie le format de `store::save_kits` (indentation 2 et
      `"\n"`). Ce format devrait vivre dans `engine` (un `kits_to_text`), pour que l'app et le test le
      partagent.
    - `synth_audio.rs` : `.iter().map(|&s| f64::from(s)).collect()` est écrit 9 fois, alors que la closure
      `to_f64` existe ligne 407.

**Découplage**

70. [corrigé, lot de correction 6] **`ui/src/session_roll_menu.rs:72-101` : la construction d'un accord est dans l'UI.** Elle écarte les
    hauteurs déjà là et ajoute la fondamentale plus les intervalles. C'est de la logique sans fenêtre, qui
    va dans `logic` (par exemple un `Editor::add_chord`). Voir le constat 57.
71. **`core/src/scales.rs:44-75` : `ScaleList` tient deux `Vec` publics parallèles**, `names` et `steps`,
    accordés à la main (`steps[i]`, ligne 66, en dépend). `Scales` et `ScaleList` portent aussi la même
    donnée sous deux formes. Un `Vec` de `(nom, Option<degrés>)` suffirait.
72. **`ui/src/session_history.rs`.**
    - `check_audio` (ligne 97) n'a rien à faire dans le module « undo steps and saving ».
    - Ligne 78 : `self.saving.failed = true` écrit directement un champ de `Saving`.
    - `single_instance.rs:71` et `:89` passent aussi par `crate::update::command` (constat 11).

**Erreurs**

73. [corrigé, lot de correction 8] **`core/src/scales.rs:57` : un `scales.json` qui n'est pas un objet se lit comme « aucune gamme », sans
    `Issue`** (`value.as_object().into_iter()`). Toutes les pistes retombent alors en majeur sans que rien
    ne soit signalé.
74. [corrigé, lot de correction 8 : signalé au chargement ; le LFO typé reste au lot 13] **`core/src/lfo.rs:16-42` : le LFO d'une piste reste un `Object` non typé, relu à chaque tick.**
    - Une valeur non numérique prend sa valeur par défaut sans `Issue` (`lenient`).
    - Un nom de forme inconnu (« sinus ») passe par `lenient(Some(other), 0.0)` et devient une sinusoïde,
      sans rien dire.
    - Règle : une valeur illisible prend son défaut, et l'`Issue` est montrée au chargement.

**Rust moderne / lisibilité**

75. **Des `bool` à la place d'un `enum`.**
    - `Spec::nudge(value, up, fine, coarse)` (`control.rs:187`) prend trois `bool`, et la combinaison
      `fine && coarse` n'est pas définie (fine l'emporte).
    - `Spec::drag(…, fine)`.
    - `OverlayKey::Edge(bool)` pour Home ou End (`session_types.rs:63`).
    - `keys::shortcut(code, shift, control)`, qui pourrait prendre `Modifiers`.
76. **Des tuples à la place de structs nommées.**
    - `SongSettings` est un alias de trois `Option` (`tools/arguments.rs:78`).
    - `Selection.selected: Option<(usize, usize)>` et `detached: Option<(usize, Note)>`.
    - `RollZoneMove.anchor`, `press` et `delta` (`session_roll_zone_move.rs:21-26`).
    - Même famille que le constat 49.
77. **`ui/src/control.rs:297-301` (`LoopLength`) mélange `div_euclid` et `%`.** Pour v < 1, on obtient
    « 0.0 ». Il faut `rem_euclid`, ou refuser la valeur.
78. [corrigé, lot de correction 12] **`ui/src/session_roll_zone_move.rs:35` mélange les deux pas par temps** (suite du constat 30), dans la
    même expression : `steps_per_beat(track)` (la version bornée du piano roll) et
    `step_units(track.steps_per_beat)` (la valeur brute).

### Nettoyage

79. **Des références à l'app JS restent dans les docs.**
    - `control.rs:6-8`, `:104`, `:110-111`, `:185` : `OrKnob`, `OrSlider.handleKeydown`, `scale: 'log'`,
      « a plain range input ». La doc du module (« Three additions ») se situe par rapport au JS.
    - `drum_taxonomy.rs:45` : `TRACK_KINDS + PAN_MAP`.
    - `engine/tests/synth_editor.rs:2` : la fixture `generated_sounds.json` vient de la version web. C'est
      une fixture existante, mais la règle n'en veut plus.
80. **`ui/src/control.rs` : environ 650 lignes de tables de test** dans le fichier du code. Elles devraient
    aller dans `control/tests.rs`, avec les tables dans un `data.rs`.
81. **Docs inexactes.**
    - `synth_editor.rs:29-31` parle de « Frequency, depth and sync… two that do nothing » pour trois paires
      (fréquence, sync), dont une seule ne fait rien.
    - `tools/answers.rs:51` parle de « Pattern `p` », mais le paramètre est `index`. `count`, `strings`,
      `object` et `instruments` n'ont pas de doc.
82. **`ui/src/session_tempo.rs`.**
    - `taps.remove(0)` sur un `Vec` : un `VecDeque` conviendrait mieux.
    - Il y a deux blocs `impl Session` dans le même fichier.
    - La doc de `set_tempo` (« That tempo at `bpm` ») est obscure.
83. **Petites redondances.**
    - `core/src/lfo.rs:38-39` : `contains` puis `position`, la même recherche faite deux fois.
    - `automation/file.rs:91` : `to_number()` est appelé deux fois.
    - `json/write.rs:74` : un `format!` alloue dans un `push_str`, alors que `write!` suffit.
    - `write_container` prend `open` / `close` en `u8`, puis les convertit en `char`.
    - `tools/arguments.rs:69` construit un `Track::default()` entier pour tester le type de chaque champ.
    - `probe/tests/synth_audio.rs:577` (`preset_of`) relit et reparse `synth_presets.json` à chaque appel.
84. **`ui/src/single_instance.rs:105` :** sous Linux, la notice recopie toute la question, sur plusieurs
    lignes, dans la ligne d'état.

---

## Lot 4

Fichiers 104–134 (~5 000 lignes, tous du 25/11) : `ui/src/session_scenarios/midi_sync.rs`, `ui/src/spectrum.rs`,
`dsp/src/strip/stages.rs`, `ui/src/session_roll_bar.rs`, `core/src/num.rs`, `logic/src/tools/songs.rs`,
`ui/src/menu/tests.rs`, `core/tests/library.rs`, `ui/src/song_view/{ruler,zoom}.rs`, `ui/src/session_loop_export.rs`,
`ui/src/session_saving.rs`, `logic/src/tools/generation.rs`, `core/src/rng.rs`, `engine/src/controller/audio.rs`,
`engine/tests/host_sync.rs`, `ui/src/session_song_zoom.rs`, `logic/tests/user_flow.rs`, `ui/src/pattern_ruler.rs`,
`logic/src/editor/patterns.rs`, `ui/src/session_grid_bar.rs`, `core/tests/flat_notes.rs`,
`ui/src/session_demo_browser.rs`, `core/tests/gen_sliders.rs`, `engine/src/controller/link.rs`,
`ui/src/session_library_file.rs`, `core/src/arp.rs`, `engine/src/kit_folders.rs`, `probe/src/plot.rs`,
`logic/src/demo_catalog.rs`, `engine/src/clock_in.rs`.

Sans constat : `session_scenarios/midi_sync.rs`, `session_roll_bar.rs`, `menu/tests.rs`, `session_saving.rs`,
`core/src/rng.rs`, `host_sync.rs`, `session_song_zoom.rs`, `user_flow.rs`, `session_grid_bar.rs`,
`session_demo_browser.rs`, `controller/link.rs` (le seqlock de `Published` est correct : écriture
impaire / `fence(Release)` / écriture paire `Release`, lecture `Acquire` / `fence(Acquire)` / relecture).

### Bugs

85. [corrigé, lot de correction 3] **`dsp/src/strip/stages.rs:101-102` — un retard de moins d'une trame lit l'échantillon le plus ancien
    de la ligne.**
    - `DelayLine::read` part de `index`, la case qu'on va écrire : `read(0.0)` rend `buf[index]`, écrit il
      y a toute la longueur de la ligne (plus de 2 s). Entre 0 et 1 trame, il mélange l'échantillon
      précédent avec ce plus ancien.
    - `delay_time_l` / `delay_time_r` vont de 0 à 2 s (`strip.rs:109`) : un temps à 0 donne un écho de
      la longueur du tampon au lieu de rien. Le wow (jusqu'à 5 ms) fait passer sous 0 tout temps plus
      court que lui.
    - La pré-délai du reverb évite le piège (`read(v.predelay_frames + 1.0)`, ligne 51) ; le delay non.
      Il faut borner la lecture à 1 trame au moins, dans `read` ou à l'appel.
86. [corrigé, lot de correction 9] **`randomizeTrack` remplace les notes d'une piste verrouillée (`composeLock`).**
    - `regenerate_track` refuse une piste verrouillée (`tools/generation.rs:140`, `session_generate.rs:174`),
      et toute la génération automatique la saute (`generate/auto.rs`, `auto_mode.rs`).
    - `randomize_track` ne regarde pas le verrou : ni l'outil (`tools/generation.rs:151`), ni la session
      (`session_generate.rs:193`), ni `Editor::randomize_track` (`editor/generation.rs:236`).
    - Le refus est aussi écrit deux fois, chez les deux appelants, au lieu d'être dans l'`Editor`
      (« The UI calls it; it does not re-implement it »). Dans l'`Editor`, il couvrirait les deux outils.

### Règles enfreintes

**Réutilisation**

87. [corrigé, lot de correction 7] **Le nom montré d'un pattern est écrit de trois façons, en six endroits.**
    - « Le nom, sinon l'id » : `session_loop_export.rs:71`, `session_song_mouse.rs:236`, `song_view.rs:85`,
      `tools/arguments.rs:129`, `demo_catalog.rs:96`.
    - « Le nom, sinon rien » : `editor::pattern_name` (`logic/src/editor.rs:68`), utilisé dans les
      descriptions d'undo (« Remove pattern "" » pour un pattern sans nom).
    - « Le nom, sinon "Pattern" » : `duplicate_pattern` (`editor/patterns.rs:41`), d'où « Pattern copy ».
    - Une seule méthode dans `core` (`Pattern::name_or_id`, par exemple).
88. [corrigé, lot de correction 10] **`ui/src/pattern_ruler.rs:49` (`step_tick`) recopie `core::steps::step_to_tick`, en arrondissant
    autrement.** `step_tick` tronque (`step * TICK / spb`), `step_to_tick` arrondit. Pour 5 ou 7 pas par
    temps (96 n'est pas divisible), les points de la règle tombent un tick avant les notes qu'ils
    marquent.
89. [corrigé, lot de correction 12] **La plage de tempo est écrite en dur dans deux messages, sous deux formes.**
    - `tools/songs.rs:56` : « bpm 500 asked, 300 used (20 to 300) ».
    - `tools.rs:388` : « 128.4 asked, 128 used (whole, 20 to 300) ».
    - `MIN_BPM` et `MAX_BPM` existent (`core/src/song.rs:19`). Même famille que le constat 19.
90. [corrigé, lot de correction 9] **Les générateurs reçoivent `&mut dyn FnMut() -> f64` au lieu de `&mut Rng`.**
    - `Editor::{toggle_drums, toggle_melodic, regenerate_track, randomize_track, generate_pattern,
      regenerate_pattern, set_pattern_macro}` (`editor/generation.rs`).
    - Chaque appelant refait `let rng = &mut *self.rng; &mut || rng.next_f64()` : six fois dans
      `tools/generation.rs`, neuf dans `session_generate.rs` (dix signatures en `dyn` dans `editor/generation.rs`).
    - `dyn` hors d'un ensemble ouvert de types va contre « Modern Rust », et les générateurs n'ont plus
      que `next_f64` : c'est ce qui les pousse à tirer un indice à la main (constat 6) au lieu de
      `below`, `pick` ou `chance`.
91. [corrigé, lot de correction 12] **Petites copies.**
    - `ui/src/spectrum.rs:56` : la FFT radix 2 recopie `probe/src/fft.rs:6` (`transform`). Deux copies
      seulement, mais le même algorithme : `engine`, dont dépendent `ui` et `probe`, pourrait la porter.
    - `engine/src/clock_in.rs:86` : `(raw * 10.0).round() / 10.0` est `num::round_to(raw, 1)`.
    - « Un numéro tous les 1, 2, 4, 8… tant qu'il ne tient pas » est écrit dans `song_view/zoom.rs:95`
      (`label_step`) et `pattern_ruler.rs:102-106`, avec la même marge `4 * s`.
    - `tools/songs.rs:75-76` et `:123-124` : l'id du pattern tiré d'un `patternName` optionnel, deux fois.

**Chemin audio**

92. **`dsp/src/strip/stages.rs` : des décisions fixes pour le bloc sont prises à chaque échantillon.**
    - `svf::output(…, f.mode)` fait un `match` sur le mode du filtre, quatre fois par échantillon
      (`filter_stage`, lignes 15-20). La règle cite ce cas exact : « match on the waveform, filter mode
      or interpolation once ».
    - `shape` fait un `match` sur `Saturation` à chaque appel : dans `saturate` (deux fois par
      échantillon) et pour le retour du delay (lignes 107-108, toujours `Tanh`).
    - Des `if` sur des réglages du bloc : `f.on`, `f.stage_2`, `d.on`, `d.mono_in`, `d.ping_pong`,
      `d.wow_frames`, `v.predelay_frames`, `v.dispersion`, `v.gate_frames`.
    - Des nombres sans nom : `0.0075` (gain d'entrée du reverb), `1.5` / `0.5` / `1.0` (saturation du
      retour), `±2.0` (borne de sortie).
    - Les rendus seraient à mesurer en release avant de changer quoi que ce soit (la prédiction de
      branchement absorbe une partie de ces `if`).
93. **`engine/src/controller/audio.rs:109-112` : l'anneau du scope avance d'un `%` par échantillon.**
    Deux `copy_from_slice` par bloc (jusqu'à la fin de l'anneau, puis depuis le début) feraient le même
    travail.

**Découplage**

94. **`engine/src/kit_folders.rs:26` : `impl KitSample { fn from_file }` vit hors de `kit.rs`**, le module
    du type (« `impl` in the module of the type »).

**Erreurs**

95. [corrigé, lot de correction 8 ; la direction en `enum` reste au lot 13] **`core/src/arp.rs` : ce que l'arpège ne sait pas lire est ignoré sans `Issue`.**
    - Une direction inconnue (`"direction": "sideways"`) devient `up` (ligne 64).
    - Un mot-clé inconnu sans chiffre (`"upward"`) n'est pas un arpège (ligne 34).
    - Un `octaves` non numérique devient 1 (ligne 41).
    - `problem` (ligne 73) ne signale que les intervalles : ces trois cas passent au chargement sans
      rien dire.
    - La direction est aussi une `String` comparée à des littéraux : une `enum` (« a choice is an
      `enum` »), lue une fois.
96. [corrigé, lot de correction 8] **`logic/src/editor/patterns.rs:123` : `set_pattern_beat_count` prend un `f64` et retombe sur 4 en
    silence.**
    - Hors de 1–64, la longueur devient 4 (pas 64) sans message. Aujourd'hui, les trois appelants
      valident ou bornent avant (`tools.rs:396`, `tools/edits.rs:28`, `session_edit.rs:444`) : la branche
      ne sert à rien, mais elle reste un piège pour le prochain.
    - Un nombre de temps est un entier : le paramètre devrait être un `i32` (ou `u32`), et un hors plage
      refusé.

**Nommage**

97. **`ui/src/session_library_file.rs` ne contient que des tests** (`#[cfg(test)]`, `session.rs:131`),
    mais son nom ne le dit pas. La règle : `foo/tests.rs`, un nom en `_tests`, ou le dossier `tests/`.
98. **`core/tests/gen_sliders.rs`.**
    - `gen` est une abréviation.
    - Les tests passent par les anciennes clés (`prob_pitch`, `prob_fill`…), lues seulement, au lieu des
      clés écrites (`autoPitchChance`…). La lecture des alias est déjà testée dans `track.rs:617`.
    - « Pitch Rng » dans un message d'assertion.

### Nettoyage

99. **`ui/src/song_view/ruler.rs`.**
    - Ligne 38 : « le nombre le plus large » est `"999.4"`. Au-delà de 999 mesures, les numéros sont
      plus larges que la place prévue.
    - `m % 4` (lignes 68 et 114) : une constante nommée pour la mesure marquée.
    - Ligne 102 : `8 * s` est la hauteur du texte, sans nom.
100. **Valeurs de retour de l'`Editor` qui ne disent pas la même chose.** `set_bpm` et `set_kit` rendent
     « whether it changed ». `rename_pattern`, `set_pattern_beat_count`, `set_pattern_tags` et
     `set_pattern_description` rendent `edit(…).is_some()`, c'est-à-dire « le pattern existe » : `true`
     pour un renommage vide qui ne change rien.
101. **`core/src/num.rs`** : `round_to`, `round2`, `wrap` et `text` n'ont pas `#[must_use]`, alors que
     les fonctions voisines l'ont.
102. **`core/src/arp.rs:113`** : `note_count` borne à 16 par un littéral ; une constante nommée, comme
     `MAX_OCTAVES`.
103. **`probe/src/plot.rs`.**
     - `*svg += &format!(…)` alloue à chaque élément : `write!` suffit (constat 83).
     - Les étiquettes « -80 » (lignes 82 et 107) recopient `RANGE_DB`.
104. **Suites de constats déjà relevés.**
     - `tools/generation.rs:15` : `generation_styles` clone tous les `Styles` à chaque outil (constat 26).
     - `list_scales` (`tools/generation.rs:37`) dépend des deux `Vec` parallèles de `ScaleList`
       (constat 71).
     - `core/tests/library.rs` et `flat_notes.rs` réécrivent `fixtures()` (constat 7), et documentent
       `song.json` comme « la bibliothèque de démo de la version web » (constat 79).
     - `controller/audio.rs:71` et `link.rs:33` : le lien de doc `[Controller::update]` ne résout pas
       (le type n'est pas importé dans ces modules).

---

## Lot 5

Fichiers 135–157 (~5 200 lignes, tous du 25/11) : `ui/src/session_note_tool.rs`, `ui/src/mcp.rs`,
`logic/src/lib.rs`, `xtask/src/audit/rules.rs`, `ui/src/store_files.rs`, `logic/tests/compose.rs`,
`ui/src/session_song_loop.rs`, `dsp/src/master_bus.rs`, `ui/src/session_controls.rs`, `ui/src/action_log.rs`,
`engine/tests/pattern_renders.rs`, `ui/src/session_zoom.rs`, `ui/src/piano_roll/draw.rs`, `core/src/pattern.rs`,
`engine/src/analysis.rs`, `ui/src/session_project_files.rs`, `core/src/record.rs`,
`engine/tests/automation_renders.rs`, `engine/src/offline.rs`, `ui/src/menu/draw.rs`,
`ui/src/session_mcp_tools.rs`, `ui/src/menu_action.rs`, `logic/src/editor.rs`.

Sans constat : `logic/src/lib.rs`, `logic/tests/compose.rs` (hors constat 90), `pattern_renders.rs`,
`automation_renders.rs` (la liste de cibles du premier test omet `solo` à dessein : une piste solo d'un
instrument absent fait taire les autres, comme le dit `core/src/automation.rs:330`), `core/src/record.rs`.

### Bugs

105. [corrigé, lot de correction 8] **`ui/src/session_project_files.rs:135-158` — les `Issue` d'un projet ouvert sont perdues.**
     - `read_project_file` ne regarde que `record.report.dropped_clips`. `record.report.issues` (une
       vélocité hors plage, un `beatCount` illisible, un `selectedPattern` faux…) est jeté : la valeur
       prend son défaut sans que personne le sache.
     - C'est le cas exact de « Errors » : « a value that cannot be read takes its default and the issue
       is shown ». Le chargement de la bibliothèque au démarrage les montre ; Ouvrir, Importer et l'outil
       MCP `openProject` (`session_mcp.rs:415`) non.
     - Les clips perdus vont dans `self.status`, la liste du démarrage, alors qu'il s'agit d'une action
       (« an action: `Session::message` »). Pour `openProject`, le client MCP n'en sait rien non plus.
106. [corrigé, lot de correction 2] **`ui/src/mcp.rs:94-104` — un lot JSON-RPC reste sans réponse.**
     - Le serveur annonce `2025-03-26`, une version du protocole où le client peut envoyer un tableau de
       requêtes. `message.get("id")` sur un tableau rend `None` (`Value::get` ne lit que les objets) :
       le lot est pris pour une notification, rien ne répond, le client attend.
     - Il faut soit répondre au lot, soit au moins `InvalidRequest`, soit ne plus annoncer cette version.
107. [corrigé, lot de correction 3] **`normalizeKit` porte les échantillons à 0 dB, pas à −3 dB.**
     - `KitSet::normalize` (`ui/src/kits.rs:147`) appelle `analysis::normalized` (`engine/src/analysis.rs:204`),
       « scaled to a 0 dB peak ».
     - Le contrat d'un échantillon de kit est « peak at −3 dB » (AGENTS.md, « Kits and samples »), et
       `ordrumbox-probe fix` vise `DEFAULT_PEAK_DB = -3.0` (`probe/src/fix.rs:12`). L'outil MCP écrit donc
       sur disque des échantillons hors contrat, 3 dB plus forts que les autres.
     - Le gain est aussi tiré de `peak_db` arrondi à 3 décimales : le pic n'est pas exactement celui visé
       (le test le dit, ligne 241). Une seule cible, dans `engine`, pour les deux.

### Règles enfreintes

**Réutilisation**

108. [corrigé, lot de correction 12] **La plage du piano roll est écrite deux fois.** `MIDI_MIN` (12) et `MIDDLE_C` (60) existent dans
     `logic/src/editor.rs:20-22` (privés, avec `MIDI_MAX` 108) et dans `ui/src/note_drag.rs:6-7` (publics) ;
     `TOTAL_KEYS = 97` (`piano_roll.rs:43`) est `MIDI_MAX - MIDI_MIN + 1` écrit en dur. À rapprocher du
     constat 5 (`C3_KEY` / `C3_MIDI_NOTE`) : ces repères MIDI ont leur place dans `core`.
109. [corrigé, lot de correction 12] **`logic/src/editor.rs:16` : `DEFAULT_BEAT_COUNT = 4` recopie `Pattern::default().beat_count`**
     (`core/src/pattern.rs:39`). Le commentaire cite `PATTERN_DEFAULTS`, un nom de l'app JS (constat 79).
110. **`ui/src/menu/draw.rs` : la géométrie du menu ouvert est recalculée deux fois.**
     - La hauteur d'un élément (séparateur ou commande) est choisie ligne 76 (`panel`) et ligne 107
       (`spot_at`) ; le bas du panneau (`tops.last() … + 2 * scale`) ligne 102 et ligne 219 (`draw`).
     - Le test de clic et le dessin doivent rester d'accord : « extract at the second copy of a rule that
       must stay the same (a hit test, a layout rect) ». `panel` pourrait rendre le bas et les rectangles.
     - Lignes 10-27 : six fonctions qui ne font que rendre une couleur du thème (`bar_background_color()`
       → `theme::panel()`, `dim()` → `theme::muted()`…) : « a wrapper that only forwards a call ».
111. **`ui/src/session_controls.rs:172-178` : `controls_key` réécrit `OverlayKey::row_key`**
     (`session_types.rs:108`) pour les flèches et Début/Fin, avec un `as isize … clamp … as usize` au lieu de
     `saturating_add_signed`. Le modal a une ligne que les touches sautent (Knob), mais c'est la
     correspondance ligne ↔ rangée (`row_of_line`) qui en tient compte, pas le déplacement.
112. **`ui/src/session_project_files.rs`.**
     - Ligne 36 : `save_project` refait `format!("{}.odbox", store::safe_name(&name))`, que
       `project_file_name()` (ligne 81) rend déjà, et que l'outil MCP `saveProject` utilise.
     - `load_project_file` et `import_project_now` (lignes 106-123) ne diffèrent que d'un mot
       (« opened » / « imported »).
     - `read_project_file` (lignes 144-147) refait la fin de `put_library` (index à 0 ou choisi, défilement
       remis, `after_history`).
113. [corrigé, lot de correction 12 ; `piano_roll/draw.rs:73` garde `(end + spb - 1) / spb` : `div_ceil` n'est pas stable sur un entier signé] **Petites copies.**
     - `engine/src/analysis.rs:85` : `next_power_of_two` recopie `usize::next_power_of_two`.
     - `dsp/src/master_bus.rs:113` : `20.0 * (peak.ln() / LN_10)` alors que `LOG10_OVER_20` est là ; et
       ligne 112, `if a > b { a } else { b }` est `f64::max`.
     - `ui/src/piano_roll/draw.rs:73` : `(end + spb - 1) / spb` est `div_ceil` ; lignes 98-100,
       `midi_name(midi)` calculé deux fois.
     - L'aide en bas des modaux est écrite à la main dans chacun, sous trois formes (« Esc: leave »,
       « Esc: close », « Esc: leave as it was ») : `session_note_tool.rs:106`, `session_loop_export.rs:42`,
       `session_controls.rs:84`, `session_prefs.rs:126`.

**Erreurs**

114. [corrigé, lot de correction 8] **Le chemin de `settings.json` est posé en effet de bord, et l'ordre des chargements en dépend.**
     - `load_color_scheme` (`session_color.rs:33`) et `load_zoom` (`session_zoom.rs:67`) écrivent chacun
       `self.saving.settings_file`. `load_controls` (`session_controls.rs:117`) le lit, et ne marche que
       parce que `session_open.rs:135-137` appelle `load_color_scheme` avant lui.
     - Les trois avalent `Err` de `load_setting` avec le même commentaire (« `load_master` has reported a
       file that cannot be read ») : suite des constats 14 et 45.
     - Le chemin devrait être posé une fois, par l'ouverture de la session, et passé aux chargeurs.
115. [corrigé, lot de correction 8 : règle gardée (1 024 au chargement), dite dans la doc] **`core/src/pattern.rs:25` : la doc dit « 1–64 » temps, le chargement en accepte 1 024 sans rien dire.**
     `from_json` prend jusqu'à `MAX_LOADED_BEATS` (1 024, test ligne 214), tandis que l'éditeur n'en règle
     que 64 (constat 96). Un fichier à 100 temps s'ouvre sans `Issue`, et l'UI montre une longueur qu'elle
     ne sait pas produire. La règle est à choisir ; la doc doit dire celle qui est appliquée.

**Modern Rust**

116. [corrigé, lot de correction 9, sauf `BeforePass` (le plus souvent `None` : un générique demanderait un type à chaque appel, ou un crochet vide qui copierait la bibliothèque à chaque passe) et le `coalesce: bool` d'`update_track` (constat 100, lot 13)] **Suites des constats 43 (drapeaux `bool`) et 90 (`dyn`).**
     - `offline::frames(…, round_up: bool)` (`engine/src/offline.rs:40`) : deux arrondis selon un drapeau.
     - `editor::nudge_velocity(velocity, up: bool)` et `nudge_pitch(pitch, up: bool, …)`
       (`logic/src/editor.rs:48`, `:56`) ; `Editor::update_track(…, coalesce: bool)`.
     - `offline::BeforePass = &mut dyn FnMut(…)` (`offline.rs:49`) et `mcp::answer(…, call: &mut dyn
       FnMut(…))` (`ui/src/mcp.rs:94`) : un seul type d'appelant, un générique suffit.
     - `logic/tests/compose.rs:175` : `|| rng.next_f64()` pour nourrir le générateur (constat 90).
     - `nudge_velocity` retombe sur 0,8 pour un NaN (constat 32).
117. **`engine/src/analysis.rs`.**
     - `mono` (ligne 74) indexe deux tampons en parallèle au lieu de `zip`.
     - `fundamental` (ligne 120) fait l'aller-retour `f64 → f32 → f64` sur chaque échantillon centré, sans
       dire pourquoi.
     - L'autocorrélation (lignes 129-144) est en O(taille × décalages), soit ~4,5 millions d'opérations
       pour une trame de 4 096 à 44,1 kHz ; elle tourne sur le fil de l'UI (`session_kit.rs:91`,
       `session_panel_views.rs:139`) à chaque changement d'échantillon. À mesurer avant de dire qu'il faut
       la déplacer.

**Nommage**

118. **Des noms nus `info`.** `piano_roll/draw.rs:61` (`let info = format!(…)`, le texte des temps
     montrés) et `session_project_files.rs:138` (`let infos = …`). « no bare `data` or `info`, as a name ».
     `xtask/src/audit/rules.rs` ne vérifie pas cette règle (`BANNED_NAMES`, ligne 11).
119. **`ui/src/store_files.rs` ne contient que des tests** (`#[cfg(test)]`, `store.rs:399`) sans que son nom
     le dise (constat 97), et son `folder` recopie `test_support::scratch_dir` (constat 7).

**Découplage**

120. [corrigé, lot de correction 6] **`ui/src/menu_action.rs:110-143` : `RollChord::intervals` est de la théorie musicale dans l'UI**
     (suite du constat 70). Les intervalles d'un accord n'ont besoin ni de fenêtre ni de son : `core` ou
     `logic`, où ils seraient testés et utilisables par les outils MCP.

### Nettoyage

121. **Docs inexactes.**
     - `dsp/src/master_bus.rs:28` et `ui/src/output.rs:4` renvoient à `MASTER_BUS_DEFAULTS`, qui n'existe
       nulle part.
     - `logic/src/editor.rs:2-3` : « The song commands are in `song.rs` » ; le module est `songs.rs`.
     - `engine/src/offline.rs:2` : « at 44.1 kHz », alors que le taux est un paramètre
       (`RenderSetup::sample_rate`, rendu à 48 kHz dans `pattern_renders.rs`).
     - `session_project_files.rs:29` cite `SongService.save`, et `core/src/library.rs:176`
       `SongService.buildSongData` : des noms de l'app JS (constat 79), que l'audit ne voit pas (pas de `.js`).
122. **`ui/src/session_song_loop.rs:158` : le nom du test dit « a click clears it »**, le test vérifie
     l'inverse (« A click: the cursor on that measure, the loop kept », ligne 178), comme la doc du module.
123. **`ui/src/action_log.rs`.**
     - Ligne 83 : `self.lines.remove(0)` décale 1 000 lignes à chaque ligne de plus : une `VecDeque`.
     - `rows()` recoupe tout le journal à chaque image, et `draw` appelle `max_scroll` (qui le recoupe
       encore) deux fois.
124. **`xtask/src/audit/rules.rs` : deux angles morts de l'heuristique.**
     - `strip` (ligne 103) ne connaît pas les chaînes brutes : dans `r#"{"a":"http://x"}"#`, les guillemets
       intérieurs inversent l'état, et le `//` coupe la ligne. Le reste de la ligne n'est pas vérifié.
     - `opens_block` (ligne 198) ne voit un bloc qu'en début de ligne : `let x = match …`, `… => match …`
       et `… => if …` ne comptent pas dans la profondeur. L'audit sous-estime donc l'imbrication.
125. **Valeurs sans nom.** `8 * s` comme hauteur de texte revient dans `piano_roll/draw.rs:99`,
     `menu/draw.rs:178`, `:238` (constat 99) ; `LogLayout::new` (`action_log.rs:111-118`) est fait de
     marges en littéraux (40, 80, 24, 20, 32).

## Lot 6

Fichiers 158–175 (~5 200 lignes, tous du 25/11) : `logic/src/editor/songs/automation.rs`, `ui/src/output.rs`,
`engine/src/kit/edit.rs`, `ui/src/session_confirm.rs`, `ui/src/ui/tests.rs`, `logic/src/history.rs`,
`logic/src/editor/tracks.rs`, `ui/src/ui_input.rs`, `core/src/json/parse.rs`, `logic/src/editor/notes.rs`,
`ui/src/session_playback.rs`, `dsp/src/strip/blocks.rs`, `core/src/instruments.rs`, `probe/src/fix.rs`,
`ui/src/menu/build.rs`, `ui/src/session_resume.rs`, `ui/src/song_view/draw.rs`, `ui/src/sample_overlay.rs`.

Sans constat : `editor/songs/automation.rs`, `core/src/json/parse.rs`, `editor/notes.rs` (le `rem_euclid` de
`nudge_note`, ligne 189, est sur des entiers, que `wrap` ne couvre pas).

### Bugs

126. [corrigé, lot de correction 6] **Pattern > Compact tracks se défait piste par piste, alors que le message dit « Ctrl+Z: undo ».**
     - `Editor::compact_pattern` (`logic/src/editor/tracks.rs:204-209`) fait une étape d'annulation par piste
       compactée (sa doc le dit). `Session::compact_tracks` (`ui/src/session_edit.rs:172-190`) l'appelle tel quel,
       dans `undoable` : avec trois pistes compactées, Ctrl+Z n'en rend qu'une.
     - L'outil MCP `compactPattern` l'enveloppe, lui, dans `editor.batch` (`logic/src/tools.rs:423`) : une étape.
     - « A view reads state and returns a command; `Session` applies it as one undo step. » Le plus simple :
       que `compact_pattern` fasse le `batch` lui-même, comme `clean_pattern` fait une seule étape.
127. [corrigé, lot de correction 10] **Le défilement au pavé tactile (et à la molette fine) se perd.**
     - `ScrollDelta::lines` (`ui/src/ui_input.rs:221-226`) arrondit chaque évènement à part : moins de 10 px
       (`PIXELS_PER_LINE / 2`) ou moins d'une demi-ligne donnent 0. `Ui::wheel` (`ui/src/ui.rs:352`) n'en garde
       pas le reste.
     - Un pavé tactile de Mac envoie une suite de petits `PixelDelta` (`app/src/main.rs:275`) : un geste lent
       ne fait rien défiler, un geste rapide perd une partie de sa course. Même chose pour une souris à
       molette libre (`LineDelta` de 0,1 ligne).
     - Il faut cumuler le reste entre deux évènements, dans `Ui`.
128. [corrigé, lot de correction 7] **Renommer une piste dans l'UI accepte un nom déjà pris ; l'outil MCP le refuse.**
     - `renameTrack` (`logic/src/tools.rs:365-376`) met le nom en capitales, le refuse vide ou pris par une
       autre piste. L'UI (`ui/src/session_song.rs:405-411`) ne refuse que le nom vide ou inchangé, et appelle
       directement `Editor::change_track_name`, qui ne vérifie rien.
     - Deux pistes du même nom : les outils MCP, qui trouvent une piste par son nom (`track_index`,
       `tools/arguments.rs:123`, la première), n'atteignent plus la seconde. `paste_track` (`tracks.rs:69-75`) évite pourtant ce cas en numérotant les copies.
     - La règle d'un nom de piste (« Do keep logic … in the domain crates ») est à mettre dans
       `change_track_name`, que les deux appelants partageraient.

### Règles enfreintes

**Réutilisation**

129. [corrigé, lot de correction 12] **Le seuil d'un interrupteur flottant est écrit sept fois, et pas toujours pareil.**
     - `core::automation::is_on` (`core/src/automation.rs:117`) : `value >= 0.5`. `engine/src/kit/edit.rs:31`
       en a une copie sous le même nom (l'engine dépend pourtant de core). `ui/src/output.rs:85` et `:146`,
       `session_mixer.rs:148`, `settings_section.rs:80` écrivent `>= 0.5` à la main.
     - `dsp/src/strip/blocks.rs:37`, `:113`, `:155`, `:156` écrivent `> 0.5` (ou `<= 0.5`) : à 0,5 tout juste,
       la tranche est éteinte quand l'UI et l'automation la disent allumée.
     - Une fonction par crate (dsp et core ne partagent rien, comme `wrap`), avec la même règle.
130. [corrigé, lot de correction 12] **dB → gain, trois écritures dans `dsp`.** `strip/blocks.rs:90` (`10_f64.powf(x / 20.0)`),
     `blocks.rs:197` (`DB_PER_NEPER`, puis `(x / DB_PER_NEPER).exp()` lignes 230 et 259), `master_bus.rs:11`
     (`LOG10_OVER_20`). `core::num::db_to_gain` existe côté core (`probe/src/fix.rs:5` s'en sert, mais ses
     tests réécrivent `10f64.powf(… / 20.0)`, lignes 249-251). « extract at the second copy of a unit conversion ».
131. [corrigé, lot de correction 12] **`ui/src/sample_overlay.rs` refait l'enveloppe de la voix.** `FLOOR = 0.001` recopie `MIN_GAIN`
     (`dsp/src/voice.rs:18`), et `Overlay::level` (ligne 170) réécrit attaque linéaire, maintien, chute
     exponentielle jusqu'à −60 dB. Si la voix change sa courbe, le dessin ment. « The UI calls it; it does not
     re-implement it » : une fonction de niveau dans `dsp`, exposée par l'engine.
132. **Les raccourcis sont écrits deux fois, sans test qui les lie.**
     - Le texte des menus (`ui/src/menu/build.rs`) et les touches liées (`ui/src/ui/keys.rs:28-109`) sont deux
       listes tenues à la main. Elles divergent déjà : « Song view » montre `F3` dans le menu Song (ligne 253) et
       `F3, Ctrl+3` dans le menu View (ligne 145).
     - Dans `keys.rs`, `plain_shortcut` (lignes 75-80) réécrit F2–F7 alors que `view_command` (ligne 120) donne
       déjà la vue de chaque numéro.
133. **`ui/src/song_view/draw.rs` : un ascenseur et un cadre faits à la main.**
     - L'ascenseur de la description (lignes 86-93) recalcule sa position et sa taille, alors que la liste et la
       chanson passent par `scroll_thumb::draw` et `layout.bar_thumb`.
     - Le cadre de la description (lignes 67-74) est quatre `fill_rect`, alors que `draw_outline` (ligne 257)
       fait la même chose dans le même fichier.
134. **`ui/src/output.rs`.**
     - `line` (ligne 119) recopie `Canvas::line` (`canvas.rs:133`) en y ajoutant le pointillé ; les boucles
       `previous` de `draw_curve` (ligne 153) et `draw_spectrum` (ligne 185) sont `Canvas::polyline`.
     - Lignes 97-116 : cinq fonctions qui ne font que rendre une couleur du thème (suite du constat 110).
     - `transfer` (ligne 89) refait `.max(1.0)` et `.max(0.0)` sur des valeurs que `clamped()` vient de borner.
     - Le test `setting` (ligne 208) réécrit en `match` ce que `crate::master::SECTION.get` lit déjà, comme le
       fait le test des retours juste en dessous.

**Découplage**

135. **`ui/src/session_playback.rs:22-38` : `Offers` décrit les ports MIDI avec `OutputDevices`**, le type des
     sorties son. `midi_ports` (des entrées) et `midi_out_ports` portent un type nommé pour autre chose. Et
     `offers_mut` (ligne 87) rend les champs à modifier de l'extérieur (« Do not reach into another module's
     fields »).

**Erreurs**

136. [corrigé, lot de correction 1 ; la lecture de la ligne 66 reste au lot 8] **`ui/src/session_resume.rs`.**
     - Ligne 66 : `let Ok(Some(value)) = store::load_setting(…) else { return }` avale l'erreur, avec le même
       commentaire que les chargeurs du constat 114.
     - `save_resume` (ligne 187) met son échec dans `self.message`, mais `quit` (`app/src/main.rs:197`) l'appelle
       juste avant `event_loop.exit()` : personne ne le lit.

**Modern Rust**

137. **Des choix écrits en indices ou en chaînes.**
     - `MenuState::generation: [bool; 3]` (`menu.rs:249`), lu par `generation[0]`, `[1]`, `[2]`
       (`menu/build.rs:209-211`) : batterie, basse, accords. « a choice is an `enum`, not a magic integer ».
     - `session_resume.rs` : `PANELS` est une liste de chaînes, lue par deux `match` à garder d'accord
       (lignes 112-117 et 160-165), chacun avec un `_ =>` qui prend tout le reste pour l'éditeur de kit. La liste
       des cinq `Workspace` est écrite trois fois (lignes 30, 244, 309).
138. **`core/src/instruments.rs`.**
     - Les valeurs MIDI sont des `i64` tirés par `as` (lignes 163-166). Le canal par défaut est un 9 nu, alors que
       `DRUM_CHANNEL` (u8) existe dans `logic/src/midi/export.rs:26`.
     - `pan: String` garde un nombre en texte (« As written in the catalog »), à convertir par chaque lecteur.
     - `by_id` (ligne 219) met chaque id en capitales à chaque appel ; `from_midi_program` (ligne 252) fait de
       même en minuscules. `eq_ignore_ascii_case` suffit.
139. **Suite du constat 117 (index au lieu de `zip`).** `probe/src/fix.rs:54` (`mono`) indexe chaque canal ;
     `dsp/src/strip/blocks.rs:181` écrit `if left > right { left } else { right }` pour `f64::max` (suite du
     constat 113).

**Nommage**

140. **`engine/src/kit/edit.rs:179` : `find_path(kits, url)` cherche `s.path == url`.** La même valeur s'appelle
     `path` dans `KitSample` et `url` dans son appelant (`session_panel_views.rs:184`).
     « Do not name the same thing two ways in two places. »

### Nettoyage

141. **Docs.**
     - `logic/src/editor/tracks.rs:198` : « No notes, loop over the whole track. » est la doc de `clean_track`
       (ligne 211, sans doc), restée au-dessus de `compact_track`.
     - `logic/src/history.rs:19` et `:22` citent `new HistoryManager(50)` et `COALESCE_WINDOW_MS`, des noms de
       l'app JS (constat 79).
     - `menu/build.rs` : `command` prend `impl Into<String>`, `check` un `&str`, pour le même champ.
142. **Petites choses.**
     - `logic/src/editor/tracks.rs:178` : `>= 8` au lieu de `MAX_STEPS_PER_BEAT`, importé deux lignes plus haut.
     - `logic/src/history.rs:168` : `past.remove(0)` (une `VecDeque`, comme au constat 123) ; `Step::desc` est
       `pub` alors que les autres champs sont privés et que `next_undo` le rend.
     - `ui/src/session_confirm.rs:84` : `confirm_yes` prend `&mut self` pour lire ; `set_confirm_yes`
       (lignes 94-98) sépare en deux bras ce qui en fait un.
     - `dsp/src/strip/blocks.rs:116-121` : les coefficients de la réverbération (0,4, 0,28, 0,7) sont sans nom.
     - `song_view/draw.rs:142` : `.min(…).max(0.0)` pour `clamp`.
143. **Tests.** `ui/src/ui/tests.rs` écrit sept fois la même bibliothèque d'une piste pour `standalone_ui` (un
     helper, constat 7) ; les `use` des tests de `session_confirm.rs` (lignes 146-162) sont séparés chacun par une
     ligne vide.

---

## Lot 7

Fichiers : `engine/src/controller/tests.rs`, `ui/src/panel/dropdown.rs`, `ui/src/session_prefs.rs`,
`ui/src/update.rs`, `ui/src/session_chrome.rs`, `ui/src/scroll.rs`, `logic/src/midi/export.rs`,
`engine/tests/track_effects.rs`, `ui/src/mcp_link.rs`, `ui/src/session_files.rs`, `logic/src/editor/songs.rs`,
`ui/src/assets.rs`, `ui/src/session_scenarios/transport.rs`, `logic/src/tools/tests.rs`, `engine/src/lib.rs`,
`engine/src/wav.rs`.

Sans constat : `controller/tests.rs`, `track_effects.rs`.

### Bugs

144. [corrigé, lot de correction 2] **Le pont MCP peut faire exécuter deux fois le même appel.**
     - `Link::call` (`ui/src/mcp_link.rs:263-271`) renvoie l'appel sur une nouvelle connexion dès que `exchange`
       échoue, au motif que « the call never reached it ». C'est vrai pour une connexion morte, pas pour une
       réponse qui tarde : `exchange` échoue aussi quand la lecture dépasse `REPLY_TIMEOUT` (60 s, ligne 30,
       `set_read_timeout` ligne 229), alors que la fenêtre a reçu l'appel et le fait.
     - Côté app, `serve` (ligne 198) attend la réponse sans limite : l'appel est donc fait, puis refait. Un
       export long (`exportSongWav`, rendu sur le thread de l'UI) suffit : deux fichiers écrits, ou deux étapes
       d'annulation pour une édition.
     - Ne renvoyer que si l'écriture elle-même a échoué (ou si la lecture a vu la fin du flux sans rien lire).
145. [corrigé, lot de correction 5] **Répéter un clip de moins d'une mesure le pose sur lui-même.**
     - `repeat_pattern_at_measure` (`logic/src/editor/songs.rs:198`) place la copie à
       `floor(start + length_measures)`. Un motif de 2 temps dure 0,5 mesure (`measures_for_pattern`) : la copie
       part de `start`, par-dessus l'original. Un motif de 6 temps (1,5) chevauche l'original d'une demi-mesure.
     - La doc promet « right after itself ». Il faut arrondir au-dessus (`ceil`), ou refuser en le disant.
146. [corrigé, lot de correction 5] **Supprimer par MCP une chanson placée avant celle qui joue (ou celle choisie) en décale une autre dessous.**
     - `Editor::remove_song` (`songs.rs:339-347`) garde l'indice choisi tel quel (borné) : retirer la chanson 0
       quand la 2 est choisie choisit l'ancienne 3.
     - `mcp_remove_song` (`ui/src/session_mcp.rs:279-287`) n'arrête la lecture que si la chanson retirée est
       celle qui joue. Le `Controller` garde `Mode::Song(i)` : l'indice désigne désormais la chanson suivante,
       qui sera jouée aux passes suivantes. Les motifs ont `Controller::remove_pattern` pour ce cas
       (`controller.rs:263`), les chansons n'ont rien.
147. [corrigé, lot de correction 4] **L'export MIDI ignore le mode auto ; l'export WAV le suit.**
     - `write_wav` et les stems passent par `with_auto_loops` (`ui/src/session_files.rs:236`,
       `session_stems.rs:62`) : les pistes en mode auto changent de ligne à chaque boucle.
     - `write_midi` (lignes 271-278) appelle `midi::export` sans ce crochet : un motif en mode auto exporté sur
       8 boucles répète 8 fois la première. Les deux exports du même motif diffèrent.
148. [corrigé, lot de correction 4] **L'export MIDI écrit toujours une mesure 4/4** (`logic/src/midi/export.rs:250`, `0x58` avec `0x04, 0x02`).
     Un motif de 3 ou 5 temps (`beat_count`, choisi par l'utilisateur) tombe à cheval sur les mesures du
     séquenceur qui ouvre le fichier. Le chiffrage doit venir de `pattern.beat_count`.
149. [corrigé, lot de correction 2] **L'URL de la release, lue dans la réponse de GitHub, est ouverte sans contrôle.**
     `release_from_json` (`ui/src/update.rs:128-134`) prend `html_url` tel quel, et `open_download_page`
     (`session_update.rs:128`) le passe à `open_with_system` : `rundll32 url.dll,FileProtocolHandler`, `open`
     ou `xdg-open` ouvrent aussi un chemin local ou un autre schéma. Le risque est faible (HTTPS), mais une
     vérification coûte une ligne : l'URL commence par `https://github.com/cadeli/ordrumbox-v2-r/`.
150. [corrigé, lot de correction 1] **`engine/src/wav.rs` : au-delà de 4 Gio de données, l'en-tête déborde en silence.** `data_len` est un
     `as u32` (lignes 183 et 206) et `36 + data_len + trailer_len as u32` (ligne 186) déborde (panique en debug,
     valeur fausse en release). Un export de chanson stéréo 16 bits y arrive vers 6 h 45 à 44,1 kHz (3 h 20
     pour `encode_float`) : rare, mais le fichier écrit est illisible sans message. `u32::try_from` et une erreur.

### Règles enfreintes

**Réutilisation**

151. **`engine/src/wav.rs` : les en-têtes et les boucles sont écrits deux fois.**
     - `encode_float` (lignes 207-219) réécrit tout `pcm16_header` (lignes 184-197) en ne changeant que le code
       de format et les bits : un en-tête paramétré par `(code, bits)` sert aux deux.
     - La boucle stéréo de `encode` (lignes 143-146) est celle de `encode_pcm16` (lignes 164-167).
     - `encode_float` parcourt `for i in 0..frames` avec `buffer.left[i]` et `right[i]` (ligne 220) au lieu d'un
       `zip`.
152. **`ui/src/scroll.rs` refait l'ascenseur de `scroll_thumb`.**
     - `Viewport::thumb` (lignes 97-104) recalcule la longueur et la place du curseur, que
       `scroll_thumb::thumb` (`scroll_thumb.rs:71`) donne déjà (même proportion, en lignes au lieu de pixels).
     - `Scroll::show` (lignes 259-281) dessine ses barres à la main : fond `theme::panel()`, curseur
       `muted`/`text`, retrait `t / 4`. `scroll_thumb::draw` et `draw_across` peignent `theme::cell()` et
       `muted`, retrait d'un pixel : les barres de la fenêtre ne ressemblent pas à celles des listes (suite du
       constat 133).
153. **`ui/src/session_prefs.rs`.**
     - `save_choice` (lignes 310-313) est `save_setting_value(key, Value::from(value))` (lignes 305-308) recopié.
     - `Prefs` garde `clock_in`/`clock_in_was` et `clock_out`/`clock_out_was` (lignes 81-85), ce que `Choice` fait
       déjà avec `at`/`was` : un petit type « interrupteur et valeur d'ouverture » éviterait les deux paires
       comparées à la main dans `apply_midi_preferences` (lignes 287, 290).
154. [corrigé, lot de correction 4] **Le canal de batterie et la cible par défaut de l'export MIDI.**
     - `DRUM_CHANNEL = 9` existe deux fois : `engine/src/midi.rs:22` (`pub`) et `logic/src/midi/export.rs:26`.
       La logique ne dépend pas de l'engine : la constante va dans `core` (suite du constat 138).
     - `export.rs` écrit deux fois la cible d'un nom inconnu (lignes 109 et 217). La seconde ne sert jamais :
       `assign` donne une cible à chaque nom. `export` dédoublonne aussi une seconde fois les noms qu'`assign`
       vient de dédoublonner (lignes 213-220) : `assign` peut rendre directement les entrées de `tracks`.

**Découplage**

155. **`ui/src/update.rs` a quatre raisons de changer.** Sa doc dit « whether a newer orDrumbox is published »,
     mais il tient aussi :
     - `Waker` (ligne 213), le réveil de l'UI que le lien MCP utilise (`mcp_link.rs:23`, `session_mcp.rs:32`) ;
     - `command` (ligne 160), qui lance un programme sans console, utilisé par `startup_error.rs:43` ;
     - `open_with_system` (ligne 265), qui ouvre aussi le dossier des données (`session_user_data.rs:272`) ;
     - `CURRENT`, que le lien MCP envoie comme version (`mcp_link.rs:189`).
     « give each module one reason to change » : un module pour le réveil, un pour les programmes du système.
156. **`engine/src/lib.rs:33-34` ré-exporte des types de `dsp`** (`MATRIX_SIZE`, `MasterSettings`,
     `ReturnSettings`, `SampleBuffer`, `gain_reduction`, `slope`), pour que l'UI, qui ne dépend pas de `dsp`, les
     atteigne. « do not re-export what another module or crate holds: one type, one home ». Soit l'UI dépend
     de `dsp` pour ces types, soit l'exception est écrite dans `AGENTS.md`.
157. **Suite du constat 51 (champs `pub`).** `Dropdown` (`ui/src/panel/dropdown.rs:18-40`) a tous ses champs
     `pub`, y compris `at`, `first` et `bar_held`, que `highlight`, `scroll` et `show_at` gardent cohérents ;
     `Viewport::content` et `view` (`scroll.rs:46-48`), tous les champs d'`Assets` (`assets.rs:21-55`),
     `update::Check::manual` (ligne 236).

**Modern Rust**

158. **Suite du constat 43 (drapeaux `bool`).**
     - `Session::export_wav(song: bool, …)` (`ui/src/session_files.rs:47`) choisit entre motif et chanson, alors
       que l'enum `WavSource` est définie vingt lignes plus haut : l'appelant peut la donner.
     - `Session::drop_path(…, shift: bool)` (ligne 189) : ajout ou remplacement d'un échantillon.
     - `Editor::set_song_bpm(…, coalesce: bool)` (`logic/src/editor/songs.rs:304`), comme `update_note`.
159. **Des boucles d'indices.** `songs.rs:206` et `:227` écrivent `(0..clips.len()).filter(|&i| clips[i]…)`
     pour `enumerate().filter(…)` ; `Chrome::smooth_levels` (`ui/src/session_chrome.rs:326-332`) lit
     `raw.get(i)` dans une boucle `enumerate` au lieu d'un `zip` (puis `chain(repeat(0.0))`).

### Nettoyage

160. **Docs.**
     - `ui/src/session_files.rs:64-65` : « Ctrl+Shift+S: the pattern / writes it, to `path`. » est une phrase
       cassée.
     - `logic/src/midi/export.rs:195` : `MidiExporter.export` est un nom de l'app JS (constats 79 et 141).
     - `ui/src/session_chrome.rs:25` : la doc de `fine: bool` (« A slider dragged finely: from where. ») décrit
       une position, pas un oui/non.
     - `ui/src/panel/dropdown.rs` : `step` (ligne 238) n'a pas de doc ; celle de `submenu` (ligne 130) parle d'une
       fenêtre `width` × `height`, que la fonction reçoit dans `size`.
161. **Petites choses.**
     - `dropdown.rs:144` : `+ 2 * scale … - 2 * scale` s'annulent.
     - `session_prefs.rs:151-159` : une fermeture appelée aussitôt pour pouvoir écrire `?` (une fonction qui rend
       un `Result` le dit mieux) ; `self.playback.offers()` est appelé quatre fois pour ouvrir le modal.
     - `mcp_link.rs:232-235` : `match … { Ok(_) => Ok(connection), Err(e) => Err(e) }` est `.map(|_| connection)`.
     - `session_chrome.rs:6-12` : les `use` mêlent `std` et `crate` sans ordre, et `Instant`, importé ligne 12,
       est écrit `std::time::Instant` ligne 258.
     - `session_files.rs:58-60` : `export_midi` sort sans rien dire quand il n'y a pas de motif, alors que
       `write_midi` dit déjà « No pattern selected ».
     - `export.rs:72-73` : `root_note` met chaque clé en capitales à chaque appel (constat 138).
     - `assets.rs:282` : les tests trouvent `assets/` par `"../../assets"`, `candidates` (ligne 101) par
       `ancestors().nth(2)`.
162. **Tests.** `logic/src/tools/tests.rs` construit deux fois le même `Tools` (lignes 42-51 et 345-354) ;
     `session_scenarios/transport.rs` écrit deux fois le `match` qui sort le modal des préférences
     (lignes 246-249 et 253-258).

## Lot 8

Fichiers : `ui/src/session_transport.rs`, `ui/src/session_roll_zone.rs`, `ui/src/session_song_menu.rs`,
`ui/src/store.rs`, `ui/src/session_overlay.rs`, `logic/src/midi/import.rs`, `ui/src/session_user_data.rs`,
`ui/src/session_panel_views.rs`, `ui/src/session_automation_live.rs`, `app/tests/mcp_afrobeat.rs`,
`core/src/pattern_engine.rs`, `logic/src/generate/melodic.rs`, `core/src/library.rs`, `core/src/json.rs`,
`probe/src/mix.rs`.

Aucun fichier sans constat.

### Bugs

163. [corrigé, lot de correction 5] **Déplacer un motif dans la bibliothèque ne prévient ni le lecteur ni la boucle.**
     - `Session::move_pattern` (`ui/src/session_song_menu.rs:123-130`) fait suivre `pattern_index` et deux
       ascenseurs, mais pas le `Controller` : il garde `Mode::Pattern(from)`, un indice qui désigne désormais un
       autre motif. Le motif qui joue change à la boucle suivante, alors que l'écran montre toujours le bon.
       `remove_pattern_with_clips` (ligne 157) appelle bien `controller.remove_pattern` ; le déplacement n'a pas
       d'équivalent dans `controller.rs`.
     - `transport.pattern_loop` garde lui aussi un indice de motif (`session_transport.rs:20`), comparé à
       `pattern_index` (`session_pattern_loop.rs:39`). Ni `move_pattern` ni `remove_pattern_with_clips` ne le
       décalent : la boucle posée sur un motif passe sur un autre (ou disparaît).
164. [corrigé, lot de correction 5] **Le curseur de lecture d'un motif passe au motif suivant.** `transport.pattern_cursor` est un tick sans
     motif (`session_transport.rs:22`), contrairement à `pattern_loop`. `show_pattern` (ligne 347 : `[ ]`, liste,
     note MIDI) le garde : la règle du nouveau motif montre le curseur posé sur l'ancien, et Espace le joue à
     partir de ce tick (`toggle`, ligne 84), même au-delà de sa fin s'il est plus court. Seul
     `select_random_pattern` le remet à 0.
165. [corrigé, lot de correction 5] **F (motif au hasard) ne change pas le motif qui joue.** `select_random_pattern` (`session_transport.rs:302-314`)
     recopie `show_pattern` sans l'appel `controller.select_pattern` (ligne 356) : pendant la lecture, l'écran
     montre le nouveau motif et l'ancien continue, sans fin. Il appelle aussi `edited()`, qui marque la
     bibliothèque à enregistrer alors que rien n'a changé. Il suffit d'appeler `show_pattern`.
166. [corrigé, lot de correction 6] **Enregistrer l'automation sur une piste sans couloir fait deux étapes d'annulation.** La doc du module
     promet « A gesture is one undo step ». `automate_from_mixer` (`ui/src/session_automation_live.rs:269`) crée
     le couloir par `add_automation_lane`, étape « Add … automation » à elle seule, puis le geste peint sous une
     autre clé (`write_level`, ligne 360). Le premier Ctrl+Z laisse un couloir vide.
167. [corrigé, lot de correction 4] **L'import MIDI perd en silence les notes de batterie sans instrument.** Dans `drum_tracks`
     (`logic/src/midi/import.rs:83-92`), un groupe dont la touche n'a ni correspondance dans le catalogue ni nom
     GM est écarté par `filter_map`. Le message ne compte que les canaux entiers laissés de côté (`unplaced`).
     Les touches hors 35–81 (GM2, batteries non GM) disparaissent donc dès qu'une autre touche du canal a un
     instrument, alors que la doc du module dit « no note is dropped ». Il faut les compter dans le message, ou
     leur donner une piste.
168. [corrigé, lot de correction 1] **Deux motifs peuvent garder le même id.** La doc de `assign_pattern_ids` (`core/src/library.rs:282-291`)
     dit « a unique id ». Elle garde pourtant tel quel un id écrit, même déjà pris : `[{"id":"x"},{"id":"x"}]`
     donne deux `x`. Et `[{"name":"Rock"},{"id":"rock"}]` donne deux `rock` : le slug fait pour le premier ne
     voit pas l'id écrit plus loin. `pattern(id)` et les clips ne trouvent que le premier ; le second ne peut plus
     être placé dans une chanson. Il faut d'abord réserver les ids écrits, puis faire les slugs, et renommer un
     doublon (avec une `Issue`).
169. [corrigé, lot de correction 1] **`store::write_atomic` (`ui/src/store.rs:296-304`) ne tient pas sa promesse « a crash never leaves it half
     written ».**
     - Sans `sync_all` sur le fichier temporaire avant `rename`, une coupure de courant peut laisser le nom final
       sur un fichier vide ou tronqué, selon le système de fichiers.
     - Si l'écriture ou le renommage échoue, le `.tmp` reste dans le dossier.

### Règles enfreintes

**Réutilisation**

170. [corrigé, lot de correction 4] **`root_note` existe deux fois à l'identique** : `logic/src/midi/import.rs:49` et `midi/export.rs:71`, même
     doc, même corps. S'y ajoutent dans `import.rs` le `*channel != 9` (ligne 131, constat 154 : `DRUM_CHANNEL`) et
     une 5e copie du calcul de `step_percent` (ligne 263, constat 3).
171. **`store.rs` écrit six fois la même lecture.**
     - Lire le fichier, rendre `None` sur `NotFound`, sinon une erreur avec le chemin : `chosen_dir_in` (77),
       `load_setting` (184), `save_setting` (197), `load_synths` (240), `load_kits` (277), `load` (310). Une
       fonction `read_if_present(path) -> Result<Option<String>, String>` les remplace.
     - `session_user_data::read_library` (ligne 24) refait `store::load`, sans le cas `NotFound`.
     - `to_json_pretty(2) + "\n"` est écrit en neuf endroits : `store.rs` ×5, `Library::to_file_text`,
       `mcp_link.rs:80`, `kits/import_export.rs:204`, `session_files.rs:283`. Une méthode de `json::Value` dans
       `core` suffit.
172. **`ui/src/session_panel_views.rs` fait deux fois les mêmes choses.**
     - La recherche de la banque (celle du `Controller`, sinon celle du rendu) est écrite deux fois
       (lignes 61-65 et 119-123).
     - Le nom affiché d'un échantillon est calculé deux fois, avec deux replis différents : la clé puis le
       chemin ligne 193, le chemin seul ligne 286. Une méthode de l'échantillon le donnerait.
173. [corrigé, lot de correction 9] **`logic/src/generate/melodic.rs` : la basse et la mélodie sont écrites en double.**
     - `bass_groove` et `melody_groove` lisent les mêmes réglages (`density`, `variation`, `maxLeap`) et ont la
       même boucle.
     - `bass_arpeggio` et `melody_arpeggio` lisent `phraseLength`, `contour`, `noteSpacing` et `spacingJitter`,
       puis font la même boucle `while` avec `step_advance` et `index`.
     - Les branches « break » et générale de `melody` recalculent `tones` et `bias`.
     C'est le « near-duplicate function » interdit : un cœur commun paramétré par ce qui diffère.
174. **`ui/src/session_overlay.rs`.**
     - Le calcul du défilement est la même ligne dans `shortcuts_key` (196) et `history_key` (209).
     - `user_folder_origin` (ligne 349) compare des chemins avec `!=`, alors que `store::same_folder` existe
       (et sert à `session_user_data.rs:217`) : un même dossier écrit autrement affiche « (chosen in the app) ».
     - La fermeture `Option<PathBuf>` → `"-"` est écrite deux fois (lignes 333 et 366).
175. [corrigé, lot de correction 12] **`ui/src/session_transport.rs` : `(i as isize + delta).rem_euclid(count as isize) as usize` trois fois**
     (lignes 187, 194, 203). AGENTS.md fait passer `rem_euclid` par `wrap` : un « indice suivant dans une liste,
     en boucle » partagé.

**Découplage**

176. **Des fonctions qui ne font que transmettre.** `store::default_dir` (`store.rs:55`) appelle `data_dir`, et
     `Session::shown_styles` (`session_panel_views.rs:254`) appelle `generators.shown_styles`. Par ailleurs,
     `update::open_with_system` prend un `&str`, d'où le `dir.display().to_string()` de `session_user_data.rs:272`,
     qui perd un chemin non UTF-8 (suite du constat 155).

**Modern Rust et nommage**

177. [corrigé, lot de correction 9] **Choix et types.**
     - `bass` et `melody` (`melodic.rs:40`, `:224`) prennent un `&mut dyn FnMut() -> f64`, comme tout le
       `Generator` de `generate/` : un `dyn` hors de toute frontière ouverte, là où un générique suffit.
     - `probe/src/mix.rs` : `Hit::band` est un `&'static str`, comparé par son nom (`band_statistics`,
       ligne 277), au lieu d'un indice de `BANDS` ou d'une enum.
178. **Noms.**
     - Des `bool` qui ne posent pas de question : `Transport::metronome`, `recording`, `record_timing`
       (`session_transport.rs:28-32`).
     - `Session::playing()` (ligne 38) au lieu de `is_playing()`.
     - `info` comme nom de variable (`session_panel_views.rs:189`).
     - Des abréviations : `rnd`, `opts` (`melodic.rs`).
     - `mix::Hit::ms` ne dit pas de quoi il est la durée (`time_ms`).

### Nettoyage

179. **Docs héritées de l'app JS** (constats 79, 141, 160).
     - `logic/src/midi/import.rs:30` : « `MIDI_MAX_BEATS`, `MIDI_MAX_PATTERNS`. » donne des noms JS au lieu
       d'expliquer.
     - `import.rs:213` : la doc est une expression régulière JS.
     - `core/src/library.rs:176` : `SongService.buildSongData`.
     - `import.rs:9` promet « the first catalog instrument not used yet », mais le code prend le premier dans
       l'ordre alphabétique (ligne 152).
180. **Autres docs.**
     - `session_overlay.rs:217` : la doc d'`overlay_key` dit « any key closes it », mais seule Échap ferme
       About et les autres panneaux sans clavier propre (ligne 249).
     - `select_random_drumkit` documente « G: », alors que la touche est Shift+G (`ui/keys.rs:95`).
     - `session_user_data.rs:224` : `user_folder_text` dit « The lines », mais rend une seule `String`.
     - Pas de doc : `RollZoneDrag::press` (`session_roll_zone.rs:27`), `SYNTHS_FILE` (`store.rs:226`, déclarée
       après la fonction qui l'utilise), `Imported::track_count`, `step_pattern` / `step_kit`, et
       `SpanResolver::new` / `end` (`pattern_engine.rs`, pourtant `pub`).
     - `session_transport.rs:10` : un `use` placé après la constante `NO_LOOP`.
181. **Petites choses.**
     - `session_panel_views.rs:303` : un `debug_assert_eq!` que le `filter` de la ligne précédente garantit déjà.
     - `session_user_data.rs:124-127` : `match … { Ok(()) => {} Err(e) => … }` s'écrit `if let Err(e)`.
     - `session_roll_zone.rs:168` divise avec `/`, alors que la même conversion utilise `div_euclid`
       ligne 46.
     - `import.rs:156` : un `unwrap_or_default` sur une liste toujours trouvée.
     - `pattern_engine.rs:228` : la branche arpège tire le hasard avant de tester `tick < pattern_ticks`,
       l'autre branche (ligne 236) après. L'ordre diffère sans raison.
     - `json::Value::to_text` (`core/src/json.rs:166`) écrit un nombre au format de Rust, pas au format
       ECMAScript du reste du module (`1e21` donne `1000000000000000000000`).
     - `store::path()` relit `location.json` à chaque appel. `about()` l'appelle via `exports_dir` à chaque
       image tant qu'About est ouvert : une lecture disque par image.
182. **Tests.**
     - `generate/melodic.rs` teste la table `random` et `nums` de `generate/mod.rs` (lignes 408-423) : ces tests
       ne sont pas dans le bon fichier.
     - `app/tests/mcp_afrobeat.rs:42` recopie `GENERATION_TOOLS` de `ui/src/mcp/catalog.rs:16` : un nouvel outil
       de génération n'y serait pas. De plus, la vérification porte sur les appels du client écrit par le test
       lui-même.
     - Le pont lancé par `Client::start` n'est pas tué si le test échoue (pas de `Drop`) : chaque échec laisse
       un processus `ordrumbox --mcp`.

---

## Lot 9

Fichiers : `logic/src/tools.rs`, `ui/src/session_mcp/tests.rs`, `ui/src/session_edit.rs`, `ui/src/picker.rs`,
`core/src/variation.rs`, `logic/src/tools/edits.rs`, `core/src/song.rs`, `core/src/instruments/detect.rs`,
`ui/src/session_menu_pick.rs`, `app/src/main.rs`, `ui/src/piano_roll.rs`, `ui/src/session_song_automation.rs`.

Sans constat : `session_menu_pick.rs`.

### Bugs

183. [corrigé, lot de correction 3] **La fin d'un morceau terminé par un clip fractionnaire n'est jamais jouée.**
     - Après chaque édition de clip, `follow_content` (`logic/src/editor/songs.rs:24-27`) met `loop_measures` à la fin
       du dernier clip, fractionnaire : 2,75 pour un clip de 3 temps posé à la mesure 2. `Song::loop_measures` le
       documente (`core/src/song.rs:62-65`).
     - Mais `Song::length_measures` (ligne 93) **arrondit `loop_measures` à l'entier inférieur** : 2. Or c'est elle
       qu'utilisent `active_clips_at` (ligne 292, donc chaque passe du morceau, `engine/src/pass/song.rs:97`),
       `automation_position_at` (ligne 264) et l'export (`engine/src/offline.rs:126`). Le morceau boucle à 2 :
       le clip de la mesure 2 ne sonne jamais, et le WAV exporté s'arrête avant lui.
     - `measure_at_tick` (ligne 110), elle, prend `loop_measures` tel quel : la tête de lecture de l'écran boucle
       à 2,75 pendant que le son boucle à 2. Les deux finissent décalés.
     - Il faut une seule longueur de boucle, la même pour le son, l'écran et l'export.
184. [corrigé, lot de correction 9 ; l'« anticipation » placée après la note reste au constat 199, lot 20] **La variation des coups peut empiler deux ou trois notes ajoutées sur le même pas.** Dans `candidate_ops`
     (`core/src/variation.rs:274-304`), un coup sans voisin avant lui et suivi d'un pas libre propose à la fois
     `Anticipation` et `Double`, toutes deux sur `target(next)`, le pas suivant. `Ghost`, pour un trou de 3 pas,
     vise `step + 3 / 2`, encore le pas suivant. `select` garde chaque opération selon sa propre chance, et le budget
     (jusqu'à 16) peut payer les trois (3 + 3 + 3). On obtient deux ou trois notes au même tick, une même voix
     rejouée et plus forte. Il faut qu'un pas visé ne serve qu'une fois. De plus, l'« anticipation » tombe *après*
     la note copiée, pas avant (voir aussi le constat 199).
185. [corrigé, lot de correction 1] **Une erreur fatale ferme l'app sans enregistrer.** `App::fail` (`app/src/main.rs:59-62`) sort de la boucle
     d'évènements sans `save_if_changed` ni `save_resume`, contrairement à `quit` (ligne 195). Or la bibliothèque est
     enregistrée « a moment later » (doc du module) : si `redraw` échoue (surface perdue, ligne 245), les dernières
     éditions sont perdues. Il faudrait enregistrer avant de sortir, comme `quit` le fait.
186. [corrigé, lot de correction 7] **L'UI crée des motifs de même nom ; les outils MCP n'en atteignent alors que le premier.** C'est le même cas
     que le constat 128, pour les motifs.
     - `new_pattern` (`ui/src/session_edit.rs:359-360`) nomme le motif `NewPat_<nombre de motifs>`. Après une
       suppression, ce nom existe déjà : avec 3 motifs, Ctrl+N donne `NewPat_3` ; supprimer un motif puis refaire
       Ctrl+N redonne `NewPat_3`.
     - `Editor::duplicate_pattern` (`logic/src/editor/patterns.rs:41`) nomme la copie `<nom> copy`, sans numéro :
       deux copies du même motif portent le même nom (l'id, lui, est rendu unique).
     - `find_pattern` (`logic/src/tools/arguments.rs:92-97`) cherche d'abord un id, puis le premier nom égal. Les
       outils refusent pourtant un nom déjà pris (`Tools::new_name`, `tools.rs:121-130`). La règle d'un nom de motif
       unique est à mettre dans `Editor`, comme le constat 128 le propose pour les pistes.
187. [corrigé, lot de correction 7] **`addNotesToPattern` et `updateTrack` créent une piste sans nom.** Les deux outils prennent `trackName` tel quel
     après `trim().to_uppercase()` (`logic/src/tools.rs:191` et `:325`), sans le refuser vide. `"trackName": " "`
     ajoute donc une piste nommée `""` (`Editor::add_track` ne vérifie rien), que les autres outils ne savent plus
     désigner. `renameTrack` refuse pourtant le nom vide (ligne 368).
188. [corrigé, lot de correction 9] **Une hauteur calée sur la gamme peut sortir de ±`pitch_range`.** `pick_pitch` (`core/src/variation.rs:380-394`)
     tire `raw` dans ±`range`, puis le remplace par le degré le plus proche, qui peut être *au-dessus* : avec une
     gamme `[0, 4, 7]` et `pitch_range` 3, `raw` = 3 devient 4. La doc promet « within ±`pitch_range` ». Le test
     `locked_pitch_stays_in_the_scale` ne le voit pas : il vérifie ±24 avec la gamme dorienne, dont les degrés
     tombent toujours au-dessous en cas d'égalité.
189. [corrigé, lot de correction 9] **Le préfixe de catégorie d'un nom compte l'extension comme un mot.** `by_patch_prefix`
     (`core/src/instruments/detect.rs:197-203`) exige deux mots au moins, pour qu'« un préfixe seul soit un nom, pas une
     catégorie » (test ligne 415). Mais `words("BA.wav")` donne `BA`, `WAV` : `BA.wav` devient la basse et `LD.wav`
     le lead, alors que `BA` seul ne donne rien. Or les fichiers d'un kit sont lus avec leur extension
     (`from_kit_file_names`, ligne 178). Il faut retirer l'extension avant, comme le fait `stem` ligne 179-183.
190. [corrigé, lot de correction 10] **Dans le sélecteur de fichiers, une lettre ne saute jamais sur un lecteur.** Sous Windows, `Entry::name`
     (`ui/src/picker.rs:139-144`) rend `""` pour `Drive` (et pour `Parent`), donc `jump('c')` ne trouve jamais
     `C:\` dans la liste des lecteurs. La doc du module promet « a letter jumps to the next name starting with it ».

### Règles enfreintes

**Erreurs**

191. [corrigé, lot de correction 8] **Le sélecteur de fichiers jette des erreurs en silence.**
     - `fs::read_dir(dir)` est bien rapporté, mais `read.flatten()` (`ui/src/picker.rs:208`) écarte chaque entrée
       illisible sans le dire. Le dossier paraît plus vide qu'il n'est.
     - `home()` (ligne 170) : `current_dir().ok()` transforme l'erreur en « rien ».

**Réutilisation**

192. [corrigé, lot de correction 12] **Le pas par temps d'une nouvelle piste et les bornes du tempo sont écrits en dur.**
     - `DEFAULT_STEPS_PER_BEAT` (4) est privé à `logic/src/tools.rs:23`. `session_edit.rs:318` et `:364` réécrivent
       `4`. C'est une même règle (« as the grid's »), à mettre dans `core` à côté de `MAX_STEPS_PER_BEAT`.
     - `set_bpm` (`tools.rs:388`) écrit « whole, 20 to 300 » au lieu de `MIN_BPM` et `MAX_BPM`.
     - `set_length` (`session_edit.rs:442-444`) documente « 1–64 » et écrit `ordrumbox_core::steps::MAX_BEATS` en
       chemin complet.
193. [corrigé, lot de correction 4] **Les extensions MIDI sont en deux copies** : `Purpose::ImportMidi` (`ui/src/picker.rs:107`, `["mid", "midi"]`)
     et `open_arguments` (`app/src/main.rs:408`), qui réécrit le test et le message.
194. **Des fonctions qui ne font que transmettre l'appel.** `shade_color()`, `panel_color()`, `border_color()`,
     `highlight_color()` (`ui/src/picker.rs:314-325`) et les onze fonctions de couleur de `ui/src/piano_roll.rs:47-77`
     ne font que rendre `theme::…()`. AGENTS.md dit « Do not write a wrapper that only forwards a call ». Les
     constantes `WARNING = theme::ALERT` (`picker.rs:327`), `PLAYHEAD` et `PLAYING` (toutes deux `theme::LIVE`,
     `piano_roll.rs:79-83`) donnent deux noms à une même couleur.
195. [corrigé, lot de correction 12] **Recopies.**
     - `tools.rs:194` refait `track_index` (`tools/arguments.rs:123`) avec `find`. La ligne 213 le refait encore,
       avec `position`.
     - `Song::active_clips_at` (`core/src/song.rs:307`) refait la règle de `measures_for_pattern` (un `beat_count`
       ≤ 0 compte pour une mesure), avec `4.0` au lieu de `BEATS_PER_MEASURE`.
     - `Session::copy` (`session_edit.rs:395` et `:400`) écrit le pas en `{}.{}` et « note(s) » à la main, alors que
       `beat_label` et `notes_label` existent et servent trois lignes plus haut. Le tiret long `—` y remplace le
       ` - ` des autres messages.
     - `session_song_automation.rs:91` et `:304` construisent la même clé d'annulation `lane-rows:{lane}:{revision}`.
       Les trois bras `Remove`, `Clear`, `RemoveAll` (lignes 264-280) répètent le même
       `undoable(|s| if … { s.edited() })`.

**Rust moderne**

196. [corrigé, lot de correction 12 ; `grow_pattern` et `RollLayout::shown` restent : `next_multiple_of` et `div_ceil` ne sont stables que sur les entiers non signés] **Conversions et calculs à la main.**
     - `MAX_BEATS as u32` (`tools.rs:396`).
     - `variation.rs:228-229` : `beat as i32`, une troncature `i64` → `i32` muette (`try_from` comme le tick deux lignes
       plus haut).
     - `Picker::step` (`picker.rs:282-283`) fait des allers-retours en `isize` au lieu de `saturating_add_signed`.
     - `grow_pattern` (`tools/edits.rs:28`) : `(beats + 3) / 4 * 4` s'écrit `next_multiple_of(4)`.
     - `RollLayout::shown` (`piano_roll.rs:285`) : `div_ceil`.

**Découplage**

197. **Des champs `pub` et un drapeau `bool`.**
     - Tous les champs de `Picker` sont `pub` (`picker.rs:156-164`).
     - `Picker::home_end(end: bool)` est un `bool` qui choisit entre deux comportements (« that is two functions, or
       an `enum` »).
     - `Tools::learned_styles` est un `&mut (Styles, Option<u64>)` : un couple anonyme au lieu d'un petit type.
198. **L'app tient de la logique.** AGENTS.md dit que `ordrumbox-app` « holds no logic of its own ». Pourtant
     `write_bmp`, un encodeur BMP (`main.rs:360-386`), et `show_start_view`, la table `ORDRUMBOX_VIEW` → vue
     (lignes 420-432), y vivent. Ni l'une ni l'autre n'a besoin d'une fenêtre : elles iraient dans `ordrumbox-ui`.

### Nettoyage

199. **Docs.**
     - `logic/src/tools.rs:1` : « `ordrumbox-app/src/mcp.rs` declares them », alors que le fichier est
       `ordrumbox-ui/src/mcp.rs`.
     - `grow_pattern` (`tools/edits.rs:15`) promet « at most 16 », mais le code borne à `MAX_BEATS`, soit 64.
     - `HitOp::Anticipation` (`variation.rs:160`) : « before a note », alors que la copie va sur le pas d'après.
     - `session_song_automation.rs:9` : le menu d'un couloir y a « clear, delete, delete every lane », mais il a aussi
       Taller, Shorter et Re-enable.
     - `core/src/song.rs:1` : « Songs: songs that place patterns ».
200. **Héritage de l'app JS** (constats 79, 141, 160, 179).
     - `variation.rs:56` et `:141` : « (variation2) », « (variation) ». Ligne 198 : « `TrackVariation.apply` ».
     - `detect.rs:55` documente `pattern_matches` par `new RegExp('^' + pattern + '$', 'i').test(text)`. Ligne 176 :
       `kitContext`.
     - `piano_roll.rs:25-42` : `(NOTE_HEIGHT)`, `(KEYS_COLUMN_WIDTH)`, `(BEATS_PER_PAGE)`, `(TOTAL_KEYS)`.
     - Le test `coerces_and_clamps_like_normalize_song` (`song.rs:397`).
201. **Petites choses.**
     - `#[path = "tools/…"]` (`tools.rs:438-447`) et `#[path = "piano_roll/draw.rs"]` (`piano_roll.rs:402`) sont
       inutiles : `foo.rs` + `foo/` trouve déjà ces modules.
     - `compact_tracks` et `clear_pattern` (`session_edit.rs:172-202`) testent avant d'appeler `undoable`, qui
       n'ajoute déjà son « (Ctrl+Z: undo) » que si la révision change. `compact_tracks` clone en plus chaque piste
       pour ce test, et `clear_pattern_now` refait le même test.
     - `session_edit.rs` : une ligne vide manque avant `delete_step` (ligne 215) ; un second `impl Session`
       (ligne 441) ; `format!("Add pattern \"{}\"", name)` (ligne 361).
     - Chemins complets alors que le module est importé : `crate::steps::TICK` (`variation.rs:216`),
       `ordrumbox_core::automation::STEPS_PER_MEASURE` (`session_song_automation.rs:176`).
     - `App::redraw` (`main.rs:184`) relit la variable `ORDRUMBOX_SCREENSHOT` à chaque image.
     - `detect.rs` : `name_words` reparcourt tous les mots de tous les instruments, et `shares_word` l'appelle pour
       l'id de chaque instrument. La détection d'un nom coûte donc O(n²) sur le catalogue, recalculé à chaque nom
       (`split(' ')` alloue à chaque position, ligne 113).
202. **Tests.**
     - `session_mcp/tests.rs:145` et `:273`, et `main.rs:491`, écrivent dans `temp_dir()` avec le pid, au lieu de
       `test_support::scratch_dir`. Les fichiers restent si le test échoue avant `remove_file`.
     - `session_mcp/tests.rs:160` : `ordrumbox_core::json::parse` en chemin complet, alors que `json` est importé ;
       une ligne vide manque avant le test de la ligne 250.

## Lot 10

Fichiers : `engine/src/strip_settings.rs`, `core/src/note.rs`, `engine/src/assign.rs`, `engine/src/engine.rs`,
`ui/src/session_zone.rs`, `logic/src/composition.rs`, `logic/tests/midi.rs`, `dsp/src/voice.rs`,
`ui/src/session_upgrade.rs`, `dsp/src/strip.rs`, `engine/src/kit.rs`.

Sans constat propre : `strip.rs` (sa boucle relève du constat 92, voir 213).

### Bugs

203. [corrigé, lot de correction 3] **Un verrou de note laisse le filtre allumé jusqu'à la fin de la passe.** `StripLock::apply`
     (`engine/src/strip_settings.rs:298-324`) met `filter_on = 1` quand la note verrouille la coupure, mais quand la
     note suivante n'a pas de verrou, il ne remet que `cutoff` à la valeur de la piste, pas `filter_on`. Sur une piste
     au filtre `allpass` (`filter_on = 0`, coupure à 20 kHz), le passe-bas reste branché à 20 kHz (environ −3 dB à
     20 kHz pour 12 dB/oct) jusqu'à ce que `take_strips` recharge la passe suivante. De même `reverb_on` et le preset
     `room` restent posés (mix à 0, donc muet, mais la réverbération tourne). La doc promet « either its lock or […] the
     strip's own value ». Il faut remettre aussi `filter_on`, `reverb_on` et les réglages du preset depuis `base`.
204. [corrigé, lot de correction 3] **Une LFO ou un couloir d'automation efface le verrou au tick suivant.** `apply_lfos`
     (`engine/src/engine/render.rs:187-193`) réécrit à chaque tick `target.cutoff` (LFO de coupure), et
     `reverb_mix` / `delay_mix` (couloirs `ReverbMix`, `DelayMix`, via `set_strip_control`). Sur une telle piste, le
     verrou de la note ne dure donc qu'un tick, alors que la doc dit « a lock lasts until the next note ». Il faut
     choisir qui gagne et le dire, ou réappliquer le verrou après les LFO.
205. [corrigé, lot de correction 8] **Un mapping de kit écarte des entrées sans le dire.** `Kit::from_mapping_json` (`engine/src/kit.rs:372-384`)
     filtre en silence les entrées sans `key` texte (ligne 375) et celles sans `path` (le `?` de la ligne 377). Seul le
     cas « plus aucune » est une erreur. `Kit::from_json`, lui, rapporte chaque échantillon sauté (ligne 316). Un
     mapping de 10 entrées dont 3 mal écrites charge 7 échantillons sans message.
206. [corrigé, lot de correction 8] **Le type de reverb et le type de saturation inconnus se replient en silence.** `reverb_type` et
     `saturation_type` sont des `String` (`core/src/track.rs:105`, `:116`). `strip_settings`
     (`strip_settings.rs:136-140` et `:149`) prend `"hard"` → 1, `"tape"` → 2, tout le reste → `tanh` ; et un type de
     reverb inconnu devient `none`. Rien n'est rapporté au chargement : un `"reverbType": "Hall"` (majuscule) coupe la
     réverbération sans `Issue`. C'est aussi « a choice is an `enum` » (le `delay_type` l'est déjà, `DelayType`), et les
     listes de noms sont en deux copies : `reverb_preset` et `ui/src/editors/tables.rs:146` (`room`, `hall`…), le
     `match` ci-dessus et `tables.rs:151` (`soft`, `hard`, `tape`).

### Règles enfreintes

**Fichiers**

207. **`KitSample` n'a pas de table `json_record!`.** AGENTS.md : « A record's keys are declared once, in its
     `json_record!` table ». Dans `engine/src/kit.rs`, chaque clé est écrite quatre ou cinq fois : `from_json`
     (lignes 107-126), `to_json` (130-155), `insert_shape` (158-186), `to_mapping_json` (190-203) et `KNOWN_KEYS`
     (207-228), qui doit rester d'accord avec les trois autres à la main. `display_name`, `url`, `tune` et
     `instruments` sont les alias `|` que la table prévoit.

**Erreurs**

208. [corrigé, lot de correction 8] **`note_upgrade` prend une version non texte pour un premier lancement.** `session_upgrade.rs:32` :
     `as_str` sur la valeur lue rend `None` si `version` n'est pas une chaîne. Aucun message, et la ligne 38 l'écrase.
     (L'erreur de lecture, ligne 30, dépend de `load_master`, appelé avant, pour être rapportée : un ordre à dire dans
     la doc.)

**Réutilisation**

209. **`Cursor` et `StepAt` sont un même triplet (piste, temps, pas) sous deux noms.** `ui/src/view/mod.rs:107` et
     `logic/src/block.rs:14`. `session_zone.rs` convertit l'un en l'autre à la main quatre fois (lignes 93, 99, 110,
     173). Le repli `Cursor { track: 0, beat: 0, step: 0 }` est écrit trois fois (`session_zone.rs:126`, `:172`,
     `session_edit.rs:431`). Un seul type dans `logic`, ou au moins un `From`.
210. [corrigé, lots de correction 12 et 7 (`normalize`)] **Recopies.**
     - `substitute_for` et `is_melodic` (`engine/src/assign.rs:261-269`, `:395-403`) montent chacune un `AutoAssign`
       factice (sans candidat, avec un `pick` bidon) rien que pour appeler `resolve_instrument_id`, qui ne lit que le
       catalogue. Ce serait une fonction libre sur `&Catalog`.
     - `normalize` (`assign.rs:33`) refait le `trim().to_uppercase()` des outils (constat 187) et du test `midi.rs:286`.
     - La vélocité MIDI (`× 127`, arrondi, au moins 1) est écrite dans `engine/src/engine.rs:381` et
       `app/src/midi_out.rs:217` : deux moitiés d'une même règle (« pas de note sous 1 »).
     - La plus longue durée d'écho : `MAX_DELAY_SECONDS = 2.0` (`strip_settings.rs:56`), la borne `2.0` de
       `delay_time_l`/`_r` (`dsp/src/strip.rs:109-110`) et `DELAY_SECONDS = 2.1` (`strip.rs:58`, « the `dlyTime*`
       parameters stop at 2 »). L'`engine` devrait lire la borne de `dsp`.
     - Les replis de `strip_settings` (`-18.0`, `4.0`, `10.0`, `100.0`, `150.0`, `0.4`, lignes 125-132 et 212) recopient
       les défauts de `Track` (`core/src/track.rs:111-141`). Une valeur non finie ne peut d'ailleurs pas venir d'un
       fichier JSON : ces gardes sont mortes ou l'invariant n'est pas dit (comme au constat 32).
     - `logic/tests/midi.rs` : le motif d'un cas d'export est reconstruit trois fois (lignes 162-166, 199-202,
       227-231) alors que `export_cases` le fait ; une constante locale `PPQN` (ligne 486) masque `midi::PPQN`.

**Chemin audio**

211. **`SampleVoice::render` décide à chaque échantillon ce qui ne change pas dans le bloc.** Dans
     `dsp/src/voice.rs:272-294` : le test de `stage`, `self.looping`, `self.step > 0.0` (deux fois), `span.crossfade`
     (un `Option` et deux comparaisons), puis `advance_envelope`, un `match` sur l'étape suivi d'un second `match`.
     La règle demande une boucle par cas : on peut couper le bloc en tronçons (jusqu'à la fin de l'étape, jusqu'au
     bord ou au fondu de la boucle), chacun d'une seule sorte. C'est la boucle la plus chaude du programme (64 voix) :
     à mesurer en release avant et après.
212. **`Engine::end_notes` parcourt les 2 048 notes possibles à chaque bloc** (`engine.rs:395-408`, appelée par
     `render_split`). Elle refait `held_index` pour chaque couple canal/touche alors qu'un `iter_mut().enumerate()` sur
     `held` suffit. C'est peu par bloc, mais du travail pour rien sur le thread audio.
213. **Même remarque que le constat 92 pour `Strip::run`** (`dsp/src/strip.rs:271-295`) : `comp`, `crush`, `clip`,
     `reverb` et `duck` sont des `Option` testées à chaque échantillon. `KEYED` montre la bonne façon (`const`
     générique) ; le reste est à mesurer avant de décider.

**Rust moderne et découplage**

214. **Des chaînes pour des choix.** Les qualités d'accord (`"min"`, `"dim"`, `"maj7"`…) de
     `logic/src/composition.rs:7-16` et `Progression::chords` ; `Note::arp_scale` et `arp_direction`
     (`core/src/note.rs:67-69`). Une qualité inconnue y devient un accord majeur sans rien dire.
215. **`dyn` et drapeaux `bool`.**
     - `assign.rs` passe `&mut dyn FnMut(usize) -> usize` partout (`AutoAssign::pick`, `assign_pattern`,
       `assign_track`…), et `strip_lfo` un `&dyn Fn(f64) -> f64` (`strip_settings.rs:379`) : un générique suffit, l'ensemble
       des types n'est pas ouvert.
     - `stereo_panner(pan, stereo_input: bool)` (`dsp/src/voice.rs:163`) choisit entre deux calculs.
216. **Champs `pub` et accesseurs ambigus.** `KitSample`, `Kit`, `BankSample` et `SampleBank` n'ont que des champs `pub`
     (`kit.rs`). `KitSample::decay_ms()` et `attack_ms()` portent le nom d'un champ `pub` d'un autre type
     (`Option<f64>` contre `f64`) : `sample.decay_ms` et `sample.decay_ms()` ne disent pas la même chose.
     `SampleBank::into_shared` ne fait qu'`Arc::new` et `get` que `samples.get`, sur un champ public.

**Nommage**

217. **Un même objet sous deux noms.**
     - `kit.rs` : le chemin d'un échantillon s'appelle `path` (le champ) et `url` (`find_path(url)`, `read(url)`,
       `known(url)`, lignes 429-470). `SampleBank::rebuild` appelle `instrument` un `KitSample` (ligne 445), et sa doc
       « Decode every instrument » ; AGENTS.md réserve « sample » au fichier audio.
     - Le fichier des kits s'appelle `kits.json` (lignes 1, 129, 395) et `drumkits.json` (lignes 21, 206, 264, 408).

### Nettoyage

218. **Docs.**
     - `encode_notes` (`core/src/note.rs:322-326`) : « `velocity`, `pan`, `prob` and `rate` are rounded », alors que
       `ROUND_2D` en arrondit dix, sous les noms `probability` et `retriggerRate`.
     - `AutoAssign::sample_for` (`assign.rs:140-141`) : « `None` when […] the selected kit does not exist ». Seul un
       nom de kit vide donne `None` ; un kit inconnu prend un échantillon d'un autre kit (le test ligne 487 le montre).
     - `engine.rs:32-34` nomme `RAMP_TIME` et `LFO_SMOOTHING`, qui n'existent pas (ce sont `RAMP_FX`, `RAMP_MIX`,
       `RAMP_LFO`) ; la doc de `IDLE_SECONDS` dit « longer than the longest delay » sans s'appuyer sur la constante.
     - `use ordrumbox_core::track::MAX_TRACKS;` est posé entre deux constantes (`engine.rs:29`).
219. **Héritage de l'app JS** (constats 79, 141, 160, 179, 200).
     - `engine.rs:4`, `:30`, `:32` : « Like a browser's audio graph », « (Web Audio's) », `setTargetAtTime`.
     - `voice.rs:4-5`, `:13`, `:15`, `:17`, `:162` : `StereoPannerNode`, `GAIN_ATTACK_RAMP`, `STOP_BUFFER`,
       `MIN_GAIN_VALUE` ; le test `stereo_panner_matches_web_audio`.
     - `strip.rs:57`, `:63` : `dlyTime*`, `parameterDescriptors`.
     - `note.rs:30`, `:100` : `NOTE_KEY_ORDER`, `NOTE_ROUND_2D` ; les tests `key_order_is_the_js_note_key_order` et
       `encodes_like_the_js_exporter`.
     - `composition.rs:6`, `:26` : `CHORD_QUALITIES`, `SEQUENCES`.
220. **Petites choses.**
     - `#[path = "engine/…"]` (`engine.rs:524-534`), comme au constat 201.
     - `strip_settings.rs:149-150` appelle `reverb_preset` deux fois de suite pour le même nom.
     - `AutoAssign::matching` recalcule `names_for` déjà calculé par `in_kit` (lignes 165 et 176).
     - `session_zone.rs:196` : un `use` dans le corps de `beats_label`.
     - `logic/tests/midi.rs:220-222` : deux premières lignes de doc qui disent la même chose.
     - `dsp/src/strip.rs:540-542` refait la mise en place de `run_keyed` au lieu de l'appeler.

---

## Lot 11

Fichiers : `ui/src/session_song_mouse.rs`, `core/src/chance.rs`, `ui/src/session_roll.rs`, `probe/src/measure.rs`,
`ui/src/song_view.rs`, `app/src/midi_sync.rs`, `ui/src/session_clock.rs`, `ui/src/mcp/renamed.rs`,
`core/src/note_positions.rs`, `core/src/steps.rs`, `engine/examples/render.rs`, `core/src/retrigger_spacing.rs`,
`engine/src/pass/keymap.rs`, `logic/tests/edit_properties.rs`, `core/src/euclidean.rs`, `ui/src/session_stems.rs`,
`dsp/src/strip/curves.rs`, `logic/src/midi/mod.rs`, `xtask/src/audit/graph.rs`, `ui/src/audio_output.rs`,
`dsp/src/synth/cross_mod.rs`, `ui/src/note_drag.rs`, `ui/src/session_song_clip.rs`, `xtask/src/audit.rs`,
`engine/tests/render.rs`, `ui/src/synth_matrix.rs`, `engine/src/pass/song_notes.rs`, `ui/src/session_hints.rs`,
`probe/src/choke.rs`, `probe/src/lib.rs`.

Sans constat : `midi_sync.rs` (ses `static` sont justifiés : le callback audio ne peut pas les recevoir),
`renamed.rs`, `note_positions.rs`, `keymap.rs`, `euclidean.rs`, `midi/mod.rs`, `cross_mod.rs`, `audit.rs`,
`engine/tests/render.rs`, `probe/src/lib.rs`.

### Bugs

221. [corrigé, lot de correction 10] **Une note de hauteur fractionnaire ne se sélectionne pas dans le piano roll.** `roll_note_at`
     (`ui/src/session_roll.rs:195-203`) compare exactement `MIDDLE_C + transpose + pitch == midi`, alors que
     `note_row` (`ui/src/piano_roll.rs:117-119`), qui place la note à l'écran, arrondit. Avec un `transpose` ou un
     `pitch` non entier (fichier, MCP, import MIDI), la note est dessinée sur une rangée mais un clic dessus ne la
     trouve pas : il en ajoute une autre par-dessus (`roll_zone_press`, ligne 321). Entrée, les flèches et le zonage
     passent par la même fonction.
222. [corrigé, lot de correction 6] **`roll_delete_note` peut supprimer une autre note que `n`.** Elle passe `(beat, step, pitch)` à
     `Editor::delete_note` (`logic/src/editor/notes.rs:54`), qui retire la **dernière** note qui y correspond
     (`rposition`). Avec deux notes au même pas et à la même hauteur (collage, fichier), c'est la dernière qui part,
     pas `n`, et l'ajustement de la sélection (`session_roll.rs:262-269`) suppose que `n` a été retirée.
223. [corrigé, lot de correction 5] **Répéter un clip de moins d'une mesure le pose sur lui-même, et le message ment.**
     `repeat_pattern_at_measure` (`logic/src/editor/songs.rs:197-199`) place la copie à
     `floor(start + length_measures)` : un clip de 0,75 mesure à l'indice 2 est copié à l'indice 2, sur l'original,
     pas « right after itself ». `repeat_clip` (`ui/src/session_song_clip.rs:46-49`) recalcule la place au lieu de lire
     `copy.start_measure` : « repeated at measure 3.75 ». Ensuite, deux clips du même motif au même début rendent
     `selected_clip` (lignes 11-14, qui identifie un clip par `(pattern_id, start_measure)`) ambigu : DELETE retire le
     premier, pas forcément la copie sélectionnée.
224. [corrigé, lot de correction 8] **Un `retriggerRate` nul ou négatif est pris sans rien dire.** `RetriggerSpacing::from_json`
     (`core/src/retrigger_spacing.rs:56-58`) accepte toute valeur sous `MAX_NUMBER`. À 0, `repeat_tick`
     (`core/src/pattern_engine.rs:213-216`) empile toutes les répétitions sur le même tick (la note jouée N fois à la
     fois) ; négatif, les répétitions tombent **avant** la note (jouées plus tôt, ou jetées par `push_at` avant le début
     du motif). Aucune `Issue` au chargement, alors que « a value that cannot be read takes its default and the issue
     is shown ».
225. [corrigé, lot de correction 3] **Le couloir Groove a deux unités sous une seule étiquette.** `NoteLanes::groove_beats`
     (`engine/src/pass/song_notes.rs:72-84`) prend la valeur du couloir comme un retard **en temps** sur une piste
     droite, mais comme un **multiplicateur** du groove (`timing_beats` = `timing * amount`) sur une piste swinguée.
     `AutomationTarget::value_label` (`core/src/automation/target.rs:132`) affiche toujours « 0.33 beat ». Et sur une
     piste droite, le retard ne suit pas la grille : en doubles croches (4 pas par temps), 0,25 temps pousse le pas 1
     sur le pas 2, 0,5 au-delà.
226. [corrigé, lot de correction 10] **L'aide de la barre de défilement du morceau décrit un autre geste.** `song_hint` (`ui/src/session_hints.rs:33`)
     dit « click beside the thumb: a page », mais `song_bar_to` (`ui/src/session_song_mouse.rs:323-345`) centre le
     curseur sur le pointeur : un clic au bout de la barre saute à la fin (le test lignes 476-480 le vérifie).
227. [corrigé, lot de correction 10] **Changer de vue pendant un glisser laisse le glisser en cours.** `set_workspace`
     (`ui/src/session_workspace.rs:117-127`) appelle `RollState::release` (`session_roll.rs:70-75`), qui oublie
     `zone_move`, et ne remet pas `song_panel.loop_drag`, `paint` ni `lane_resize`. F4 ou F5 pendant un glisser : les
     mouvements suivants vont encore à `roll_zone_move_to` (`session_panel_input.rs:241`) ou au couloir, dans une vue
     qui ne les montre plus.
228. **L'audit du graphe des crates laisse passer une dépendance écrite en table.** `dependencies`
     (`xtask/src/audit/graph.rs:80-83`) ne reconnaît que les en-têtes `[dependencies]` et `[target.….dependencies]`.
     Une dépendance déclarée `[dependencies.foo]` ou `[target.'cfg(windows)'.dependencies.foo]` donne l'en-tête
     `dependencies.foo`, que rien ne retient : `foo` n'est jamais confronté à la table d'AGENTS.md.

### Règles enfreintes

**Chemin audio**

229. **`dsp/src/strip/curves.rs:49-50` : `tanh` d'une constante à chaque échantillon.** La saturation `Tape` calcule
     `TAPE_BIAS.tanh()` et `1 - bias²` à chaque appel de `shape`, soit deux fois par échantillon dans `saturate`. C'est
     une constante : à calculer une fois (bloc, ou `const` précalculée). Le `match` par échantillon relève du constat 92.

**Erreurs**

230. [corrigé, lot de correction 8] **Des valeurs hors plage acceptées en silence.**
     - `Chance::from_json` (`core/src/chance.rs:41-43`) prend tout nombre sous `MAX_NUMBER` : `150` devient 1,5,
       `-20` devient −0,2. La chance est alors « toujours » ou « jamais » sans `Issue`, et réécrite telle quelle.
     - `engine/examples/render.rs:34-35` jette les `Issue` de la bibliothèque et des kits (`(library, _)`,
       `(kits, _)`), alors qu'il affiche celles des gammes (lignes 40-43).

**Rust moderne**

231. [corrigé, lot de correction 12] **`step_to_beat` mélange division plancher et `%` à la JS.** `core/src/steps.rs:30-33` : `div_euclid` pour le
     temps, `%` (signe du dividende) pour le pas. Pour un pas négatif la paire ne se recompose pas : `(-1, 4)` donne
     `(-1, -1)`, soit −5, et `step_to_tick(-1, 4)` vaut −120 au lieu de −24. La doc l'avoue (« it keeps the sign of
     `step` ») ; c'est « No emulation of another language's numbers ». `rem_euclid` donnerait `(-1, 3)`.

**Réutilisation**

232. [corrigé, lot de correction 12 ; le pic de `engine/examples/render.rs` reste : un exemple de l'engine n'atteint pas la sonde] **Copies.**
     - `NOTE_NAMES` a une 5e copie, locale à `midi_name` (`ui/src/note_drag.rs:52`), qui refait aussi la formule nom +
       octave de `hz_to_note` (`engine/src/analysis.rs:48`). Voir le constat 4.
     - Le pic absolu `fold(0.0, |m, s| m.max(s.abs()))` : `probe/src/measure.rs:343`, `:345`, `:460`, `:469`,
       `probe/src/choke.rs:56` (fonction `peak`, seule nommée), `engine/examples/render.rs:71`.
     - L'interpolation parabolique sur trois points (`a - 2b + c`) : `measure.rs:253-255`, `:274-276`, `:313-315`.
233. **Fonctions qui ne font que transmettre.** `song_view.rs:51-64` : `cell_color`, `major_color`, `line_color`,
     `selected_color` appellent chacune une fonction de `theme` (22 appels). `session_roll.rs:102-104` : `roll_track`
     renvoie `editor_track()`.

**Découplage et constantes**

234. **Modules à deux idées.** `ui/src/note_drag.rs` (« Dragging a note ») porte aussi `MIDI_MIN`, `MIDDLE_C` et
     `midi_name`, que le piano roll, le clavier et les messages importent d'ici ; leur place est `piano_roll.rs`, qui en
     dérive déjà `MIDDLE_C_ROW`. `ui/src/session_clock.rs` a deux `impl Session` et un `use` dans le corps de
     `report_clock_tempo` (lignes 21-22).
235. **Littéraux répétés.**
     - `session_song_mouse.rs:377` : `4 * lines`, les mesures d'un cran de molette.
     - `session_roll.rs:108`, `:211`, `:223` : `4` par défaut, tantôt pas par temps, tantôt temps du motif.
     - `song_view.rs:295` : `14 * self.scale` pour la ligne de titre, à côté de `TEXT_LINE = 12` ; les tests
       (`session_song_mouse.rs:515`, `:583`) refont `14 + 18`.
     - `synth_matrix.rs:108-110`, `:126` : `13 * s` quatre fois ; `LINE_H + 2` trois fois, alors que la doc de
       `LINE_H` dit déjà « with the space under it ».

### Nettoyage

236. **Docs.**
     - `song_double_click` (`session_song_mouse.rs:118-120`) : « while the menu of a clip just clicked is open ». Un
       clic gauche n'ouvre plus de menu ; la fonction n'est appelée que quand une liste est ouverte (`ui.rs:196-199`).
     - `export_stems` (`session_stems.rs:40`) : « Ctrl-less: » ne veut rien dire ; et l'export d'un motif qui ne rend
       rien dit « no playable clip » (ligne 65).
     - `measure.rs:464-466` remet `balance_db` à 0, sa valeur par défaut.
237. **État redondant.** `song_panel.hovered_clip` et `hovered_lane` se déduisent de `hovered`, mis à jour ensemble
     (`session_song_mouse.rs:396-406`). `session_hints.rs:98-99` appelle `bar_at` deux fois. `session_song_mouse.rs:310`
     : `id.unwrap_or_default()` donne `pattern_label("")`.
238. **Petites choses.**
     - Boucles par indice : `measure.rs:91` (`band_levels` parcourt tous les bins pour chaque bande), `:455`, `:461`.
     - `edit_properties.rs` : `command` fait 310 lignes, et `self.below(if in_batch { 54 } else { 56 })` (ligne 193)
       doit suivre à la main le nombre de bras du `match`.
     - `audio_output.rs` : `handed_output` prend un taux `f32` que `HandedOutput` garde en `u32` (`as u32`, ligne 72) ;
       `OutputDevices` (lignes 29-31) sert aussi aux ports MIDI.

---

## Lot 12

Fichiers : `engine/src/pass/song.rs`, `ui/src/session_pointer.rs`, `dsp/src/synth/envelope.rs`, `core/src/groove.rs`,
`probe/tests/shipped.rs`, `dsp/tests/render_cases/mod.rs`, `dsp/src/synth/sources.rs`, `core/src/automation/target.rs`,
`dsp/src/synth/oscillator.rs`, `ui/src/session_scenarios/automation.rs`, `logic/src/compose/learn.rs`,
`ui/src/song_view/automation.rs`, `probe/src/kit_files.rs`, `engine/tests/mapping.rs`.

Sans constat : `session_pointer.rs`, `shipped.rs`, `kit_files.rs`. `oscillator.rs` n'apparaît qu'au constat 244.
Vu en passant : `mapping.rs:47` et `:52` confirment le constat 206 (`"fuzz"` et `"cathedral"` ne sont pas rapportés).
`fm_algorithm` en `f64` (`dsp/src/synth/patch.rs:354-357`) est justifié par sa doc (un LFO le balaie) : pas un
constat.

### Bugs

239. [corrigé, lot de correction 3] **Deux clips voisins du même motif rejouent le même tirage.** `HitsCache` (`engine/src/pass/song.rs:25`) est indexé
     par `(motif, loop_index)`, pas par clip, et `loop_index` se compte depuis le début de **chaque** clip
     (`core/src/song.rs:308-313`). Clip A (motif d'une mesure) à la mesure 0, clip B du même motif à la mesure 1 : à la
     fin de la passe 0, `retain` (lignes 110-114) garde `(p, 0)` parce que B est actif avec `loop_index` 0, et B relit
     les notes de A au lieu d'en tirer d'autres (probabilités, génération). Au deuxième tour du morceau, A et B ont tous
     deux `loop_index` 8 : même chose. Un seul clip de deux mesures, lui, tire deux fois. `repeat_clip` crée justement
     des copies collées à l'original. `ActiveClip::clip` est disponible pour la clé.
240. [corrigé, lot de correction 9] **Un pas que la bibliothèque joue toujours reste interdit après l'apprentissage.** `blend`
     (`logic/src/compose/learn.rs:216-218`) remplace `required` par celui de la leçon quand `share >= 0.5`, mais garde
     `forbidden` (et `accents`) du style écrit. Un pas interdit par le style écrit et joué dans 90 % des mesures tagguées
     devient requis **et** interdit ; `compose/mod.rs:125-129` fait gagner l'interdit (poids 0, `required` faux). La leçon
     est jetée sans rien dire alors que la doc promet « moved toward the library's ».
241. [corrigé, lot de correction 3] **L'enveloppe de filtre à déclin nul donne une pointe d'un échantillon.** `FilterEnvelope::step`
     (`dsp/src/synth/envelope.rs:141-156`) passe en `Decay` en rendant 1,0, et ne traite le déclin qu'au pas suivant :
     avec `decay <= INSTANT`, le premier échantillon ouvre le filtre à fond (`filter_env_amount`), le second le referme.
     `Envelope::step` enchaîne au contraire les segments instantanés dans le même appel (lignes 68-97).

### Règles enfreintes

**Chemin audio**

242. **Deux `exp` par échantillon pour un désaccord qui ne bouge pas.** `frequencies`
     (`dsp/src/synth/sources.rs:21-23`) appelle `cents_ratio` (`exp`, `synth.rs:72-74`) pour chaque oscillateur à chaque
     échantillon. Un patch désaccordé (`osc_detune` `[0, 8, -7]`, le cas de la plupart des presets) paie deux `exp` par
     échantillon et par voix sans modulation. « computed once per block, or when the parameter changes » : le rapport a
     sa place dans `Block`, recalculé seulement si `is_moved(DETUNE_SLOTS[n])`, comme `pitch_env_ratio` (lignes 56-60) le
     fait déjà pour la chute. La ligne 37 refait `cents_ratio(pitch * 1200.0)` à la main.

**Réutilisation**

243. [corrigé, lot de correction 12 ; `core/src/groove.rs:104` garde `rem_euclid` sur un indice entier (`wrap` est pour les `f64`)] **Règles en double.**
     - Le pas de phase d'un oscillateur : `raw_oscillators` (`sources.rs:73`) fait `(f / rate).min(0.49)`, `phase_step`
       (`oscillator.rs:190-192`) borne des deux côtés. Les deux divergent pour une fréquence négative.
     - `rem_euclid` en direct au lieu de `wrap` (AGENTS.md, « Modern Rust ») : `sources.rs:103`, `:184`,
       `core/src/groove.rs:104` ; `sin_lookup` (`oscillator.rs:95`) passe bien par `crate::wrap`.
     - « La première piste de ce nom » : `song_strips` (`pass/song.rs:53`) et `strip_of` (`:150`).
     - `first_step`, `end_step` et `x_of` : `song_view/automation.rs:260-262` et `:290-292`.
     - Le filtre « piste de batterie » : `learn.rs:75`, `:118`, alors que `drum_tracks` (`:124`) existe.
244. [corrigé, lot de correction 8] **`Groove::from_json` borne la vélocité en temps.** `core/src/groove.rs:127-129` accepte tout nombre de valeur
     absolue ≤ `MAX_BEATS` (64) dans les deux tables. Une vélocité de 50 ou un retard de −64 temps (la note jouée 16
     mesures plus tôt) se chargent sans `Issue` ; la doc (ligne 121) dit « within a measure's worth of beats ».

**Nommage et conversions**

245. [corrigé, lot de correction 9] **Swing et groove, deux noms pour une valeur.** `learn.rs:189` et `:227-230` remplissent `Style::swing_amount` avec
     la moyenne des `groove_amount`, quelle que soit la forme du groove ; `swing_resolution` vient de la seule première
     piste (`:190-192`). Une piste « Laid back » à 0,8 donne un style droit (résolution 1) avec un swing de 0,8. Le test
     `transpose_probability_and_swing_controls_…` et son commentaire « the loop tab's swing »
     (`session_scenarios/automation.rs:258`, `:271`) règlent `grooveAmount`.
246. [corrigé, lot de correction 9] **`as usize` sur des valeurs de fichier.** `learn.rs:76`, `:77`, `:92`, `:176`, `:201` : `x.max(0) as usize` sur
     `steps_per_beat`, `beat_count`, `beat`, `step`. AGENTS.md demande `try_from` pour une valeur qui vient d'un fichier.

### Nettoyage

247. **Docs.**
     - `dsp/tests/render_cases/mod.rs:332-336` : la doc de `synth_cases` et son `#[rustfmt::skip]` sont posés sur
       `lfo_routes`, qui a donc deux docs ; `synth_cases` (ligne 344) n'en a aucune. « every web preset » renvoie à la
       version JS.
     - `engine/tests/mapping.rs:1-7` promet « every path of the patch », mais `patch_fields` (lignes 203-259) n'écrit ni
       `osc_width`, `ring`, `is_osc2_synced`, `noise_mode`, `noise_rate`, `filter_slope`, `pitch_env`, `filter_env`,
       `filter2`, `voice_mode`, `glide_seconds`, `unison_*`, `note_velocity`, `note_key`, ni les champs de `SynthLfo`
       autres que la forme et la fréquence, ni `bypass.pitch_env` et `bypass.osc`. Un changement de `synth_patch` sur ces
       champs ne fait pas échouer l'instantané, et aucun autre test d'`engine/tests` ne les lit.
248. **Petites choses.**
     - `pass/song.rs:110-114` : `retain` rappelle `active_clips_at` (qui alloue un `Vec`) pour chaque entrée du cache ; un
       seul appel suffit.
     - `target.rs:131`, `:149` : un couloir Transpose entre 0,49 et 0,5 s'affiche « -0 st » (`round` donne `-0.0`), et
       0,5 « +0 st ».
     - `groove.rs` : deux blocs `impl Groove` (lignes 43 et 139) sans raison ; `to_json` ne fait que transmettre à
       `to_value`.
     - `song_view/automation.rs:265`, `:270` : le paramètre `s` des fermetures masque l'échelle `s`.

---

## Lot 13

Fichiers : `logic/src/compose/mod.rs`, `xtask/src/audit/clippy.rs`, `engine/src/synth_model/matrix_lines.rs`,
`core/src/lib.rs`, `core/tests/json_idempotence.rs`, `engine/src/pass.rs`, `ui/src/session_mcp.rs`,
`probe/src/main.rs`, `core/src/automation.rs`, `dsp/src/synth/retrigger.rs`, `ui/src/synth_spread.rs`,
`core/src/track.rs`, `core/src/note_params.rs`, `dsp/src/synth/pitch_env.rs`, `dsp/src/lib.rs`,
`engine/src/synth_model/choices.rs`, `ui/src/synth_faders.rs`, `ui/src/synth_filters.rs`,
`engine/src/synth_model/power.rs`.

Sans constat : `clippy.rs`, `core/src/lib.rs`, `synth_spread.rs`, `pitch_env.rs`. `automation.rs` et
`json_idempotence.rs` n'apparaissent qu'au constat 258.
Vu en passant : le retrait d'une chanson par MCP (`session_mcp.rs:279-287`) est déjà le constat de la ligne 991-993 ;
`C3_MIDI` (`probe/src/main.rs:67`) est une troisième copie du constat 5 (constat 257) ; `lfo::value` et le chemin
audio de `pitch_env.rs` n'appellent pas de remarque (la chute est par échantillon par nature).

### Bugs

249. [corrigé, lot de correction 11 ; `first_free_line` est la seule règle, pour la liste et pour `add_route`] **Deux définitions de « ligne libre » de la matrice.** `is_matrix_line_used` (`engine/src/synth_model/matrix_lines.rs:11-15`)
     tient une ligne pour occupée dès qu'elle a une source *ou* une cible, et lit une clé absente comme `off` / `NOT`.
     `add_route` (`synth_model.rs:504`) prend au contraire la première ligne dont la source vaut `Some("off")`, sans
     regarder la cible. L'utilisateur choisit une cible sur la ligne libre que l'éditeur liste (source encore `off`) :
     la ligne est « occupée » pour la liste, qui en ouvre une autre ; il touche ensuite l'onde d'un LFO sans route,
     `implicit_enable` appelle `add_route`, qui réécrit cette ligne (cible `filter.freq`, montant 0,5) et perd la cible
     choisie. Une ligne sans clé `source` n'est jamais prise par `add_route`, alors que la liste la dit libre.
250. [corrigé, lot de correction 11 ; la clé n'est plus écrite, et `hydrate` retire celle d'un préréglage plus ancien] **`_resetEnv` est écrit et jamais lu.** `toggle_card` (`engine/src/synth_model/power.rs:67-69`) pose
     `"_resetEnv": true` dans le brouillon quand on rallume l'enveloppe ; aucun code Rust ne lit ni ne retire cette
     clé (seul le test `synth_model.rs:589` la voit). La doc (« the envelope, turned on, is reset ») promet une remise à
     zéro qui n'a pas lieu, et la clé est enregistrée dans le preset (`put_synth`) pour de bon : un reste de la version
     JS.
251. [corrigé, lot de correction 3] **Un relâchement à l'instant 0 n'est jamais pris.** `SynthVoice::is_released` (`dsp/src/synth.rs:392`) teste
     `release_time > 0.0` parce que « pas de relâchement » s'écrit `-1.0` (lignes 241, `retrigger.rs:31`). Or l'horloge
     du moteur part de 0 (`engine.rs:198`, `seconds` ligne 496) : à l'export, deux notes de synthé au pas 0 de deux
     pistes d'un même groupe de choke (ou d'une piste mono) font `release_at(0.0)` sur la première
     (`engine/render.rs:212`, `:249`), ce qui *remplace* son relâchement prévu (`:261`) par un relâchement ignoré : la
     voix coupée tient sur son sustain jusqu'à ce qu'on la vole, au lieu de s'arrêter.
252. **`probe choke` ignore `--presets` et le `kits.json` de `--kits`.** `run_choke` (`probe/src/main.rs:423`, `:438`)
     appelle `in_checkout(KITS_FILE, "--kits")` et `in_checkout(PRESETS_FILE, "--presets")` sans lire
     `options.presets` : hors du dépôt, le message d'erreur demande de « give --presets », option acceptée par
     `parse_options` puis jetée ; avec `--kits <dossier>`, les échantillons viennent de ce dossier mais leur
     description (`kits.json`) reste celle du dépôt.

### Règles enfreintes

**Rust moderne (absence, choix, conversions)**

253. **Valeurs sentinelles au lieu d'un `Option` ou d'un `enum`.**
     - `Track::compose_seed` (`core/src/track.rs:94`) : un `f64` dont 0 veut dire « pas de graine », testé `>= 1.0`
       (`compose/mod.rs:291`, `generate/auto_mode.rs:32`) ; la graine est un entier (1–9999) mais passe par
       `as u64` (`compose/mod.rs:292`).
     - `Track::auto_density` (`track.rs:80`) : −1 pour « auto », testé `>= 0.0` (`auto_mode.rs:251`).
     - `Track::filter_slope` (`track.rs:104`) : un choix (12 ou 24 dB) gardé en `f64`.
     - `SynthVoice::release_time` (`dsp/src/synth.rs:191`, `:241`, `retrigger.rs:31`) : −1,0 pour « non relâchée »,
       d'où le constat 251. Un `Option<f64>` ne coûte rien sur ce chemin.
254. [corrigé, lot de correction 9] **`as` sur des valeurs de fichier ou d'utilisateur.** `compose/mod.rs:107`, `:140`, `:145`, `:147`, `:185`,
     `:232`, `:237` (`x.max(0) as usize` sur `steps_per_beat`, `beat_count`, `beat`, `step`), comme le constat 246 pour
     `learn.rs`. `probe/src/main.rs:139` et `:141` : `--steps-per-beat 2.5` devient 2 et `--rate 44100.7` 44100 sans
     rien dire (AGENTS.md, « Errors » : une valeur changée est visible ou refusée).
255. [corrigé, lot de correction 11] **`dyn` et drapeau booléen.**
     - `lfo: &dyn Fn(&str) -> Option<f64>` (`ui/src/synth_faders.rs:50` et quatre autres signatures de l'UI synthé) :
       une fermeture passée à une fonction, cas d'un générique (`impl Fn`), pas d'un ensemble ouvert de types.
     - `synth_settings(args, required: bool)` (`ui/src/session_mcp.rs:457`) : le booléen bascule deux comportements
       (absent permis ou non, vide permis ou non).

**Réutilisation et constantes**

256. [corrigé, lot de correction 11 ; `ON_BEAT`, `MATRIX_SOURCE_OFF`, `MATRIX_TARGET_OFF`, `SYNC_OFF`] **Littéraux répétés.**
     - Le seuil « sur un temps » 0,7 : `meter.rs:16` le donne, `compose/mod.rs:124` et `:218` le testent en dur.
     - `"off"` et `"NOT"`, la source et la cible d'une ligne de matrice vide : `synth_model.rs:53-54`, `:447`, `:485`,
       `:504`, `matrix_lines.rs:12-14` (et `"off"` pour la synchro d'un LFO, `power.rs:45`, `choices.rs:14`). C'est
       cette dispersion qui laisse diverger les deux règles du constat 249.
257. [corrigé, lot de correction 12 ; `CHOICE_PATHS` reste écrit à la main, vérifié ligne à ligne contre `MATRIX_SIZE` par un test] **Règles en double.**
     - `C3_MIDI` (`probe/src/main.rs:67`) : troisième copie de « C3 = 48 » (constat 5).
     - `Id::SynthField(fi as u16)` : `synth_filters.rs:32`, `synth_matrix.rs:100`, `synth_view.rs:568`, `:571` ; une
       conversion qui se répète passe par une fonction nommée (AGENTS.md, « Modern Rust »). Le `as u16` tronque sans
       le dire.
     - `CHOICE_PATHS` (`engine/src/synth_model/choices.rs:31-69`) écrit à la main les 22 chemins `matrix.sourceN` /
       `matrix.targetN` que `is_matrix_line` (ligne 72) tire de `MATRIX_SIZE` ; seule la longueur est vérifiée : un
       `MATRIX_SIZE` changé oblige à réécrire la table, dans le bon ordre.
     - `Hit::groove_beats` (`core/src/note_params.rs:24`) ne prend pas de quantité, `grooved` (ligne 30) si : d'où
       `song_notes.rs:81`, qui refait `timing_beats(step, amount)` à côté.
     - Les tests de l'UI synthé recopient la même fermeture `rect(path)` (`synth_filters.rs:76-79`,
       `synth_column.rs:116`, `:140`, `synth_family.rs:229`, `:277`) au lieu d'un assistant de test partagé.

### Nettoyage

258. **Docs.**
     - `core/src/track.rs:298-300` : la doc de `is_setting` est posée sur `auto_hit_amount`, qui a donc trois phrases ;
       `is_setting` (ligne 316) n'en a aucune.
     - `track.rs:17-19`, `:162`, `:228`, `:298` : `TRACK_DEFAULTS` et `TRACK_VALUE_RANGES` sont des noms de la version
       JS ; rien ne s'appelle ainsi en Rust.
     - `core/src/automation.rs:2` : « along an song ».
     - `core/tests/json_idempotence.rs:187` : `swingAmount` est rangé dans `TRACK_WEB_KEYS`, alors que c'est l'ancien
       nom d'une version précédente (AGENTS.md, « Files »).
259. **Petites choses.**
     - `compose/mod.rs:268` : `part.clone()` inutile, `part_for` n'emprunte que le style ; les lignes 85-88 et 271-273
       refont la même suite sonde → `steps` → `Settings`.
     - `engine/src/pass.rs:157-166` : la valeur du LFO de transposition est calculée deux fois par note
       (`pitch_lfo_ratio` et `midi_note`) ; `build_preview` (lignes 357-366) écrit l'`Event` à la main au lieu
       d'`event_for` ; des `use` au milieu du module de tests (lignes 406-408).
     - `session_mcp.rs:77-84` : `undo` / `redo` testés deux fois ; `mcp_kit_added` (ligne 438) et `exported`
       (ligne 496) rendent un `Result` toujours `Ok`.
     - `synth_faders.rs:67-68` : `tip` redécoupe le chemin que `fader` vient de découper.
     - `choices.rs:75` : `is_matrix_line` alloue une `String` par ligne pour comparer un numéro.
     - `probe/src/main.rs:184` : `wav_files` retrie toute la liste accumulée à chaque dossier parcouru.
     - `#[must_use]` manque sur `playback_pan` et `playback_ratio` (`note_params.rs:9`, `:18`) et sur `clamped`
       (`dsp/src/lib.rs:54`), qui ne font que calculer.

---

## Lot 14

Fichiers : `ui/src/assign_tests/data.rs`, `ui/src/synth_column.rs`, `ui/src/font.rs`, `ui/src/session_synth_matrix.rs`,
`ui/src/synth_strip.rs`, `ui/src/synth_paint.rs`, `ui/src/synth_rows.rs`, `engine/src/synth_model/{extras,preview,filter_curve}.rs`,
`ui/src/synth_cells.rs`, `logic/src/generate/auto_mode.rs`, `ui/src/synth_family.rs`, `dsp/src/synth/modulation.rs`,
`ui/src/theme.rs`, `logic/tests/generators.rs`, `ui/src/mcp/catalog.rs`, `dsp/src/synth/filter2.rs`, `ui/src/synth_bar.rs`.

Sans constat : `assign_tests/data.rs` (table littérale, cohérente avec `assets/kits/` et `kits.json`), `synth_rows.rs`,
`synth_paint.rs`, `modulation.rs`. `filter2.rs` n'apparaît qu'au constat 262.

### Bugs

260. [corrigé, lot de correction 11] **La bande de l'LFO sur la courbe du filtre glisse avec l'LFO, et n'a pas la bonne largeur.** `filter_now`
     (`engine/src/synth_model/filter_curve.rs:165-178`) calcule la bande autour de `fc` *déjà modulé* à `time` : au lieu
     de la plage balayée, fixe (base ± D), l'éditeur dessine base + m(t) ± D, qui bouge avec l'LFO et va jusqu'à
     base ± 2D aux crêtes. Sa demi-largeur est `max |amount| × 1000.0` alors que `lfo_mod_on` *additionne* les routes :
     deux lignes à 0,5 vers `filter.freq` balaient ±1 000 Hz, la bande en montre ±500. Le `1000.0` est l'excursion de
     `Slot::Filter` (`dsp/src/synth/modulation.rs:267`), que `lfo_scale("filter.freq")` donne déjà.
261. [corrigé, lot de correction 11 ; le scope appelle `saturate` et `fm_frequencies` de la voix] **Le scope ne sonne pas comme la voix.** `scope` (`engine/src/synth_model/preview.rs:192-195`) sature par
     `x·(1 + drive·3,0) / (1 + |·|·0,5)`, drive non borné ; la voix (`dsp/src/synth.rs:429-433`) par `3,5` et `0,6`,
     drive borné à 0–1 : l'écran montre une autre distorsion que celle qu'on entend. L'algorithme FM est tronqué
     (`fm_algo as i64`, ligne 179) là où la voix l'arrondit (`synth/sources.rs:29`) : un algorithme 2,6 est le 2 à
     l'écran, le 3 au son. Ce sont deux copies de la voix (constat 264) qui ont divergé.
262. [corrigé, lot de correction 3] **Les Q de 20 à 24 ne changent que la courbe.** Les boutons `filter.Q`, `noise.filterQ` (`synth_model.rs:96`,
     `:106`), `filter2.Q` (`synth_model/extras.rs:74`), la courbe (`Q_RANGE`, `filter_curve.rs:18`) et l'excursion de la
     matrice (`modulation.rs:279`, `:284`) vont à 24 ; le DSP borne à 20, en littéral, à cinq endroits (`synth.rs:133`,
     `:172`, `:561`, `synth/filter2.rs:29`, `synth/sources.rs:235`). Le dernier sixième de la course du bouton change le
     dessin et le preset enregistré, pas le son.

### Règles

263. **`_toolbarAuto` : deux booléens pour un état, et une clé de la version JS écrite dans les fichiers.**
     `is_auto_on` (`logic/src/generate/auto_mode.rs:54-56`) lit `auto_mode || _toolbarAuto` ; `run_loop`, `plays_auto`
     (lignes 280, 291) et les libellés d'annulation (`logic/src/editor/generation.rs:142`, `:159`, `:205`) ne lisent que
     `auto_mode`. Une piste dont `autoMode` passe à `false` par `updateTrack` (MCP) garde `_toolbarAuto` : le ♫ reste
     allumé sans que rien ne se régénère, et le premier appui sur AUTO (`toggle_auto`, ligne 21) l'*éteint*. La clé à
     tiret bas part dans la bibliothèque (rien ne filtre les clés `_`), comme `_resetEnv` (constat 250). « A choice is an
     enum, not a bool pair » (AGENTS.md, « Modern Rust »).
264. [corrigé, lot de correction 11] **L'aperçu du synthé recopie les règles de la voix.**
     - `fm_increments` (`preview.rs:116-133`) réécrit `FM_ROUTINGS` (`dsp/src/synth/oscillator.rs:52-58`) en `match` ;
       la saturation du scope réécrit celle de `synth.rs:432-433` (constat 261).
     - `filter_curve.rs:175-176` : `1000.0`, l'excursion de `modulation.rs:267` (constat 260). `Q_RANGE` (ligne 18)
       redit les metas ; `filter_now` (lignes 159-164) redit `DEFAULTS` (`"lowpass"`, `400.0`, `1.0`, `12.0` ;
       `synth_model.rs:36`), comme le gain par défaut du scope (`preview.rs:158`).
     - `EXTRA_METAS[0]` (`preview.rs:146`) et `EXTRA_METAS[5]` (`extras.rs:83`) : un indice en dur dans une table ; une
       meta ajoutée devant change en silence la plage de largeur du scope et l'assertion.
     - `implicit_enable_extra` écrit `"bypassFilterEnv"` et `"bypassFilter2"` en littéral (`extras.rs:155`, `:163`),
       alors que `implicit_enable` passe par `BYPASS_FLAGS` (`synth_model.rs:423` ; `power.rs:18`, `:25`) ; la liste
       `["type", "freq", "Q"]` (`extras.rs:161`) redit les clés de `filter2_defaults` (lignes 126-128).
265. [corrigé, lot de correction 12] **Catalogue MCP : des limites écrites à la main.** Le texte `TOOLS` donne le tempo 20–300 trois fois
     (`ui/src/mcp/catalog.rs:78`, `:136`, `:160`) sans lien avec `MIN_BPM` / `MAX_BPM` (`core/src/song.rs:19-20`) ni test,
     alors que les mesures et les boucles en ont un (`the_length_limits_are_the_program_s`) ; « eleven lines » (ligne 121)
     est `MATRIX_SIZE`. `add_properties` (lignes 400-410) rend la main sans rien dire quand le chemin manque : un
     paramètre renommé dans `TOOLS` perd ses réglages, et seuls ceux d'`updateTrack` sont testés.
266. [corrigé, lot de correction 11 ; `random_track` ne prenait déjà plus de `dyn FnMut` ; `scales()` reste écrite une fois dans `probe/tests/shipped.rs`, une autre caisse, et `styles()` dans `logic/src/editor/tests.rs`, un test unitaire : lot 18] **UI du synthé et générateurs : petites règles.**
     - `pub` par habitude : `synth_matrix_bar_press` (`session_synth_matrix.rs:30`, appelée par `ui.rs:244` seulement),
       `STRIP_GAP` et `tip` (`synth_strip.rs:20`, `:97`, lus dans la caisse seulement), les champs `pub` de `Cell`
       (`synth_cells.rs:55-58`), type `pub(crate)`.
     - `Id::SynthPower(gi as u8)` (`synth_cells.rs:88`) : la troncature du constat 257, pour un autre identifiant.
     - `TEXT_H = 8` (`synth_cells.rs:42`) redit `font::SIZE` ; la règle « fader : `FADER_W`, sinon `knob_width` » est
       écrite deux fois (lignes 170, 177), la fermeture `min_w` aussi (`synth_family.rs:100`, `:146`).
     - `"autoGen"` en littéral deux fois (`auto_mode.rs:273`, `:291`) ; `random_track` prend un `&mut dyn FnMut`
       (ligne 164) là où un générique suffit (« Modern Rust »).
     - Tests de `logic` : `styles()` réécrite quatre fois (`tests/compose.rs:15`, `tests/edit_properties.rs:32`,
       `tests/generators.rs:64`, `src/editor/tests.rs:340`), `scales()` deux (`generators.rs:58`,
       `probe/tests/shipped.rs:75`), au lieu d'un assistant partagé.
     - `font.rs:92` : un `static` `OnceLock` (et des glyphes `Box::leak`) sans le `// audit: allow(globals)` que
       `theme.rs:173` porte pour le sien.

### Nettoyage

267. **Docs.**
     - `ui/src/theme.rs:2` : « six neon accents », il y en a sept (lignes 268-274) ; « each accent has one meaning »,
       mais `TAKEN_BACK` et `GENERATED` sont tous deux `ORANGE` (lignes 296, 299) ; `note` dit « from a quarter of the way »,
       le code part de 0,35 (ligne 333) ; ligne 46, « the web version's three ».
     - `font.rs:31-34` : la doc du groupe de symboles et celle de `REGENERATE` se fondent en une seule.
     - `auto_mode.rs` : des noms de la version JS dans les docs (`MELODIC_GEN_PRESETS` ligne 115,
       `RandomGenerator.generateRandom` ligne 162, `SECTION_DENSITY` ligne 198), comme au constat 258.
     - `synth_column.rs:130` : le test s'appelle `…_two_columns_of_controls`, le bruit en a trois (ligne 11) sur deux lignes.
268. **Petites choses.**
     - `implicit_enable` rend les chemins changés, que seuls les tests lisent (`session_mcp.rs:233`, `session_synth.rs:303`
       les jettent) ; la liste omet d'ailleurs les drapeaux de bypass qu'elle écrit (`extras.rs:155`, `:163` ;
       `synth_model.rs:424`, `:429`).
     - `synth_family.rs:160-161` : `width` est calculé puis `width.unwrap_or_else(|| min_w(plot))` : `next` vaut toujours
       `left + min_w(plot)`.
     - `preview::envelope` (`preview.rs:213`) reconstruit `defaults()` à chaque image ; la suite
       `number` → `extra_value` → défaut est écrite là (ligne 216) et dans `value_tip` (`synth_cells.rs:196-197`).
     - `field_tip` (`synth_cells.rs:206-218`) rend toujours `Some`.
     - `filters_response` (`filter_curve.rs:144`) divise par `points` sans garde (0/0 pour `points == 0` ; seul appel : 200).
     - `WAVE_LABELS` (`synth_strip.rs:22`) suit l'ordre de `WAVES` à la main : la longueur est vérifiée par le type, pas
       l'ordre.

---

## Lot 15

Fichiers : `engine/src/synth_model.rs`, `ui/src/font/symbols.rs`, `ui/build.rs`, `ui/src/synth_view.rs`, `ui/src/lib.rs`,
`ui/src/editors/{kit,mod,note}.rs`, `ui/src/session_{cartridge,pattern_info,pattern_tags,synth_tags,wave_drag,generate}.rs`,
`logic/src/generate/structure.rs`, `ui/src/panel/entry.rs`, `ui/src/session_scenarios/cartridges.rs`, `ui/src/view/header.rs`,
`logic/src/editor/generation.rs`, `ui/src/session_{panel_keys,header,commands}.rs`.

Sans constat : `symbols.rs`, `build.rs`, `lib.rs`, `editors/mod.rs`, `panel/entry.rs`, `session_cartridge.rs`,
`session_synth_tags.rs`, `session_panel_keys.rs` (à un détail près, constat 278), `cartridges.rs`.

### Bugs

269. [corrigé, lot de correction 2] **Un nom de carte non ASCII fait paniquer l'éditeur de synthé.** `group_label` (`engine/src/synth_model.rs:270`)
     coupe `g[..3]` en octets : pour une clé dont le troisième octet tombe au milieu d'un caractère (`"ééé"`), le
     découpage panique. Or toute clé objet d'un preset devient une carte (`groups`, lignes 358-364 ; le test
     `the_sub_and_the_filter_env_amount_show_in_other_cards` le vérifie avec `"extra"`), et le preset vient tel quel d'un
     fichier (`session_synth.rs:182`) : ouvrir un tel preset plante l'interface au dessin (`synth_cells.rs:90`).
     `g.get(..3)` ou `strip_prefix` suffit.

### Règles

270. [corrigé, lot de correction 8] **Le dossier des projets est relu à chaque image, et son erreur est tue.** `menu_state` (`ui/src/session_commands.rs:100-104`)
     appelle `store::list_projects` (un `read_dir`) ; `menus()` est appelé à chaque dessin (`session_draw.rs:149`), à chaque
     clic et à chaque survol d'un menu ouvert (`ui.rs:207`, `:335`, `ui/key_input.rs`). Des E/S sur le fil de l'UI à chaque
     image, et `is_ok_and` change un dossier illisible (droits) en « aucun projet » : *Load project* est grisé sans un mot
     (« Errors » : pas de `.ok()` qui fait d'une erreur d'E/S un « rien »).
271. [corrigé, lot de correction 11] **L'éditeur de synthé redit le modèle.**
     - `field_kind` (`ui/src/synth_view.rs:100-154`) tient sa propre table « chemin → liste » à côté de `model::choices`
       (`engine/src/synth_model/choices.rs:79-93`) : deux tables à garder d'accord, l'une dans l'UI (« Decoupling » : l'UI
       appelle la logique, ne la réécrit pas).
     - `FM_ALGORITHMS` (`synth_view.rs:158`) est une troisième copie des routages FM (après `FM_ROUTINGS` et `fm_increments`,
       constat 264) ; ses 5 lignes suivent à la main le maximum 4 de `fm.algo` (`synth_model.rs:108`).
     - `Id::SynthField(fi as u16)` (`synth_view.rs:568`, `:571`) : la troncature du constat 257.
272. [corrigé, lot de correction 11 ; `BYPASS_FLAGS` vit dans `synth_preset`] **Les drapeaux de bypass écrits en quatre endroits.** `BYPASS_FLAGS` (`engine/src/synth_model/power.rs:12-23`), `LFOS`
     (`synth_model.rs:477-478`), les littéraux d'`implicit_enable` (`"bypassFm"`, `"bypassNoise"`, `"bypassModEnv"`, lignes
     429, 436, 461) et `bypass_flags` (`synth_preset.rs:428-434`). Dans `implicit_enable`, les quantités d'allumage `0.3` et `0.15`
     (lignes 428, 435) sont en littéral à côté de la constante `IMPLICIT_GAIN`. Prolonge le constat 264.
273. [corrigé, lot de correction 9] **Génération côté session : des règles recopiées.**
     - Le libellé du style du pattern : `pattern_style_label` existe (`ui/src/session_generate.rs:57-60`) et est réécrit
       aux lignes 135-136 et 162-163.
     - `choose_style` tire un indice à la main (lignes 27-28) là où `Rng::pick` (`core/src/rng.rs:71`) le fait.
     - `MelodicKind` → famille (Bass, Piano) et nom (« bass », « chords ») : `logic/src/editor/generation.rs:200-203`,
       `session_commands.rs:46-48`, `session_generate.rs:156-160`.
     - Une macro, de sa clé à son libellé ou sa valeur, par un `match` dont le `_` est la variation
       (`generation.rs:88-92`, `ui/src/session_header.rs:219-223`) ; sa plage 0–100 deux fois (`generation.rs:86`,
       `session_header.rs:224`) ; les 12 tonalités deux fois (`generation.rs:114`, `session_header.rs:53`).
     - « select a track first » deux fois (`session_generate.rs:116`, `:195`).
274. [corrigé, lot de correction 7] **Une quatrième façon de nommer un pattern sans nom.** `format!("Pattern {i}")`, en cinq endroits
     (`session_pattern_info.rs:19`, `session_pattern_tags.rs:61`, `session_header.rs:132`, `session_song.rs:247`, `:361`) :
     la liste de l'en-tête dit « Pattern 3 » là où la vue du morceau donne l'id. Prolonge le constat 87.
275. **Le « look matériel » recopié entre l'éditeur de note et l'en-tête.** `KNOB_W = 46` (`ui/src/editors/note.rs:29`,
     `ui/src/view/header.rs:75`), la marge 6 et l'écart 4 sous le titre (`note.rs:23`, `:26` ; `header.rs:62`, `:67`), la
     règle « colonne de bouton : `KNOB_W` ou son libellé + 4 » (`note.rs:55`, `header.rs:166`), le `y` du titre d'une carte
     (`note.rs:118`, `session_header.rs:103`). Dans `note.rs`, la répartition `extra * (i + 1) / n - extra * i / n` est écrite
     deux fois (lignes 114, 136) et `note.field(key)…unwrap_or(p.min)` trois (lignes 166, 179, 206).
276. **Petites règles.**
     - `Structure::element` (`logic/src/generate/structure.rs:121-127`) rend une section `"unknown"` numéro 0 pour une forme
       vide au lieu d'un `Option` (« Modern Rust ») ; `"natural minor"` en littéral (ligne 45).
     - `song_button(&str)` (`session_song.rs:333`) aiguille sur `"new"`, `"delete"`, `"save"`… (`session_commands.rs:240-248`),
       avec un `_ => {}` : une faute de frappe ne fait rien, sans erreur. « A choice is an enum. »
     - `toggle_lock` (`session_generate.rs:108-111`) prend `editor_track`, qui retombe sur la piste 0, alors que sa doc, le menu
       (`menu/build.rs:214`, grisé sans piste focalisée) et `toggle_auto` parlent de la piste focalisée ; le test
       `session_panel.rs:656` repose sur ce repli.
     - `editors/kit.rs:31`, `:68`, `:99` : un `_` qui vaut le dernier cas (decay, hold, gate) ; un `SampleField` ajouté aux
       tables s'y montrerait sous un autre nom sans que le compilateur le dise.

### Nettoyage

277. **Docs et taille.**
     - Des noms de la version JS : `SYNTH_GROUP_DEFAULTS`, `SYNTH_PARAM_META`, `SYNTH_LFO_TARGETS`, `SYNTH_GROUP_ORDER`,
       `SYNTH_GROUP_LABELS` (`synth_model.rs:31`, `:61`, `:182`, `:209`, `:253`), `CARD_BYPASS_FLAGS` (`power.rs:11`),
       `NOTE_DEFAULTS` (`note.rs:17`), `randomScale` et `SongStructure#resolveHarmony` (`structure.rs:35`, `:40`),
       `MidiImportService.importFile` (`generation.rs:214`), comme aux constats 258 et 267.
     - `synth_view.rs` (~580 lignes hors tests) et `synth_model.rs` (~530) dépassent les 500 ; le premier test de
       `synth_model.rs` (ligne 536) précède le `use super::*;`.
278. **Petites choses.**
     - `defaults()` (`synth_model.rs:48`) reparse son JSON à chaque appel, dont `fields` pour chaque carte à chaque
       construction de l'éditeur (comme `preview::envelope`, constat 268).
     - `wave_at` (`session_wave_drag.rs:55`) construit toute la mise en page avant de regarder la forme d'onde de l'éditeur de
       kit, à chaque mouvement du pointeur (`is_over_wave_handle`).
     - `after_delete` (`synth_model.rs:526-530`) : quand `index + 1 < len`, `next == index` et le test `keys[next] == deleted`
       est toujours vrai ; la fonction se réduit à « le suivant, sinon le précédent ».
     - `shown` (`synth_view.rs:362`) n'est que `groups.iter().enumerate()` recueilli dans un `Vec`.
     - `dropdown.step(isize::MIN / 2)` pour Home et End (`session_panel_keys.rs:63-64`).
     - `commit_pattern_info` sans nom ni renommage : libellé d'annulation `Edit pattern info ""` (`session_pattern_info.rs:46`).
     - `views: [grid, roll, song, synth, mixer, kit_view]` (`header.rs:242`) suit l'ordre de `ViewButton::ALL` à la main.

---

## Lot 16

Fichiers : `ui/src/control_help.rs`, `ui/src/editors/{values,tables}.rs`, `ui/src/menu.rs`, `ui/src/canvas.rs`,
`logic/src/generate/{mod,auto}.rs`, `ui/src/session_lane.rs`, `ui/src/view/kit.rs`, `ui/src/session_panel_input.rs`,
`logic/src/editor/tests.rs`.

Sans constat : `editor/tests.rs` (à un détail près, constat 290).

### Bugs

279. [corrigé, lot de correction 10] **Une lettre au clavier s'arrête sur une commande grisée du menu.** `Open::jump` (`ui/src/menu.rs:324-335`) prend le
     premier libellé qui commence par la lettre sans regarder `runnable()`, alors que `Open::step` (lignes 309-320) et
     `Open::new` sautent les lignes grisées : après une lettre (`ui/key_input.rs:143`), Entrée ne fait rien
     (`command` rend `None`) et la surbrillance est sur une ligne qu'aucune flèche n'atteint. Au passage,
     `letter.to_ascii_lowercase()` contre `label.to_lowercase()` : une lettre non ASCII en capitale ne trouve rien.
280. [corrigé, lot de correction 8] **Une gamme vide dans le fichier ne se lit pas pareil partout.** `pattern_harmony` (`logic/src/generate/auto.rs:129-130`)
     relit `autoKeyOffset` et `autoScale` à la main au lieu d'appeler `pattern_key` et `pattern_scale` (lignes 441-450) ;
     seule la seconde écarte `""`. Un pattern dont le fichier porte `"autoScale": ""` joue ses lignes dans
     `Harmony { scale: Some("") }`, que `Generator::scale_steps` (`generate/mod.rs:239-241`) change en majeur, alors que
     `pattern_scale` dit « pas de gamme propre » (celle de la section) et que l'en-tête l'affiche ainsi.

### Règles

281. **Les listes de types d'effet recopiées dans l'UI.** `track_select_options` (`ui/src/editors/tables.rs:146-151`)
     écrit `["room", "hall", "plate", "spring", "gated"]`, `["slap", "tape", "pingpong"]` et `["soft", "hard", "tape"]`
     en littéral, alors que `DelayType::ALL` (`core/src/effect_types.rs:84-93`) existe et que les réverbes sont les cas de
     `strip_settings.rs:45` ; les filtres passent par `FILTER_TYPES` du moteur à côté de `FilterType::ALL` du cœur.
     `FILTER_ICONS` (ligne 122) suit l'ordre de `FILTER_TYPES` à la main. `DEFAULT_DECAY = 500.0` (ligne 276) recopie
     `engine::kit::DEFAULT_DECAY_MS`, quand `DEFAULT_ATTACK` (ligne 509) reprend la constante du moteur.
282. **Les plages des réglages de piste écrites deux fois.** `LFO_TARGETS` (`tables.rs:194-200`) redonne les plages de
     `FX_KNOBS` (cutoff 20–20 000, Q 0,707–18,707, lignes 251-252) et de `KNOB_BAR` (volume, pan, transpose −24–24,
     lignes 269-271) : une règle qui doit rester la même, en deux endroits. `composeSeed` va jusqu'à `9999.0` (ligne 323)
     quand `regenerate_track` tire `1 + floor(draw * 9998)` (`auto_mode.rs:37`) : deux littéraux pour une borne.
283. **Deux noms pour un réglage.** `hitVariation` / `autoHitVariation` est « Spot Variation » sur le curseur
     (`tables.rs:280`, `:294`) et « Hit variation » dans son info-bulle (`control_help.rs:233`) ;
     `composeHitsPerMeasure` est « Measure Hits » d'un côté (`tables.rs:317`), « Hits per measure » de l'autre
     (`control_help.rs:253`). « Naming » : un concept, un nom.
284. **Des choix en entier ou en chaîne.**
     - `Id::Mode(u8)` (`panel.rs:250`) : `0` motif, le reste morceau (`control_help.rs:91-92`,
       `session_panel_edit.rs:471` : `i == 1`), là où `PlayMode` existe.
     - `Id::MixerToggle(usize, &str)` : `"mute"`, et tout autre texte est « Solo » (`control_help.rs:96-97`).
     - `Id::KitText("info")` (`control_help.rs:76`) recopie la valeur de `KIT_TITLE` (`session_kit.rs:400`) au lieu de la
       constante.
     - `fx_help(u8)` (`control_help.rs:125-135`) nomme les effets par leur rang `0..5`, à côté des `label` de `FX_DEFS`
       (« Reverb », « Delay »…) : deux listes dans le même ordre.
     - `fx_label` (`tables.rs:256-265`) : `_ => "Type"`, une clé inconnue s'affiche « Type ».
     - `MenuState::generation: [bool; 3]` (`menu.rs:249`) : drums, bass, chords par leur indice.
285. [corrigé, lot de correction 10] **L'arpège : une règle de la gamme recopiée, deux lectures.**
     - `arp_state` (`ui/src/editors/values.rs:151-161`) refait `steps[i % n] + (i / n) * 12`, la formule de
       `ScaleList::intervals` (`core/src/scales.rs:70-74`) ; comparer à `scales.intervals(name, len)` suffit, et la règle
       est à sa place dans le cœur (« Decoupling » : l'UI ne réécrit pas la logique).
     - `note_tooltip` (lignes 225-232) lit un `arp` en tableau comme en objet, `arp_state` (ligne 139) seulement en
       objet : un arpège en tableau est montré dans la bulle et vaut « range 0 » dans l'éditeur.
     - `"major"`, `"up"` et `"sine"` en littéral (lignes 67, 140, 142-143, 150, 179) ; `note.velocity != 0.8` (ligne 213)
       à côté de `Note::default().retrigger_fade` (ligne 252) pour le même usage.
286. **La mise en page de la grille reconstruite à la main.** `grid_hover` et `draw_tooltip`
     (`ui/src/session_panel_input.rs:316-331`, `:403-416`) refont `Layout::new(...)` avec ses sept arguments et les mêmes
     conditions (vue grille, éditeur de kit fermé) que `Session::grid_layout` (`session_grid.rs:74-89`). Dans
     `session_lane.rs`, `start_beat * spb + step` est écrit trois fois (lignes 126, 148, 194).
287. **Des fonctions en double.**
     - `Canvas::tint_rect` et `Canvas::shade_rect` (`ui/src/canvas.rs:49-55`, `:76-82`) ont le même corps.
     - `fit_start` (`ui/src/view/kit.rs:376-378`) est `canvas::fit` (`canvas.rs:304-306`) ; `fit_end` (lignes 382-390) a une
       autre copie dans `picker.rs:395`, avec un calcul différent de la place (`room.saturating_sub(3)` contre
       `count - room + 3`).
     - `snap` (`session_lane.rs:244`) arrondit à deux décimales à la main, ce que fait `num::round2`.
     - `lane_default` (`session_lane.rs:220`) : `Note::default().field(key)…unwrap_or(prop.min)`, la quatrième copie du
       constat 275.
     - `Generator::scale_steps` (`logic/src/generate/mod.rs:240`) écrit la gamme majeure en littéral à côté de
       `core::scales::MAJOR`.
288. [corrigé, lot de correction 9] **Génération : des règles recopiées.**
     - `generate_pattern` et `restyle_pattern` (`generate/auto.rs:318-333`, `:384-387`, `:413-420`) résolvent le style,
       la tonalité et la gamme chacun à sa façon ; le premier `match` sur le nom du style est identique aux deux endroits.
     - `random_style_name` (ligne 94) et `melodic_variant` (ligne 188) tirent un indice à la main, comme `pick`
       (`generate/mod.rs:79-85`) le fait déjà dans le même module (constat 273).
     - `Track::new(name, …, 4)` : 4 pas par temps d'une piste mélodique en littéral trois fois (lignes 348, 370, 407) ;
       `"BASS"` et `"PIANO"` (ligne 179), `bass.volume = 0.5` (ligne 374).
     - `Generator::contour` (`generate/mod.rs:370-371`) : `(index - 1 + n) % n`, le `((x % n) + n) % n` qu'« Modern
       Rust » écarte (`rem_euclid`).
     - `AutoGenerator` a ses champs `pub` (`scales`, `styles`, `rnd`, `tempo`, lignes 46-54).
289. **Des noms de la version JS.** `localeCompare` (`values.rs:319-322`), `NoteCommands.addNote` et `BaseGenerator`
     (`generate/mod.rs:87`, `:175`), `context.accent` (ligne 130), `generatePattern` (`auto.rs:310`),
     `PointerSection.onMouseOver` (`session_panel_input.rs:383`), comme aux constats 258, 267 et 277.

### Nettoyage

290. **Docs.**
     - `canvas.rs:3-4` : « in the system's monospace font », alors que la police est intégrée et que les polices du
       système ne sont jamais lues ; la doc de `blend` (« `color` over the pixel… », ligne 223) est restée collée au-dessus
       de celle de `draw_image`.
     - `track_tooltip` (`values.rs:274-276`) promet « the generator settings that differ from the defaults » ; la
       fonction n'en montre aucun.
     - `lfo_target` (`tables.rs:187-188`) porte deux docs, dont la première est celle de `LFO_TARGETS`.
     - `use ordrumbox_engine::synth_preset::FILTER_TYPES;` au milieu du fichier (`tables.rs:120`).
     - `old_details` (`view/kit.rs:155`) : la hauteur d'une mise en page disparue, avec `40 * s` sans nom ; `8 * scale`
       (hauteur d'une ligne de texte) en littéral dans tout le fichier ; `fact_rect` (ligne 266) et la boucle de
       `draw_kit` (ligne 493) calculent le même `y`, et `text_width(&"m".repeat(…))` revient deux fois pour chaque largeur
       d'étiquette (lignes 176, 193, 263, 490).
     - `menu.rs:347-350` : `#[path = "menu/build.rs"]` là où `mod build;` suffit avec `menu.rs` + `menu/` ; `pub use
       draw::*`.
     - Dans `MenuState` (`menu.rs:219-284`), les booléens se nomment tantôt en question (`is_loop_on`,
       `is_recording_automation`, `has_zone`), tantôt non (`playing`, `metronome`, `recording`, `fullscreen`).
     - `editor/tests.rs:290` : `assert!(!e.set_bpm(400.0, false) || e.library().bpm == 300.0)` passe dès que `set_bpm`
       rend `false`, quel que soit le tempo.
291. **Petites choses.**
     - `control_drag_move` (`session_panel_input.rs:287-309`) construit toute la mise en page des panneaux deux fois par
       mouvement de souris (`current_value`, `bar_length`), comme `wave_at` au constat 278.
     - `press_value` (`session_panel_input.rs:207`) divise par `w` sans garde, là où `control_drag_move` (ligne 292) prend
       `w.max(1)`.
     - `wheel` (`session_panel_input.rs:522-533`) : les bras `Select | Screen | Spin` et `TwoState` ont le même corps.
     - `lane_menu_pick` (`session_lane.rs:185`) écrit « reset on 0 notes » même quand rien n'a changé.
     - `loop_steps` (`values.rs:110-118`) : `last as f64` là où `f64::from` convient ; même nom que le champ
       `Track::loop_steps` et que `piano_roll.rs:181`, pour une autre valeur (repli sur la longueur).
     - `generate_track` (`auto.rs:202`) relit le style du pattern par son nom alors que ses appelants le tiennent ; sur une
       piste de batterie d'un pattern sans style, il prendrait le style neutre et viderait la piste là où
       `instrument_line` (ligne 236) en tire un (branche sans appelant aujourd'hui).
     - La ligne de section `// ─── Table reads ───…` de `generate/mod.rs:52` dépasse largement 120 colonnes.

---

## Lot 17

Fichiers : `ui/src/session_song.rs`, `ui/src/image.rs`, `ui/src/view/layout/lane.rs`, `ui/src/panel/hardware/rows.rs`,
`ui/src/session_workspace.rs`, `ui/src/demo_browser/tests.rs`, `ui/src/panel/{draw,hardware}.rs`,
`ui/src/demo_browser.rs`, `ui/src/session_mixer.rs`, `ui/src/session_scenarios.rs`, `ui/src/mixer.rs`,
`ui/src/editors/tests.rs`, `ui/src/session_panel_edit.rs`.

Sans constat : `image.rs`, `panel/hardware/rows.rs` (à une copie près, constat 294).

### Bugs

292. [corrigé, lot de correction 5] **Le curseur du morceau ne sait pas où est la dernière mesure d'un morceau de longueur fractionnaire.**
     `song_cursor_measure` (`ui/src/session_song.rs:184`) borne le curseur à `length_measures() - 1.0`, alors que
     `move_song_cursor` (lignes 469-471) le borne à `ceil(length) - 1`. Sur un morceau de 2,5 mesures, → met
     `transport.song_cursor` à 2 et écrit « cursor at measure 3 », mais `song_cursor_measure` rend 1,5 : le curseur est
     dessiné au milieu de la mesure 2, `playhead_measure` (où la liste ajoute un pattern) vaut 1, alors que la lecture part
     de la mesure 3 (`song_start`, ligne 476) ; un second → recalcule `floor(1,5) + 1 = 2` et ne bouge plus.

### Règles

293. [corrigé, lot de correction 7] **Le nom par défaut d'un pattern est écrit cinq fois.** `p.name.clone().unwrap_or_else(|| format!("Pattern {i}"))`
     dans `session_song.rs:247` et `:361`, `session_header.rs:132`, `session_pattern_info.rs:19`,
     `session_pattern_tags.rs:61` : une règle qui doit rester la même partout (« Reuse »), sans fonction à elle.
294. **Les aspects plat et matériel recopient leurs dessins.**
     - `draw_arrow` est identique dans `panel/draw.rs:304-311` et `panel/hardware.rs:325-332`.
     - La courbe d'une spin (points, `reach`, `last`) : `draw.rs:314-320` et `hardware.rs:306-314`.
     - La forme d'onde en miroir, réglée sur son pic : `draw.rs:325-337` et `hardware/rows.rs:97-111` ; le pic
       `fold(0.0, |m, v| m.max(v.abs()))` revient une troisième fois dans `session_mixer.rs:269`.
     - Un libellé centré et coupé : `centered_label` (`draw.rs:13-17`), `label_under` (`hardware.rs:260-263`) et la fin
       de `draw_key` (`hardware.rs:345-346`).
295. **Des chaînes et des entiers là où un `enum` dit le choix** (« Modern Rust »).
     - `TRACK_KNOBS` (`mixer.rs:63`) et `track_strip_items` (`session_mixer.rs:83-87`) : `match key { "pan", "echoSend",
       _ => reverb_send }` ; une clé inconnue lit l'envoi de réverb sans rien dire.
     - `Id::SongButton(&str)` : `BUTTONS` (`session_song.rs:37-45`) et `song_button` (lignes 333-351, `_ => {}`).
     - `Id::Mode(u8)` : `activate` (`session_panel_edit.rs:471`) lit `1` comme le morceau, alors que `PlayMode` existe.
     - Le contournement du compresseur, un `f64` lu `>= 0.5` ou `< 0.5` (`session_mixer.rs:148`, `:309`).
     - `toggle_sample_switch` (`session_panel_edit.rs:296-300`) : `_ => s.gated` pour tout autre champ.
296. **La mise en page du mixer.**
     - `TrackStrip`, `ReturnStrip`, `MasterStrip` et une partie de `MixerLayout` ont leurs champs `pub`
       (`mixer.rs:67-125`), lus et écrits depuis `session_mixer.rs`.
     - Le rect d'un bouton rotatif d'une tranche, `Rect::new(x + 2 * s, knob_row(…), w - 4 * s, KNOB_HEIGHT * s - 2 * s)`,
       est écrit trois fois (lignes 264, 282, 297) ; la largeur d'un fader à côté de son vumètre deux fois (267, 307).
     - Le découpage de `output::RETURNS` (l'écho est `ECHO_CONTROLS`, le dernier de chacun est son niveau) est refait dans
       `MixerLayout::new` (lignes 164, 170) et dans `return_items` (`session_mixer.rs:107-110`).
297. **Le mixer : un dessin qui change l'état, un état qui remplace un paramètre.**
     - `draw_mixer` → `master_meter` (`session_mixer.rs:252-275`) fait décroître le vumètre du master et avancer
       l'analyseur (`Cell`, `RefCell`) à chaque dessin : la décroissance dépend du nombre d'images dessinées, et une vue
       qui ne fait que lire (« Decoupling ») a un effet.
     - `scroll_mixer` et `mixer_select` (lignes 184, 231) lisent `chrome.panel_size`, que `mixer_wheel` (ligne 243) écrit
       au passage, au lieu de prendre la taille en paramètre comme `mixer_bar_press`.
298. **Découpage et copies dans la session.**
     - `session_song.rs` (« The session's side of the song panel ») porte `text_entry` et `commit_text` pour toutes les
       saisies (nom de piste, tags de synth, textes de kit, lignes 355-417) : une seconde raison de changer.
     - `SongPanel` a `held_bar` et `release_bar` (lignes 123-129), mais `set_workspace` (`session_workspace.rs:122-125`)
       écrit `bar_drag` et trois autres champs directement.
     - `show_view` (`session_workspace.rs:52-55`) refait `show_grid` (lignes 111-114).
     - « No pattern selected » et son test, quatre lignes, trois fois (`session_panel_edit.rs:41-44`, `:80-83`, `:95-98`) ;
       « no song to remove » deux fois (`session_song.rs:347`, `:449`).
     - `lane_step` et `lane_step_clamped` (`view/layout/lane.rs:73`, `:81`) convertissent le pixel en pas chacune de son côté.
299. [corrigé, lot de correction 8] **Des erreurs de lecture avalées.** `select_shared` (`session_panel_edit.rs:352-376`) ignore un `parse` raté pour
     cinq listes (`if let Ok(…)`), alors que `NoteSpin` (lignes 438-441) le dit dans `message` ; si la valeur ne peut pas
     être fausse (elle vient de la liste elle-même), c'est un invariant à marquer comme tel.

### Nettoyage

300. **Docs et appels sans effet.**
     - `Kind::Text` (`panel/draw.rs:74`, `panel/hardware.rs:153`) : `fit(text, r.w.max(text_width(text, s)), s)` ne coupe
       jamais rien ; un texte plus long que son rect déborde.
     - `panel/hardware.rs:1` : « The synth editor's hardware look », alors que le mixer, l'éditeur de piste (`rows.rs`) et
       l'éditeur de notes le portent aussi.
     - `MixerLayout::area` reçoit `region` (`mixer.rs:185`), alors que la variable locale `area` est la région rentrée ;
       deux blocs `impl MixerLayout` à la suite (lignes 127 et 189).
     - `master_meter` écrit `ordrumbox_engine::MasterSettings` en entier, le type étant importé (`session_mixer.rs:264`).
     - `#[path = "hardware/rows.rs"]` (`hardware.rs:11`) et les six `#[path]` de `session_scenarios.rs:462-473`, comme aux
       constats 201 et 290.
     - `description_lines` (`demo_browser.rs:448-458`) finit par `...` alors que la police a `…` ; `draw_tile` (ligne 384)
       coupe les noms à la main.
301. **Petites choses.**
     - `draw_slider_item` (`panel/draw.rs:228`) : `bar_y = mid - px / 2` pour une barre de `2 * t`, d'un demi-trait sous
       la poignée (la version matériel, `rows.rs:32`, prend `mid - t`).
     - `song_items` (`session_song.rs:282-309`) : `56`, `16`, `12`, `14 * s` en littéral ; `knob_row(…, 3, …)` deux fois
       (`mixer.rs:266`, `:299`).
     - `set_value` (`session_panel_edit.rs:144-167`) : huit `if let … { return … }` à la suite là où un `match` suffit ;
       les bras `Fx | Generation` et `Compose` (lignes 181-186) ont le même corps ; `Id::LfoType` passe `value` à
       `lfo_object` puis réinsère `type` (lignes 419-420) ; `random.dedup()` sans tri (ligne 69) n'enlève rien ;
       `activate_on_track` clone la piste entière (ligne 504).
     - `mixer_wheel` (`session_mixer.rs:244-246`) refait la mise en page du mixer à chaque cran de la molette.
302. **Tests.**
     - `session_scenarios.rs:304-308` crée son dossier temporaire à la main, alors que `test_support::scratch_dir` sert
       ligne 269 ; les étapes sont T1, T2, T4, T5, sans T3.
     - `the_rows_stay_put_without_a_sample` (`editors/tests.rs:182-194`), que cite `AGENTS.md` comme le test des rects
       qui restent en place, ne compare que le rect d'un onglet et `bottom`.
     - `GenerationTab::ALL[sub % 3]` (`editors/tests.rs:205`, `:472`) : `3` en littéral, et `0..5` repasse deux
       sous-onglets.
     - `demo_browser/tests.rs` : le nombre de styles, `14`, en littéral sept fois.

---

## Lot 18

Fichiers : `ui/src/session_panel.rs`, `ui/src/panel.rs`, `ui/src/view/draw.rs`, `ui/src/session_toast.rs`,
`ui/src/view/mod.rs`, `ui/src/kits/import_export.rs`, `app/src/midi.rs`, `ui/src/session_draw.rs`,
`app/src/midi_out.rs`, `ui/src/session_scenarios/files.rs`, `ui/src/session_open.rs`, `ui/src/view/tests.rs`,
`ui/src/session_scenarios/whole_session.rs`, `engine/src/engine/render.rs`, `ui/src/ui/key_input.rs`,
`ui/src/session_piano.rs`.

Sans constat propre : `engine/src/engine/render.rs` (le chemin audio respecte les règles ; seulement la taille et
une boucle d'index, constats 315 et 318).

### Bugs

303. [corrigé, lot de correction 5] **Le pied de page compte mal les mesures d'un morceau qui boucle sur une région.** `song_text`
     (`ui/src/session_draw.rs:243-252`) prend `(pass + frame / frames) % length_measures()` pour la mesure jouée, comme
     si la passe `n` était la mesure `n`. Ce n'est vrai que sans région : `song_span`
     (`engine/src/controller/song_loop.rs:28-48`) joue le morceau jusqu'à la fin de la région, puis rejoue
     `first..end`. Région sur les mesures 5–6 d'un morceau de 16 : la passe 6 rejoue la mesure 5, le pied affiche
     « measure 7/16 », puis 8, 9… alors que la lecture tourne sur 5–6. Le `%` sur une longueur fractionnaire (2,5) ne
     tombe pas non plus sur le tour de passes (3).
304. [corrigé, lot de correction 3] **Les exports perdent les retours (écho, réverb) réglés dès qu'un kit change.** `kits_changed`
     (`ui/src/session_kit.rs:116-124`) refait le `RenderSetup` avec `returns: Default::default()`, alors que seul
     `set_returns` (`session_output.rs:78-80`) y écrit les retours de l'utilisateur. Après un dossier importé, un
     échantillon remplacé ou supprimé, une normalisation…, un export WAV ou stems sonne avec les retours par défaut,
     différent de la lecture, jusqu'au prochain réglage des retours. `attach_sound` (`session_open.rs:166-174`) écrit la
     même construction et ne tombe juste que parce que `load_master` passe après (constat 313).
305. [corrigé, lot de correction 1] **Un dossier dont aucun WAV ne se décode remplace le kit du même nom par un kit vide.** `import_folder`
     (`ui/src/kits/import_export.rs:82-102`) appelle `put_kit` même quand `instruments` est vide (« Imported 0 files… »),
     alors que `import_kit_folder` (ligne 150) refuse ce cas ; `put_kit` (`engine/src/kit/edit.rs:196`) remplace le kit
     existant de ce nom, y compris un kit d'usine. Dans les deux imports, un `store_bytes` qui échoue au milieu
     (`?`, lignes 87 et 137) laisse les fichiers déjà copiés et leurs `buffers` sans kit qui les tienne.
306. [corrigé, lot de correction 4] **Plausible : des notes restent tenues sur l'instrument externe quand la sortie MIDI se ferme.** `Output::drop`
     (`app/src/midi_out.rs:136-145`) arrête le fil, qui abandonne `waiting` (`run`, lignes 181-200) : les note off encore
     en attente (jusqu'à un bloc) ne partent pas, et rien n'envoie « All Notes Off ». Changer de port ou rouvrir les
     ports pendant la lecture (`open_midi`, `main.rs:66-82`) laisse des notes tenues ; de même quand `send` échoue.
307. [corrigé, lot de correction 4] **Plausible : sans sortie audio, les notes MIDI reçues s'empilent puis partent d'un coup.** `NOTES`
     (`app/src/midi.rs:104`) n'est vidé que par le rappel audio (`audio.rs:114`). Sans périphérique (ou flux arrêté), les
     256 premières notes attendent et chacune des suivantes est « perdue », avec un message « MIDI in: N notes lost »
     à chaque passage de `midi_idle` (`main.rs:125-131`) ; quand un flux démarre ensuite, les 256 notes anciennes jouent
     toutes au début du premier bloc. Rien ne vide l'anneau à l'ouverture, comme `midi_out::open` le fait (ligne 167).

### Règles

308. **Le choix de l'éditeur principal est refait à cinq endroits, dans des ordres différents.** Le couple
     `kit_editor.is_open()` + `workspace` décide dans `panel_layout` (`session_panel.rs:105-117`), dans `view::draw`
     (`view/draw.rs:27-50`) et l'aide du pied (lignes 86-100), dans `view_key` (`ui/key_input.rs:231-245`), et dans cinq
     prédicats `*_open` (`session_song.rs:144`, `session_roll.rs:85`, `session_mixer.rs:44`, `session_synth.rs:102`,
     `session_kit.rs:52`). `View` le porte en trois `Option` (`kit_view`, `song_view`, `piano_roll`) et deux `bool`
     (`synth`, `mixer`, `view/mod.rs:137-146`) qui ne doivent jamais être vrais ensemble. Un `enum` de l'éditeur
     principal, rendu par une seule fonction, dirait le choix une fois (« Modern Rust », « Reuse »). Même famille :
     `view/draw.rs:79` choisit la couleur du morceau sur `song.starts_with("SONG")`, le texte que `song_text`
     (`session_draw.rs:248`, `:250`) écrit en capitales quand il joue.
309. **Des fonctions qui ne font que transmettre, et deux noms pour une chose.**
     - `panel.rs:16-53` : `background_color`, `border_color`, `field_color`, `dim`, `arc_color`, `handle_color`,
       `value_color`, `disc_color`, `selected_row_color` rendent chacune un `theme::*` ; de même `view/mod.rs:29-60`
       (`background_color`, `cell_color`, `cell_beat_color`, `focus_row_color`, `box_off_color`). `panel::background_color`
       (`theme::panel`) et `view::background_color` (`theme::bg`) ont le même nom pour deux couleurs ; `dim` est
       `theme::muted` sous un autre nom.
     - `number(v)` (`session_panel.rs:75-77`) n'est que `Value::Number(v)`, appelé 34 fois ; `Session::load`
       (`session_open.rs:76-78`) n'ajoute que `LibrarySource::UserFile`.
310. **Des globales pour ne pas passer un paramètre, et deux anneaux recopiés.** `NOTES` (`app/src/midi.rs:104`),
     `MESSAGES`, `OPEN`, `CLOCK` (`app/src/midi_out.rs:93-97`) sont des `static`, que le rappel audio atteint par leur
     chemin (`audio.rs:114`, `send_block`) au lieu de recevoir un `Arc` ; `Input::take_error` (`midi.rs:146-149`) lit le
     compteur global, pas l'état de son port (« Decoupling » : pas de global à la place d'un paramètre). `midi::Ring` et
     `midi_out::Ring` ont le même `push`, `pop`, `take_lost`, seul l'encodage du mot change (« Reuse ») ; le bit `FULL`
     est posé dans les deux (`midi.rs:42`, `midi_out.rs:25`) et jamais lu.
311. **Les libellés des contrôles écrits trois ou quatre fois.** `control_name` (`session_panel.rs:254-260`) écrit
     « Variant », « Groove », « Mono », « Legato », « Auto », « Lock » ; les mêmes sont dans `control_help.rs:222-250`,
     `editors/tabs.rs:150`, `:334-335`, `:533` et `editors/tables.rs:311`. Un libellé changé à un endroit ne l'est pas dans
     le titre de la saisie ni dans l'historique (`history_label`).
312. [corrigé, lot de correction 1] **Une écriture hors `store::write_atomic`.** `export_folder` (`kits/import_export.rs:201-203`) écrit les
     échantillons par `fs::write`, seul `kit.json` passe par `write_atomic` (« Files »). `kit.json` finit par `\n`
     (ligne 204), le fichier de `export_mapping` (ligne 224) non.
313. **Copies dans la session.**
     - `root_notes` (`session_open.rs:68-70`) est recopiée en ligne dans `kits_changed` (`session_kit.rs:109`) ; le
       `RenderSetup { … }` est écrit deux fois (`session_open.rs:166-174`, `session_kit.rs:116-124`), d'où le constat 304.
     - `self.pattern().map_or(1, |p| p.beat_count.max(1))` trois fois dans `session_draw.rs` (lignes 137, 178, 188), et
       une quatrième sur `patterns.get(playing)` (ligne 51).
     - `draw` (`session_draw.rs:79`, `:81`, `:82`, `:105`) refait `(canvas.width(), canvas.height(), scale)`, que `size`
       (ligne 68) tient déjà.
     - `GenerationTab::ALL[usize::from(sub_tab) % 3]` (`whole_session.rs:270`) : troisième copie du constat 302.
314. **Le dessin de la session change son état.** `Session::draw` (`session_draw.rs:61-116`) note les actions et les
     messages (toasts), fait suivre la tête de lecture à la page (`follow_beats`, `roll_follow_playhead`) et fait
     décroître les vumètres (`smooth_levels`) : la page ne suit la lecture que si une image est dessinée, et la
     décroissance dépend du nombre d'images. Le constat 297, au niveau de la session entière (« Naming » : `draw`
     peint, `update` met à jour).
315. **Taille et champs des autres.** `render_quantum` (`engine/render.rs:40-117`) fait environ 78 lignes ;
     `load_from` (`session_open.rs:81-142`) environ 60, dont une vingtaine d'écritures directes dans les champs de
     `Saving`, `Generators`, `Synths` (« Do not reach into another module's fields »).
316. [corrigé, lot de correction 8] **Des lignes d'état sans résumé.** `loading_status` (`session_open.rs:289-302`) résume les problèmes des kits et
     des échantillons (le nombre et le premier), mais fait une ligne de chaque valeur fautive de `synth_presets.json`,
     `scales.json` et `styles.json`. Chaque ligne d'état est une bande de 10 px au-dessus du pied (`view/draw.rs:69-74`),
     qui remonte d'autant le bas des éditeurs : un fichier de styles avec trente valeurs fautives en prend 300.

### Nettoyage

317. **Docs fausses ou orphelines.**
     - `panel.rs:558-561` : la doc de `stepper_parts` est au-dessus de `two_state_halves`, qui hérite des deux textes ;
       `stepper_parts` (ligne 574) n'en a plus.
     - `panel.rs:281` : « An arrow of the scroll row: the track strips before, after. » documente `SynthPreset` ; la
       variante qu'elle décrivait n'existe plus.
     - `view/draw.rs:16` : « the integer UI scale (1 on a standard display, 2 on HiDPI) », alors que `Scale` va par
       quarts (`Scale::from_quarters`).
     - `view/mod.rs:1-4` ne cite ni le piano roll, ni le synthé, ni le mixer ; ses `use` suivent les constantes
       (lignes 24-27).
     - `numberless` (`session_toast.rs:30`) dit prendre le signe avec le nombre ; il ne le prend pas : « -3 dB » et
       « +2 dB » ont deux formes.
318. **Petites choses.**
     - `i32::try_from(SONG_CHARS).unwrap_or(0)` (`view/draw.rs:76`) : un repli sur une constante ; `480 * scale`
       (`session_panel.rs:210`) en littéral.
     - `menu_key` (`ui/key_input.rs:141-142`) dit « le premier » et « le dernier » par `isize::MIN / 2` et `isize::MAX / 2`.
     - `piano_octave_step` (`session_piano.rs:31`) : `piano_octave + delta` en `i8` déborde (panique en debug) pour un
       grand `delta`, `saturating_add` ; `i8::try_from(key).unwrap_or(0)` (ligne 21) ferait jouer la première touche à
       une touche hors plage. `piano` (le clavier) et `piano_roll` partagent un mot pour deux choses.
     - `free_or_oldest` (`engine/render.rs:323-328`) : `(0..voices.len()).min_by_key(|&i| serial(&voices[i]))`, une
       boucle d'index là où `iter().enumerate()` sert.
     - `#[path = "panel/…"]` cinq fois (`panel.rs:621-630`), comme aux constats 201, 290 et 300.
     - `Kind::Select`, `Screen` et `Spin` (`panel.rs:341-369`) répètent `values`, `labels`, `selected`.
     - Préfixes d'erreur MIDI variés : « MIDI in: », « MIDI: », « MIDI input: », « MIDI {name}: » (`midi.rs:128-203`),
       « MIDI out: », « MIDI output: » (`midi_out.rs`) ; « drumkit » et « kit » dans les messages d'un même fichier
       (`import_export.rs:108`, `:113`, `:179`, `:226` contre `:102`, `:158`, `:213`).
     - `levels.clone()` (`session_draw.rs:98`) pour une valeur que la vue tient déjà ; `Flash::shown` retire le plus
       vieux toast par `remove(0)` (`session_toast.rs:86`).
319. **Tests.**
     - `native_dialogs_replace_the_picker_and_a_save_names_the_file_itself` (`files.rs:257-288`) laisse son dossier
       temporaire, que les autres tests du fichier enlèvent.
     - `metadata(&wav).len() - 44` (`whole_session.rs:205`, `:222`) : la taille d'en-tête en littéral.
     - `view/tests.rs:17` : `assert!(… == …)` pour un `assert_eq!` ; `use ordrumbox_core::Library` au milieu du fichier
       (ligne 85). `session_panel.rs:470` : `views[5]` en littéral.
     - Aucun test pour un dossier dont aucun fichier ne se décode (constat 305), ni pour le compteur du pied pendant
       une région de morceau (constat 303).

## Lot 19

Fichiers : `logic/src/midi/smf.rs`, `ui/src/kits.rs`, `ui/src/session.rs`, `ui/src/ui.rs`, `engine/tests/scenarios.rs`,
`ui/src/frame.rs`, `ui/src/view/grid.rs`, `engine/src/controller/audition.rs`, `ui/src/session_kit.rs`,
`engine/src/engine/tests.rs`, `ui/src/session_grid.rs`, `engine/src/controller.rs`.

Sans constat propre : aucun ; `controller.rs` respecte les règles du fil audio (références gardées côté UI, banques
relâchées par `old_banks`, instantané unique de la position).

### Bugs

320. [corrigé, lot de correction 4] **Les notes de la piste 0 d'un fichier MIDI de format 1 sont perdues sans un mot.** `music_tracks`
     (`logic/src/midi/smf.rs:229-231`) saute toujours la piste 0 en format 1, en la tenant pour la piste de tempo. C'est
     l'usage, pas la norme : des séquenceurs y mettent des notes. Elles ne sont comptées ni dans `Faults` ni dans le
     message d'`import_message` ; un fichier dont toutes les notes sont là est refusé par « No MIDI notes found in
     file » (`midi/import.rs:113`), ce qui est faux. AGENTS.md, « Errors » : aucun échec avalé.
321. [corrigé, lot de correction 1] **Ajouter à un kit un second fichier du même nom écrase le premier échantillon.** `add_sample`
     (`ui/src/kits.rs:174-187`) range le fichier sous `imported/<kit>/<nom>` : un `kick.wav` venu d'un autre dossier
     prend la même url, réécrit le fichier et le tampon du premier, et `put_sample` (`engine/src/kit/edit.rs:151-161`)
     remplace son entrée (instrument, gain, réglages remis à ceux de `from_file`), tandis que le message dit « Added ».
     Le test `imported_files_of_the_same_name_stay_apart` ne couvre que deux kits différents. Même collision entre
     deux kits dont `store::safe_name` donne le même nom (« My Kit » et « My_Kit ») : ils partagent un dossier.
322. [corrigé, lot de correction 3] **Une édition faite avant que le moteur prenne un `Play` n'est pas entendue dans la première passe.** `refresh`
     (`engine/src/controller.rs:639-661`) ne reconstruit rien quand `position()` est `None` ou qu'un `Play` attend dans
     la boîte. Le `Play` posté garde la bibliothèque, le kit, les synthés, le métronome ou les boucles d'avant l'édition
     jusqu'à la fin de sa passe (une mesure, un motif entier). La fenêtre est d'un rappel audio d'ordinaire, plus
     longue quand la sortie tarde à démarrer ; remplacer la passe du `Play` en attente fermerait le trou.
323. [corrigé, lot de correction 9] **« Add random note » sort de l'étendue de hauteur de la piste.** `add_random_note`
     (`ui/src/session_grid.rs:393-402`) prend `track.pitch_range.max(1.0)` : une piste d'étendue 0 reçoit des notes
     à ±1, alors que la variation (`core/src/variation.rs:381`) respecte 0. Une étendue non entière (2,5) donne des
     hauteurs fractionnaires (`floor(…) - 2.5`). Le repli change la demande sans le dire (« Errors »).

### Règles

324. [corrigé, lot de correction 7] **Le message « a pattern holds at most {MAX_TRACKS} tracks » est écrit sept fois** : `session_edit.rs:315`, `:412`,
     `session_grid.rs:138`, `:380`, `logic/src/tools.rs:207`, `:307`, `:340`. Une règle qui doit rester la même
     partout (« Reuse ») : une fonction ou une erreur de `Editor::has_track_room`, dans `logic`.
325. **`PassContext` est construit trois fois à l'identique dans `controller.rs`** (lignes 478-485, 556-563, 578-585 ;
     seul `first_tick` change) : une méthode `context(&self, sounds, first_tick)`. Le fichier compte ~640 lignes de
     code (tests à part), au-delà des 500 ; il a déjà ses parties (`controller/`), la construction des passes
     (`build_of`, `build_pattern_pass`, `sounds`) en ferait une de plus.
326. **`view/grid.rs` : la longueur d'une piste calculée trois fois, avec deux pas par temps différents.**
     `i64::from(track.steps_per_beat) * i64::from(track.beat_count)` (lignes 370, 388, 489) prend le champ brut, alors
     que la grille et `loop_ghosts` (ligne 392) placent les notes avec `steps_per_beat(track)`, borné à
     `1..=MAX_STEPS_PER_BEAT` (`layout.rs:491`) : pour une valeur hors bornes, la fin et la position ne sont pas dans la
     même unité. Une méthode de `Track` dans `core`. `draw_ruler` (ligne 27) écrit `map_or(4, …)` là où `draw_lane`
     emploie `PAGE_STEPS_PER_BEAT`.
327. [corrigé, lot de correction 12] **Conversions et nombres.**
     - `kit_select` (`session_kit.rs:140`) : `(sample as isize + delta).rem_euclid(count as isize) as usize`, quatrième
       copie du constat 175 (`wrap`).
     - `smf.rs:193` et `:164`, `:172` : `read_u32(…) as usize` et `len as usize` sur des valeurs lues dans le fichier,
       où « Modern Rust » demande `try_from`.
     - `ui.rs:120`, `:182`, `:303`, `:321` : `(self.pointer.0 as i32, self.pointer.1 as i32)` quatre fois ; une
       méthode du pointeur en pixels de fenêtre.
     - `frame.rs:43` : `status_lines as i32` ; `footer_top` refait la formule d'`info_line` au lieu de l'appeler, et
       `10 * scale` (hauteur d'une ligne) revient quatre fois dans le fichier sans nom. Aucune de ces fonctions pures
       n'a `#[must_use]`, ni celles de `smf.rs` (`decode_vlq`, `encode_vlq`, `parse`, `velocity_to_unit`).
     - `audition.rs:30` : `600.0` s, une décroissance « qui dépasse tout échantillon », en littéral.
328. **Nommage.**
     - `status_lines()` (`session.rs:343`, et les paramètres de `frame.rs:42`, `synth_view.rs:208`,
       `piano_roll.rs:230`, `song_view.rs:232`) est un nombre : `status_count` (« Code conventions », `_count`).
     - `offer_midi_inputs` et `offer_midi_outputs` (`session.rs:309-316`) reçoivent des ports MIDI typés
       `audio_output::OutputDevices` : un type de sortie audio pour deux autres choses.
     - Le titre et la description d'un kit passent par des clés texte, `Id::KitText(&'static str)` avec `"info"` et
       `"desc"` (`session_kit.rs:248-263`, `:400-401`) : un choix entre deux est un `enum`.
     - `KitSample` appelé `instrument` ou `i` (`kits.rs:150`, `:196` ; `session_kit.rs:87`, `:311`, `:317`, `:376`).
     - Noms de l'application JS dans les docs : « `DrumkitManager.audition` » (`audition.rs:19`), « the drumkit
       manager » (`session_kit.rs:66`).

### Nettoyage

329. **Code mort, docs fausses ou orphelines.**
     - `impl Session {}` vide (`session_kit.rs:359`).
     - `session_kit.rs:410-413` : la doc d'`instrument_choice` (« The instruments to choose from… ») est restée
       au-dessus de `NO_INSTRUMENT`, qui hérite de deux textes.
     - `session.rs:5` dit que le fichier « holds the session's state and nothing else » ; il porte aussi `update`, les
       `offer_*`, `pattern`, `say`… Quatre-vingt-un `#[path = "session_*.rs"]` (lignes 48-212), comme aux constats 201,
       290, 300 et 318 ; `use crate::menu::{self};`.
     - `session_grid.rs:1-4` ne décrit que les menus et le glisser d'une piste ; le fichier tient aussi
       `grid_layout`, `grid_spot_at`, la duplication et la note au hasard.
     - `smf.rs:1-2` : la première ligne de doc est coupée au milieu d'une phrase.
     - `ui.rs:24` : la doc de `ROW_DIGITS` décrit aussi `ROW_LETTERS`, qui n'en a pas ; `FRAME` (l'intervalle de
       rafraîchissement) partage son nom avec le module `frame` (les bandes de la fenêtre).
330. **Petites choses.**
     - `KitSet::add_sample` (`kits.rs:184`) retrouve le kit par son nom après l'avoir eu par son index, avec un
       `unwrap_or(0)` de repli : deux kits du même nom envoient l'échantillon dans le premier. `bank()` (ligne 81)
       clone `sources` pour rien : les deux fermetures n'empruntent que des champs distincts.
     - `smf.rs` : `open[slot].remove(0)` (ligne 250) fait une file d'un `Vec` (`VecDeque`) ; `encode_vlq` insère en
       tête ; `|events: &Vec<Event>|` (ligne 207) annote un type déduit ; `music_tracks` rend `&Vec<Event>`.
     - `controller.rs` : `build_pattern_pass` note `(number, p)` dans `pass_patterns` (ligne 475) avant de savoir que
       le motif existe ; `let mut pass = pass;` (ligne 535) ; `use link::*;` ; `tick` et `pattern_tick` refont la
       même recherche de la passe jouée.
     - `view/grid.rs` : `0x00_00_00` pour le noir à côté de `theme::WHITE` (ligne 288) ; dans `draw_mute_solo`, le
       `solo` de la boucle (« est-ce la case S ») masque le `solo` de l'état (ligne 148) ; `draw_track_steps` filtre
       toutes les listes de fantômes à chaque pas, à chaque image ; `draw_grid` n'a pas de doc ; `scale` et
       `layout.scale` mêlés dans `draw_track_name`.
     - `session_grid.rs:184-199` : « Rename track > » et « Add track > » écrivent `" >"` en littéral, là où
       `category_lines` emploie `SUBMENU_MARK` ; `crate::menu::shown_shortcuts` en chemin complet, `menu` étant importé.
     - `session_kit.rs:220` : `"..."` pour marquer un texte coupé, quand la police a `…`.
     - `ui.rs:292-294` : `released` appelle `self.size()` trois fois.
331. **Tests.**
     - `pick` est copié à l'identique dans trois modules de tests (`session_zone.rs:274`, `session_kit.rs:504`,
       `session_grid.rs:473`) : sa place est `test_support`.
     - `session_grid.rs` : `the_history_panel_scrolls_and_closes` et `no_control_is_on_the_info_line` ne testent pas la
       grille ; `names` (ligne 597) refait `track_names`.
     - `engine/src/engine/tests.rs` : la banque d'un long échantillon est réécrite quatre fois (lignes 107, 132, 167,
       301) malgré `long_sample_engine` ; le `VoiceStart` (lignes 24, 138) et l'`Event` de synthé (lignes 368, 398) en
       deux copies ; le pli de crête cinq fois (lignes 160, 241, 307, 436, 694) à côté de `peak` et `loudest_in`.
     - `engine/tests/scenarios.rs` : la boucle « update puis render » écrite quatre fois (`play_live`, deux
       fermetures lignes 264 et 302, `run`).
     - Aucun test pour deux fichiers du même nom ajoutés au même kit (constat 321), ni pour un fichier de format 1 dont
       les notes sont sur la piste 0 (constat 320).

---

## Lot 20

Fichiers : `ui/src/ui/piano.rs`, `ui/src/session_synth.rs`, `ui/src/editors/layout.rs`, `ui/src/view/layout.rs`,
`ui/src/editors/tabs.rs`, `ui/src/panel/tabs.rs`, `dsp/src/synth.rs`, `engine/src/synth_preset/legacy_modulation.rs`,
`dsp/src/synth/patch.rs`, `engine/src/synth_preset.rs`.

Sans constat propre : `ui/src/ui/piano.rs`, `ui/src/panel/tabs.rs`.

Constat 16 revérifié : toujours vrai, et plus large qu'écrit (constat 335).

### Bugs

332. [corrigé, lot de correction 1] **Dupliquer un préréglage écrase sans un mot la copie déjà là.** Le bouton « duplicate »
     (`ui/src/session_synth.rs:466-472`) nomme la copie `<clé>_copy` sans regarder si elle existe, et `put_synth` la
     remplace. Dupliquer deux fois `bass`, ou dupliquer `bass` quand `bass_copy` a été retouché, perd l'ancienne copie ;
     seul Annuler la rend. « new » passe, lui, par `model::new_preset_name`, qui cherche un nom libre.
333. [corrigé, lot de correction 3] **`synth_patch` borne la vélocité puis se sert de la valeur brute.** `engine/src/synth_preset.rs:477` borne
     `note.velocity` à 0–1 dans `velocity`, qui sert à `note_velocity` et à l'ouverture du filtre par l'accent
     (ligne 524) ; mais la ligne 478 passe `note.velocity` non bornée à `peak_velocity`, qui en tire le niveau et
     l'accent. Une vélocité hors plage donne deux lectures différentes de la même note.
334. [corrigé, lot de correction 3] **Un relâchement à l'instant 0 n'est jamais vu.** `SynthVoice::is_released` (`dsp/src/synth.rs:392`) teste
     `release_time > 0.0`, car −1 veut dire « aucun » (ligne 189). `release_at(0.0)` est donc ignoré : la note tient
     au palier tant qu'un autre relâchement ne vient pas. C'est le « nombre magique pour l'absence » des règles ; un
     `Option<f64>` (de même pour `start_time` et `note_start`) le dirait sans ce trou.

### Règles

335. **Chemin audio : des décisions et des coefficients par échantillon (constat 16, vérifié et étendu).**
     - `step_lfos` (`dsp/src/synth.rs:370-372`) appelle `lfo::wave` à chaque échantillon : un `match` sur la forme
       (`dsp/src/lfo.rs:36`), plus un `map_or` sur l'`Option` de la forme.
     - `filter` et `filter_channel` (lignes 558-595) refont `coefficients(g, k)`, soit `SvfCoeffs::new` et sa division
       (`svf.rs:50`), à chaque échantillon, par étage et par canal, même quand `g` et `k` sont ceux du bloc (`b.g`,
       `b.k`) ; `slope::stages` y fait un `match` sur le mode du filtre à chaque échantillon (ligne 592). De même
       `filter_2nd` (ligne 535), et son `match` puis son `if` sur `stage.routing` (lignes 536, 542).
     - `sample` refait `modulated_adsr` (ligne 398) et `filter_env_level` son `match` sur `p.filter_env.adsr`
       (ligne 507) à chaque échantillon, matrice vide comprise ; `render` divise par la fréquence d'échantillonnage à
       chaque échantillon (ligne 338).
     - Le `tan` de `cutoff_coefficient` quand la coupure bouge (déjà au constat 16).
336. [corrigé, lot de correction 12] **Deux `clamp` de même nom qui ne font pas la même chose.** `core::num::clamp` (`core/src/num.rs:17`) rend NaN
     tel quel ; celui de `dsp/src/synth.rs:66` rend la borne basse. La règle « Reuse » admet une fonction dans chacune
     des deux caisses sous le même nom (`wrap`), pas deux comportements. `synth_patch` borne avec l'un, la voix
     reborne avec l'autre.
337. [corrigé, lot de correction 8] **L'import de préréglages lit le fichier lui-même, et se tait sur ce qu'il laisse.** `import_synths`
     (`ui/src/session_synth.rs:507-530`) fait `std::fs::read_to_string` puis `json::parse`, ce que
     `store::load_synths` fait déjà (`store.rs:239`) ; les fichiers passent par `store.rs` (« Layout »). Les entrées
     qui ne sont pas des objets sont écartées sans un mot (ligne 524), et « Imported N synth sound(s) » s'affiche même
     quand `put_synths` n'a rien changé.
338. [corrigé, lot de correction 11 ; `synth_patch` prend ses replis dans `SynthPatch::default`] **Valeurs par défaut et tables de noms en deux exemplaires.**
     - `synth_patch` réécrit les défauts de `SynthPatch::default` (`dsp/src/synth/patch.rs:376-421`) : 1000 Hz et Q 0,7
       des deux filtres (`synth_preset.rs:504-508`), pente 12, largeur 0,5, palier 0,7 (`amp_adsr`, ligne 380),
       volume maître 0,8 (ligne 348), décroissance 0,05 (`PITCH_ENV_DECAY_DEFAULT`). Seul `NOISE_RATE_DEFAULT` est
       partagé.
     - Les noms des choix (`FILTER_TYPES`, `NOISE_MODES`, `VOICE_MODES`, `FILTER2_ROUTINGS`, `MATRIX_SOURCES`) vivent
       dans `engine`, alignés par leur ordre sur les `ALL` de `dsp` ; seul `WAVES` vient de `dsp` (`WAVE_NAMES`). Un
       type, une maison.
     - Littéraux sans nom : `1.0 + 0.5 * 0.5` (l'accent, `synth_preset.rs:347`) à côté d'`ACCENT_LEVEL` ; `0.001`
       (ligne 345) ; octave ±4 (ligne 361) ; algorithme FM 0–4 (ligne 533) ; désaccord d'unisson 100 (ligne 536) ; les
       bornes des boutons de LFO `Spec::knob(0.1, 2.0, …)` (`editors/tabs.rs:254`), loin des défauts de
       `core::lfo::setting`.
339. [corrigé, lot de correction 11 ; seule la voix saute l'étage] **Le contournement de l'enveloppe de hauteur est décidé deux fois.** `synth_patch` met son ampleur à 0
     (`synth_preset.rs:511-515`, en lisant `pitch_env(at("pitchEnv"))` deux fois) et `Block::new` saute l'étage
     (`dsp/src/synth.rs:163`) : une règle en deux endroits, l'un suffit.
340. [corrigé, lot de correction 11] **Réutilisation dans les éditeurs et les préréglages.**
     - « La valeur qu'un LFO ou une piste de chanson donne à `key` » est écrite trois fois : `lfo_now`
       (`editors/layout.rs:275`), `editors/tabs.rs:89`, `moved_value` (`editors/tabs.rs:516`).
     - Le rectangle de surbrillance d'une ligne, `Rect::new(r.x - 2 * s, r.y, r.w + 4 * s, r.h)`, trois fois
       (`editors/layout.rs:73`, `editors/tabs.rs:508`, `:582`).
     - Le partage d'une ligne en cases égales, deux fois (`editors/layout.rs:136-137`, `:164-165`) : une règle de
       placement.
     - Décaler les rangées à droite de la colonne des étiquettes puis les remettre : `fx_strip`
       (`editors/tabs.rs:56-63`), `lfo_strip` (`:246-264`), et l'inverse dans `track_editor`
       (`editors/layout.rs:297-300`) ; une méthode de `Rows` prenant une fermeture.
     - La ligne « étiquette + liste » quatre fois : `choke_select`, `groove_select`, `variant_select` et la branche
       `Select` d'`advanced_generation`.
     - `chars().take(chars_in(…))` (`editors/layout.rs:205`, `:266`) à côté de `canvas::fit`.
     - Les clés d'une ligne de matrice, `format!("target{n}")` et consorts, en cinq endroits
       (`legacy_modulation.rs:60`, `:92`, `:148`, `:211-219`, `synth_preset.rs:294`) ; la fermeture
       `preset.get(key).and_then(Value::as_object)` trois fois (`legacy_modulation.rs:57`, `:142`, `:179`), et
       `stranded` récrit les clés des LFO que tient `LFO_SOURCES`.
341. [corrigé, lot de correction 11, sauf `SynthPatch::filter_slope` en `f64` et `Layout::cell_rect` / `bar_at` : avec les constats 253 et 17, lot 13] **Des textes et des nombres là où il faut un `enum`, un `Option` ou une constante.**
     - `\u{2192}` (`editors/tabs.rs:574`) : un symbole que dessine `symbols.rs`, mais pas une constante de `font.rs`
       (« Text font »).
     - Les boutons de la barre de préréglages sont des textes (`"delete"`, `"new"`, `"duplicate"`…,
       `session_synth.rs:448-490`, via `Id::SynthButton(&'static str)`), comme `KitText` (constat 328) ; de même
       `path == "vco2.sync"` (ligne 418), `p.key == "decay"` (`editors/layout.rs:279`), et `compose_value`
       (`editors/tabs.rs:547-556`) dont le `_ => 0.0` tait une clé inconnue.
     - `SynthPatch::filter_slope` (`patch.rs:334`) : « 12, or 24 » en `f64`, comme `Track::filter_slope` (constat
       253).
     - `Layout::cell_rect` rend un rectangle nul pour « hors de la page » (`view/layout.rs:380`) ; `bar_at` rend
       `Option<Option<Edge>>` (ligne 365), comme au constat 17.
     - `finite(Some(&Value::Number(x)), repli)` (`synth_preset.rs:469`, `:477`, `:519`) : `to_number` rend un nombre
       tel quel, NaN compris, le repli ne joue donc jamais. C'est le `x || repli` du JS ; `is_finite` le dirait.
342. **Taille.** `session_synth.rs` (~555 lignes hors tests), `editors/tabs.rs` (588), `synth_preset.rs` (~557) et
     `dsp/src/synth.rs` (596) passent les 500 lignes ; `synth_patch` fait ~80 lignes.
343. [corrigé, lot de correction 11 ; `LfoTarget` est `MatrixTarget`, `velocity` est `peak` et `note_velocity` `velocity`] **Nommage.**
     - `LfoTarget` (`patch.rs:9`) est la cible d'une ligne de matrice, quelle que soit sa source ; de même
       `LFO_TARGETS` et `lfo_target_named` dans `synth_preset.rs`.
     - `SynthPatch::velocity` est le niveau de crête, `note_velocity` la vélocité (`patch.rs:342`, `:370`).
     - Un même état, deux textes : `NO_SYNTHS` dit « No synth sounds loaded », `session_synth.rs:125` et `:350`
       « No synth presets loaded. » ; l'import annonce « synth preset(s) » dans l'historique et « synth sound(s) » à
       l'utilisateur (lignes 527, 529), l'export « Synth sounds ».
     - Noms de l'application JS dans les docs : `WorkletSynthVoice#sendUpdate()` (`synth_preset.rs:2`),
       « The `update` message `WorkletSynthVoice` sends » (ligne 463) ; docs qui ne font que répéter le nom
       (`C3_FREQ`, `MIN_NOTE_RATIO`, `SYNC_NOTE_HZ`, lignes 22-25 et 125).
     - `finite` ne vérifie pas qu'un nombre est fini (ci-dessus) ; dans `Layout::new`, la variable `page_beats` masque
       la fonction du même nom (`view/layout.rs:254`) ; `peak_velocity` réutilise `voice_accent` pour une autre
       grandeur (ligne 350).

### Nettoyage

344. **Code mort, docs fausses ou absentes.**
     - `TrackEditor::bottom` (`editors/layout.rs:237`) est calculé en production pour les seuls tests (d'où son
       `expect(dead_code)`).
     - `Rows::label` (`editors/layout.rs:77-83`) pousse un `Highlight` puis le change en texte vide : pousser le texte
       d'emblée.
     - `put_synth` ne fait que passer la main à `put_synths` (`session_synth.rs:262-270`).
     - La doc de `Layout::beats` (« The beats a full window shows », `view/layout.rs:288`) : c'est le nombre de temps
       montrés, moins au bout du motif.
     - `use` au milieu des constantes (`synth_preset.rs:38`) ; `use super::layout::*;` (`editors/tabs.rs:23`) ; deux
       lignes `use super::tables` (`editors/layout.rs:4-5`, `editors/tabs.rs:3-7`) ; chemins complets à côté d'un
       import (`crate::panel::dim()`, `session_synth.rs:350` ; `crate::canvas::text_width`, `editors/layout.rs:183` ;
       `crate::control::fmt`, `editors/tabs.rs:260`).
     - Sans doc : `row_h`, `slider`, `knob_bar`, `text` (`editors/layout.rs`) ; `fx_strip`, `sound_tab`, `lfo_strip`,
       `generation_slider` (`editors/tabs.rs`) ; `row_top`, `beat_width`, `box_x` (`view/layout.rs`) ;
       `SynthVoice::is_active`, `track`, `serial` ; `SynthPresets::get`, `len`, `is_empty`, `remove` ; `synth_layout`,
       `synth_items`. Ces accesseurs n'ont pas non plus `#[must_use]`.
345. **Petites choses.**
     - L'éditeur de synthé est construit deux fois par image (`synth_items` et `draw_synth`, `session_synth.rs:337`,
       `:353`), avec à chaque fois le tri des clés.
     - `legacy_modulation::upgraded` passe par `is_older` pour chaque note (via `synth_patch`, `pass.rs:309`), qui
       forme onze clés `format!` par appel.
     - `SynthPresets::keys()` alloue un `Vec` là où `iter()` suffit ; `add_missing` et `merged_synths` font `keys()`
       puis `get()`.
     - `filter2` fabrique un `Value::from(mode)` pour pouvoir appeler `choice` (`synth_preset.rs:413`).
     - `toggle_synth` filtre `plays.is_some()` puis fait `plays.unwrap_or_default()` (`session_synth.rs:120-122`) :
       `let Some((name, Some(plays)))`. `synth_value` change un NaN en 0 sans le dire (ligne 384).
     - Largeur des LED : `LED_W` (10), `10 * s` en littéral dans `tab_row` (`editors/layout.rs:138`), `12 * s` pour
       celle de l'assignation automatique (`editors/tabs.rs:170`).
     - `"File..."` (`editors/tabs.rs:184`) alors que la police a `…` (comme au constat 330).
     - `spot_at` indexe `pattern.tracks[track]` (`view/layout.rs:479`) borné par `self.tracks`, pas par le motif
       donné, quand `nearest_cell` prend le minimum des deux (ligne 398) : une `Layout` d'un autre motif ferait paniquer.
     - Conversions `as` : `bar_thumb` et `first_beat_at` (`view/layout.rs:335-346`), `open_hits as f64`
       (`editors/tabs.rs:572`), `ids.len().max(1) as i32` (`editors/layout.rs:134`).
346. **Tests.**
     - `session_synth.rs` : `fields.iter().position(|f| f == …).unwrap() as u16` sept fois, et
       `s.synth_editor.edit.as_ref().unwrap().draft` une dizaine : une aide.
     - `dsp/src/synth.rs` : la fermeture `held` (ligne 876) masque la fonction `held` et récrit `render` ; le rendu
       gauche/droite est récrit trois fois (lignes 879, 1029-1033) malgré `render` ; `SynthBypass { filter: true, env:
       true, .. }` cinq fois.
     - `synth_preset.rs` : `SynthNote { ratio: 1.0, velocity: …, pan: 0.0, bpm: 120.0 }` neuf fois.
     - Aucun test pour une deuxième duplication (constat 332), ni pour l'import d'un fichier qui mêle objets et autres
       valeurs (constat 337).

---

## Fin de la revue

Les 396 fichiers de `REVIEW_ORDER.txt` sont lus ; 346 constats en 20 lots. Rien n'a été corrigé.
