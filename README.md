# Colourful Ascension

Mod per **Elden Ring Nightreign**: colori per skin e interfaccia, un'Arena con 151 boss, Boss Rush, reliquie da modificare e una Tavola Rotonda al tramonto. Si usa tutto dentro il gioco e non serve nessun'altra mod.

![Il launcher, con il pulsante Installa](immagini/launcher.webp)

**[Scarica l'ultima versione](https://github.com/Natsu975/Colourful-Ascension/releases/latest)**

- [Installazione](#installazione)
- [Daybreak, se la vuoi](#daybreak-se-la-vuoi)
- [Funzioni](#funzioni)
- [Limiti noti](#limiti-noti)

## Installazione

Serve solo il gioco su Steam.

1. Scarica `Colourfull.Ascension.zip` dalla pagina [Releases](https://github.com/Natsu975/Colourful-Ascension/releases/latest) ed estrai il file.
2. Apri `Colourful Ascension.exe`: è già il launcher.
3. Premi **Installa**. Quando il pulsante diventa **Gioca**, è pronta.

Da lì in poi c'è l'icona **Colourful Ascension** sul desktop.

La prima volta il launcher può fare due domande:

- **Vuoi giocare con gli altri?** Si usa il server di Church Guard. Il suo file non è nostro e non è incluso: scaricalo [da Nexus](https://www.nexusmods.com/eldenringnightreign/mods/505) e sceglilo quando il launcher lo chiede, anche ancora dentro allo zip. Se hai già Daybreak lo prende da lì. Senza si gioca da soli, e per aggiungerlo dopo basta copiare `cl_server_redirector.dll` nella cartella `server`. Ci si incontra fra chi ha questa mod.
- **Da dove vuoi partire?** La mod usa un salvataggio a parte, `NR0000.ca2`: puoi partire da una copia dei tuoi progressi o da zero. Quello del gioco non viene toccato.

**Avvisi di Windows:** il file non è firmato, quindi Windows può mostrare un avviso. Anche l'antivirus può insospettirsi, perché la mod entra nel gioco mentre si apre. Se non parte, premi **Log**: c'è scritto il motivo.

**Dove va:** in una cartella `Colourful Ascension`, accanto a quella di Daybreak se ce l'hai, oppure in quella del tuo utente. Per metterla altrove trascina una cartella sopra il programma scaricato.

**Se vieni da Daybreak:** colori, preset, skin aggiunte e punti dell'arena si copiano da soli. La cartella di Daybreak e la versione vecchia della mod restano come sono. Chi vuole restare con Daybreak tenga la 1.17.0.

**Per aggiornare** premi **Aggiorna** nel launcher: scarica la versione nuova, controlla che il file sia integro e la installa. Colori, impostazioni e posto dell'icona restano quelli.

**Per toglierla** cancella la cartella `Colourful Ascension` e i collegamenti sul desktop e nel menu Start.

**Se il server non va** c'è `Avvia con Seamless.bat`: serve Seamless Co-op per Nightreign, con la cartella `SeamlessCoop` dentro `seamless`.

## Daybreak, se la vuoi

Daybreak si può accendere **sopra questa mod**, come aggiunta facoltativa: boss, armi, reliquie, eventi e 82 boss in più nell'arena. Restano i nostri cielo, luci, Tavola Rotonda, menu, schermata del titolo e launcher. Non è nella mod, **la aggiunge ognuno da sé**, una volta sola:

1. Scarica Daybreak 2.1.9 Hotfix-1 dalla pagina di chi lo fa ed estrailo in una cartella.
2. Nel launcher premi **Aggiungi Daybreak**. Se te la chiede, indica quella cartella.
3. Aspetta qualche minuto. Servono 7 GB liberi.
4. Premi **Gioca**. La cartella che hai scaricato non serve più e si può cancellare.

Poi lo stesso pulsante la accende e la spegne.
- **Spenta**, la mod è come se non ci fosse.
- **Accesa**, ha un salvataggio suo (`NR0000.cb2`), che la prima volta parte da quello della mod. Quello che si ottiene da una parte non passa all'altra.
- **In gruppo** la scelta deve essere uguale per tutti: sul server chi la ha accesa e chi no non si incontrano.

Chi aveva già aggiunto boss e armi con una versione di prima deve rifarlo una volta: il pulsante diventa **Aggiorna Daybreak**.

![I passaggi scritti nel launcher](immagini/boss-e-armi.webp)

## Funzioni

![Cinque personaggi con le skin ricolorate](immagini/personaggi.jpg)

### Colori delle skin
Allo specchio, in **Cambia aspetto**, premi **2**.
- Ricolora tutta la skin, una categoria (vestiti, armatura, cuoio, pelle, capelli, accessori, armi) o una singola parte
- Scegli il colore dalla tavolozza o scrivendo il codice
- Il tasto **Selettore colore** in alto apre il quadro con tutte le tinte
- Accanto, il tasto **Palette** apre 256 palette pronte, divise in 16 famiglie: un clic veste tutta la skin, pelle e capelli restano quelli veri
- Barre della **Luminosità** e della **Lucidità**: ogni pezzo può diventare più opaco o più lucido
- Si usa con mouse, controller o sola tastiera: frecce per muoversi, **F** sceglie, **Q** torna indietro, **4** salva, **3** apre il selettore, **W A S D** la tinta, **1** e **2** la luce
- 32 colori pronti per la pelle, 32 per i capelli e 8 preset salvabili per ogni skin
- Una skin in più per il Selvaggio, l'armatura del drago: il launcher la prepara da solo al primo avvio e si sceglie allo specchio
- Elenco dei colori già usati e ritorno all'originale, per una parte o per tutto
- Anteprima dal vivo sul personaggio; i colori restano anche al riavvio

![Finestra dei colori della skin allo specchio](immagini/colori-skin.jpg)

Con il selettore aperto:

![Selettore di colore aperto](immagini/selettore-colore.jpg)

### Colori dell'interfaccia
Dal menu di pausa, premi **4**.
- Un colore per tutti i menu, oppure separato per finestre, tasti, icone, mappa e schermata di gioco
- 32 varianti pronte, dal tasto **Palette**
- Scheda **Giocatori**: un colore ciascuno per te e i due compagni
- Le **aquile** che vi portano in partita, e la loro scia, prendono il colore di Giocatore 1

![Finestra dei colori dell'interfaccia](immagini/colori-interfaccia.jpg)

![Scheda Giocatori](immagini/colori-giocatori.jpg)

### Arena
Nella lista delle spedizioni c'è la voce **Arena**: scegli contro chi combattere e ci arrivi subito, senza i primi due giorni.

- **151 boss**, sei armi a scelta con effetti e rarità, passive, reliquie e difficoltà fino alla Profondità 5
- **Boss Rush** *(di kyrei71)*: nove boss in una torre di tre piani, poi un Signore della Notte a sorte
- **Torre** *(di kyrei71)*: si sale a piedi, tre boss per piano, con piani a tema, mercante e invasori
- **Penombra** *(di kyrei71)*: la graduatoria della Boss Rush, da 0 a 9999 punti
- **Mod menu**, in ogni spedizione: giocatore, nemici, bersaglio, movimento e mondo

Tutti i dettagli, e cosa è ancora da provare, sono in **[ARENA.md](ARENA.md)**.

### Reliquie
- Finestra dentro il gioco per modificare la reliquia selezionata: **F6** con tastiera e mouse, **RT** (nel menu delle reliquie) con il controller
- Tutti gli effetti sempre in vista; mostra solo buff e malus permessi, con icone, ricerca e categorie
- Si può cambiare il colore della reliquia o **crearne una da zero** *(sperimentale)*
- **Valid check**: controlla tutte le reliquie; in rosso quelle non in regola, in giallo quelle da verificare
- Un indicatore verde o rosso dice se la reliquia è in regola
- Aggiungendo un buff, una reliquia piccola diventa da sola quella più grande
- Le modifiche si salvano da sole quando chiudi, se la reliquia è in regola

![Finestra per modificare una reliquia](immagini/reliquie.jpg)

### Abilità
- **Giustiziere:** la bestia della ulti segue la palette della skin, zona per zona

![Zone della bestia del Giustiziere](immagini/abilita-giustiziere.jpg)

- **Rediviva:** fiamme delle evocazioni e spiriti con i colori della skin o scelti da te, con anteprima *(sperimentale)*

![Colori delle evocazioni della Rediviva](immagini/abilita-rediviva.jpg)

### Schermata del titolo e Tavola Rotonda
- **COLOURFULL ASCENSION** incisa nella pietra, con la runa che pulsa: parte in bianco e nero e prende colore quando premi un tasto *(di kyrei71)*
- **Statua del drago** nel campo di prova: da lì si parte per una spedizione, come dal tavolo
- **Cielo al tramonto**, e in lontananza sul mare la **torre** della Boss Rush

### Launcher
- **Installa**, **Gioca** e **Aggiorna** nella stessa finestra; i pulsanti si riempiono di verde mentre lavorano
- **Log**: una console che mostra in diretta cosa succede, senza i tuoi dati
- Si usa con mouse, rotella, tastiera e controller

### In multigiocatore
- Gli amici che hanno la mod vedono i tuoi colori e tu i loro

## Limiti noti

- È stata provata in gioco da soli, **non ancora in gruppo**
- Il launcher e i boss e le armi di Elden Ring sono nuovi e ancora poco provati
- Non va usata insieme a Daybreak
- Se due giocatori usano la stessa skin, i colori possono coincidere
- Alcune parti possono avere un nome poco preciso o restare del colore originale
- Al Colosseo dell'Arena compare un mostro solo: dei boss in coppia o in gruppo se ne vede uno

## Chi la fa

| Chi | Parte |
|---|---|
| Natsu975 | personaggi, colori, launcher, motore dell'arena |
| kyrei71 | reliquie, schermata del titolo, Boss Rush, Torre e catalogo dell'arena |
| Tonarex98 | collaboratore |

Il codice è in questo archivio: [COMPILARE.md](COMPILARE.md) spiega come compilarlo.

## Note e licenza

Progetto amatoriale non ufficiale, non collegato a FromSoftware, Bandai Namco, Daybreak o Church Guard. Usala a tuo rischio e fai prima una copia dei salvataggi. Fino al 30-12-2026 si chiamava Daybreak-Qol.

L'avvio usa parti di [me3](https://github.com/garyttierney/me3) di garyttierney (licenza MIT), incluse: non va installato. Il cielo parte da un'immagine di [Poly Haven](https://polyhaven.com/a/qwantani_dusk_2_puresky) (CC0). Le altre licenze sono in [LICENZE-DI-ALTRI.md](LICENZE-DI-ALTRI.md).

Il codice della mod e del launcher è sotto [licenza MIT](LICENSE). Sono esclusi il pannello e i dati delle reliquie, che sono di kyrei71 e usati con il suo consenso, e i file derivati dal gioco (schermate, mappe ed eventi), i cui diritti sono di FromSoftware.
