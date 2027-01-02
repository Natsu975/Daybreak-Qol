# Compilare la mod

Serve Rust per Windows (`x86_64-pc-windows-msvc`). Per gli strumenti servono Python 3 e numpy.

## Cosa c'è

- `skin-mod/`: la mod (DLL, funzione iniziale `skin_init`)
- `installatore/`: l'exe che si scarica. È il launcher con la mod dentro: il suo `main.rs` fa il pulsante «Installa»
- `installatore/gioca/`: il launcher, usato sia come libreria dall'exe qui sopra sia come `Colourful Ascension.exe` nella cartella della mod: trova il gioco, lo avvia fermo e ci mette la libreria. La finestra è in `disegno.rs` e `finestra.rs`, la console in `registro.rs`, la preparazione di boss e armi in `boss.rs` e `archivi.rs`, l'aggiornamento in `novita.rs`
- `installatore/avvio/`: `avvio.dll`, la libreria: file della mod, salvataggio a parte, rete. Viene da me3 0.14.0 (MIT), ridotto a Nightreign
- `strumenti/`: gli script che generano la schermata dei colori e le zone delle texture

## La mod

```
cd skin-mod
cargo test
cargo build --release
```

Il risultato è `target/release/skin_personalizzate.dll`.

## L'exe che si scarica

Incorpora dei file che qui non ci sono, perché derivano dal gioco o sono di altri autori. Prima di compilarlo mettili in `installatore/dati/`:

- `skin_personalizzate.dll`: compilata qui sopra
- `avvio.dll` e `gioca.exe`: `cargo build --release` in `avvio/` e in `gioca/`. `gioca.exe` va rifatto e ricopiato a ogni modifica del launcher, prima di compilare l'exe che lo contiene
- `boss_e_armi.dat`: elenco, impronte e differenze del pacchetto di boss e armi. Lo scrive la prova `scrivi_dati` in `gioca/` (le cartelle da indicare sono scritte sopra la prova); `prepara_davvero` rifà il pacchetto da quel file e controlla che esca uguale. Va rifatto quando cambiano il pacchetto, Daybreak o il gioco
- `drago.lzms`: la parte nostra della skin del drago (modello, texture, pesi), già compressa. Il resto lo prende il launcher dal costume di Wylder nel gioco (`gioca/src/drago.rs`). Lo scrive la prova `drago::prove::scrivi_dati`, `prepara_davvero` lo rimonta e controlla che esca uguale
- `01_071_SkinEditor.gfx`: generata con `strumenti/crea_gfx.py` dal file `01_070_CommandList.gfx` del gioco
- `intro/`: la schermata del titolo. `intro.bin` esce dalla pagina "Prova intro.html" (Esporta per il gioco), gli altri quattro da `strumenti/crea_intro.py`
- `salto/`: i quattro file dell'arena, creati con `strumenti/crea_salto_arena.py` (all'inizio dello script c'è come si usa)
- `colosseo/`: i modelli dell'arena (`solo/`) e del Boss Rush (`rush/`), e i dialoghi col mercante, creati con `strumenti/crea_boss_rush.py`; poi la torre (`torre/`, e quattro file in più in `solo/`), creata con `strumenti/crea_torre.py`
- `statua/`: la statua del drago nel campo di prova (oggetto, texture, urti e mappa della Tavola Rotonda), creata con `strumenti/statua/porta.py`; le impostazioni sono in `strumenti/statua/impostazioni/`
- `cielo/`: il cielo della Tavola Rotonda, creato con `strumenti/statua/cielo.py` (modo `vero`) da [Qwantani Dusk 2](https://polyhaven.com/a/qwantani_dusk_2_puresky) di Poly Haven (CC0) e nuvole generate in locale

`strumenti/boss_rush.txt` è già nel progetto: si rifà con `strumenti/crea_gruppi_rush.py` solo se cambia il catalogo.

Tutti questi file nascono da quelli originali del gioco, presi dai suoi archivi. Il file del server di Church Guard non va mai messo qui: il launcher lo prende dal PC di chi installa. Poi:

```
cd installatore
cargo test
cargo build --release
```

Il risultato è `target/release/colourful-ascension.exe`. `build.rs` comprime da solo dll e programma (LZMS di Windows, si riaprono durante l'installazione). Lo zip della release è di circa 40 MB.

Il giro completo dell'avvio si prova su un gioco finto: in `avvio/` `cargo build --release --lib --examples`, poi in `gioca/` `cargo test --release -- --include-ignored` con `CA_AVVIO_DLL` (la dll) e `CA_FINTO` (la cartella `examples` compilata).

## Pubblicare una release

- L'etichetta è la versione scritta in `installatore/Cargo.toml` e in `installatore/gioca/Cargo.toml` (es. `v1.11.0`): la legge l'aggiornamento automatico.
- Compila con `CARGO_ENCODED_RUSTFLAGS=--remap-path-prefix=<cartella .cargo>=cargo`: anche in `avvio/` e `gioca/`, se no nei file resta il nome utente di chi compila.
- Rinomina il programma in `Colourful Ascension.exe` e mettilo, da solo, in `Colourfull.Ascension.zip`: è l'unico file da allegare.
- Chi aggiorna lancia l'exe nuovo con la cartella della mod e `--aggiornato`: si installa da solo, senza domande, e non tocca l'icona sul desktop.

## Prima di modificare

Scarica sempre l'ultima versione con `git pull`. Gli indirizzi di memoria nel codice valgono per la versione del gioco 1.03.3: dopo un aggiornamento vanno ricontrollati.
