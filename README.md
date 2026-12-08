# Mandelbrot Studio

**Versione 0.8.5**

Esploratore dell'insieme di Mandelbrot scritto in Rust, per Windows, Linux e macOS
(processori Intel/AMD a 64 bit e ARM64). Calcola sul processore o sulla scheda grafica,
arriva a zoom di circa 10¹⁸⁰×, salva immagini e crea animazioni video a keyframe.

## Novità

- **0.8.0** – Icona dell'applicazione (Windows, Linux, macOS); controllo automatico degli
  aggiornamenti su GitHub con richiesta prima di scaricare; le sezioni Posizione, Iterazioni,
  Calcolo, Colori e Animazione sono finestre separate, agganciabili ai bordi o libere,
  gestite dal menu Visualizza.
- **0.7.0** – Precisione estesa oltre i 64 bit: zoom fino a circa 10¹⁸⁰× (prima circa
  10¹²×), con un avviso giallo quando è in uso. Coordinate e file salvati conservano tutte
  le cifre.
- **0.6.1** – Zoom animato per rotellina, tasti, doppio clic e rettangolo; velocità delle
  transizioni fissa (resta la casella per disattivarle); barra dei menu più alta; pulsante
  giorno/notte più grande e colorato.
- **0.5.0** – Modalità notte; scelta della posizione all'apertura (ultima o iniziale);
  transizione tra posizioni ispirata a mandelbrot.site; pannelli laterali riducibili;
  calcolo per perturbazione sulla scheda grafica, molto più veloce negli zoom profondi.

## Cosa fa

### Calcolo

- **Processore o scheda grafica** (tasto `G`). Il processore usa tutti i core. La scheda
  grafica (Vulkan, Metal o DirectX 12) sceglie da sola il metodo in base allo zoom:
  - singola precisione, velocissima, per gli zoom bassi;
  - **perturbazione** per quelli profondi: un'orbita di riferimento calcolata con
    precisione dal processore, e ogni pixel seguito come piccola differenza da essa (da 3 a
    10 volte più veloce della doppia precisione);
  - doppia precisione emulata e doppia nativa, selezionabili a mano nel riquadro «Calcolo».

  Se ci sono più schede grafiche si sceglie quale usare. All'avvio ogni metodo viene
  confrontato con il processore e usato solo se dà lo stesso risultato. Se la scheda non
  basta per lo zoom richiesto, il calcolo passa da solo al processore e il pannello lo dice.
- **Precisione estesa oltre i 64 bit.** Quando lo zoom supera i limiti dei numeri a 64 bit
  (circa 10¹³×), il programma passa da solo a un metodo con orbita di riferimento calcolata
  con tutte le cifre necessarie (fino a 704 bit) più la perturbazione. La scheda grafica lo
  usa finché i pixel distano almeno circa 10⁻³⁰; oltre lavora il processore, più
  lentamente. Quando è attivo compaiono:
  - un riquadro giallo **«PRECISIONE ESTESA ATTIVA · N bit»** in alto sull'immagine;
  - un messaggio nella barra in basso quando si attiva e quando si torna ai 64 bit;
  - la scritta «precisione estesa N bit» nella riga «Ultimo calcolo» e nella barra di stato.
- **Iterazioni**: cursore logaritmico (fino a 1.000.000), valore esatto (fino a 50 milioni),
  tasti `[` `]`, e un **valore consigliato** per la zona inquadrata. Il consiglio guarda sia
  i punti più lenti di un campione sia il **bordo dell'insieme**: segue il bordo fino a un
  pixel di distanza e misura quante iterazioni servono lì, così i mini-Mandelbrot non
  diventano macchie nere. Per impostazione predefinita viene applicato da solo (casella «Usa
  sempre le iterazioni consigliate»); altrimenti con un clic o il tasto `I`. I punti interni all'insieme vengono
  riconosciuti presto (controllo dei cicli), così molte iterazioni non rallentano inutilmente.

### Navigazione

- **Zoom con il mouse** (rotellina, rettangolo col tasto destro, doppio clic) **o con la
  tastiera** (`+`/`−`, `PagSu`/`PagGiù`, frecce, `Home`).
- **Zoom animato**: ogni zoom è breve e fluido e tiene fermo il punto indicato; più scatti
  rapidi si sommano. Il trascinamento segue il mouse senza ritardo.
- **Transizione tra posizioni**: andando a un preferito, a coordinate scritte, a un keyframe
  o alla vista iniziale la vista "vola" (zoom indietro, spostamento, zoom avanti), come su
  mandelbrot.site. Le immagini precedenti restano visibili sotto, in scala, e ogni nuova
  immagine compare in dissolvenza. Si disattiva in **Impostazioni → Transizione animata tra posizioni**.
- **Coordinate**: si scrivono a mano (Reale, Immaginaria, Zoom), si copiano e incollano, si
  salvano e ricaricano da file `.json` con tutte le cifre e si tengono tra i preferiti.

### Colori

- 10 palette predefinite, editor dei colori (aggiungi, togli, distribuisci, inverti, colore
  dell'interno), distribuzione lineare, radice quadrata o logaritmica, ripetizioni e
  spostamento.
- Le palette personalizzate si salvano, si eliminano, si esportano e si importano.

### Immagini

- **JPEG** con qualità da 1 a 100, **TIFF** senza compressione o con LZW, Deflate o
  PackBits, **PNG**.
- Qualsiasi risoluzione fino a 30.000 pixel per lato, con antialiasing fino a 4×4 campioni
  per pixel.

### Animazioni

- **Keyframe**: ognuno memorizza posizione, zoom, iterazioni e palette. Tra due keyframe lo
  zoom è fluido (andamento morbido, costante, in accelerazione o in rallentamento) e i colori
  sfumano da una palette all'altra; in più si può far scorrere la palette (ciclo dei colori).
- Anteprima nella finestra; le animazioni si salvano e ricaricano su file.
- **Esportazione video** da 640×360 a 8K (o personalizzata), a 24, 25, 30, 50 o 60
  fotogrammi al secondo, con antialiasing fino a 3×3:
  - **H.264** o **H.265/HEVC** in MP4, codificati dalla **scheda grafica** (NVIDIA NVENC,
    AMD AMF, Intel Quick Sync, Apple VideoToolbox, VA-API su Linux), con qualità costante
    (0–51) o bitrate, e velocità di codifica;
  - **RAW** RGB non compresso, con un file `.txt` che ne descrive il formato;
  - sequenza di immagini **TIFF**.

### Interfaccia

- **Finestre separate e agganciabili**: Posizione, Iterazioni, Calcolo, Colori e Animazione sono
  finestre separate. Trascinando la linguetta si agganciano ai bordi, una sopra l'altra o
  come schede affiancate, oppure si lasciano libere sopra il frattale; si chiudono con la ×.
  Il menu **Visualizza** le mostra e nasconde (anche con `F3`…`F7`; `F2` le nasconde e le
  riporta tutte), e ripristina la disposizione iniziale. La disposizione viene ricordata
  alla riapertura.
- Il programma si apre a tutto schermo (finestra ingrandita); `F11` o **Visualizza → Schermo
  intero** passa allo schermo intero senza bordi. La guida dei comandi si apre al centro.
- Menu **Impostazioni**: aspetto (chiaro, notte o come il sistema; anche con il pulsante
  🌙/☀ in alto a destra), posizione all'apertura (ultima usata o vista iniziale),
  transizioni animate sì/no (solo qui), controllo degli aggiornamenti.

## Aggiornamenti

All'avvio il programma controlla su GitHub
([villataf/Mandelbrot_Studio](https://github.com/villataf/Mandelbrot_Studio/releases)) se
c'è una versione più recente. Se c'è, chiede se scaricarla: **Scarica** apre nel browser
l'archivio adatto al computer (Windows, Linux o macOS, Intel/AMD o ARM), **Novità** mostra la
pagina della versione, **Salta questa versione** non la ripropone più. Non scarica né
installa nulla da solo. Il controllo si fa anche a mano da **Aiuto → Controlla
aggiornamenti…** e si può disattivare in **Impostazioni**. Usa il programma `curl` del
sistema (su Windows, in sua mancanza, PowerShell).

## Installazione e icona

- **Windows**: l'icona è dentro il programma (`mandelbrot-studio.exe`); basta estrarre
  l'archivio e avviarlo.
- **Linux**: estrai l'archivio e lancia `sh installa.sh`. Copia il programma in
  `~/.local/bin`, l'icona nel tema delle icone e aggiunge «Mandelbrot Studio» al menu delle
  applicazioni (serve perché l'icona compaia anche con Wayland).
- **macOS**: l'archivio contiene «Mandelbrot Studio.app» con l'icona; trascinalo in
  Applicazioni. Per crearlo da sé dopo aver compilato: `sh assets/macos/crea-app.sh`.

Le icone (`assets/icon-*.png`, `assets/icon.ico`) sono disegnate dal programma stesso con
`cargo test make_icon_files -- --ignored`.

## Requisiti

- Una scheda grafica con Vulkan, Metal o DirectX 12 per il calcolo sulla GPU (senza, il
  programma usa il processore).
- Per H.264/H.265 serve **ffmpeg** con i codificatori hardware (le build complete per
  Windows, Homebrew su macOS, il pacchetto della distribuzione su Linux). Il programma lo
  cerca accanto a sé, nel `PATH` e nelle cartelle abituali, altrimenti si indica il percorso
  nel pannello «Esporta video». All'avvio prova ogni codificatore e mostra quali funzionano
  davvero; se nessuno della scheda grafica funziona lo dice e propone quello del processore.
- RAW, TIFF e le immagini non hanno bisogno di ffmpeg.

## Compilare

Serve Rust (https://rustup.rs).

```
cargo build --release
cargo test
```

Il programma si trova in `target/release/`. Su Linux servono anche le librerie di sviluppo
di X11/Wayland (`libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev
libxi-dev libgl1-mesa-dev`).

Su GitHub, `.github/workflows/build.yml` compila e prova a ogni modifica tutte e sei le
versioni (Windows, Linux e macOS, ciascuno per Intel/AMD e ARM64);
`.github/workflows/release.yml`, quando si pubblica una Release (o un'etichetta `v…`),
carica nella Release gli archivi
`mandelbrot-studio-windows-amd64.zip`, `…-linux-arm64.tar.gz`, `…-macos-apple-silicon.tar.gz`
e così via, che il controllo degli aggiornamenti riconosce.

## Comandi

| Mouse | |
|---|---|
| Rotellina | zoom animato nel punto indicato |
| Trascina (sinistro) | sposta |
| Trascina (destro) | zoom sul rettangolo |
| Doppio clic sinistro / destro | ingrandisci / riduci 2× |
| Clic con la rotellina | centra |

| Tastiera | |
|---|---|
| `+` `−` `PagSu` `PagGiù` | zoom (con Maiusc a passi piccoli) |
| Frecce | sposta (con Maiusc a passi piccoli) |
| `Home` | vista iniziale |
| `[` `]` | meno / più iterazioni |
| `I` | iterazioni consigliate |
| `G` | GPU / CPU |
| `K` | aggiungi keyframe |
| `Spazio` | anteprima animazione / pausa |
| `C` | copia coordinate |
| `Ctrl+S` | salva immagine |
| `Ctrl+Maiusc+S` / `Ctrl+O` | salva / carica coordinate |
| `Esc` | chiudi anteprima o finestre, ferma una transizione |
| `F1` | guida |
| `F2` | nascondi / mostra tutte le finestre |
| `F3` `F4` `F5` `F6` `F7` | mostra o nascondi Posizione, Iterazioni, Calcolo, Colori, Animazione |
| `F11` | schermo intero sì / no |

## File e impostazioni

- Impostazioni (`impostazioni.json`, con i preferiti) e palette personalizzate
  (`palette.json`) stanno nella cartella `mandelbrot-studio` della configurazione
  dell'utente: `%APPDATA%` su Windows, `~/.config` su Linux,
  `~/Library/Application Support` su macOS.
- Coordinate: file `.json` con centro (tutte le cifre), scala, zoom, iterazioni e colori.
- Animazioni: file `.mandelanim.json` con keyframe e impostazioni video.
- Palette: file `.palette.json`.

## Opzioni da riga di comando

- `--diagnostica`: elenca le schede grafiche, confronta i loro risultati con il processore
  e prova i codificatori video.
- `--prova-esportazione <cartella>`: salva immagini JPEG/TIFF e una breve animazione in
  H.264, H.265, RAW e TIFF per verificare tutta la catena.
- `--confronto <re> <im> <scala> <iterazioni> [larghezza altezza [cartella]]`: misura i tempi
  del processore e di ogni metodo della scheda grafica su una vista e quanto concordano;
  con una cartella salva anche le immagini.
- `--cartella-impostazioni <cartella>`: usa un'altra cartella per impostazioni e palette
  (per esempio per una copia portatile).

## Limiti noti

- Zoom massimo circa 10¹⁸⁰×. Oltre pixel di circa 10⁻³⁰ il calcolo è solo sul processore,
  quindi più lento.
- ffmpeg non è incluso: va installato a parte per H.264/H.265.
- Le versioni per Linux, macOS e ARM64 sono preparate per la compilazione automatica su
  GitHub ma non sono state provate su quei sistemi.

## Licenza

GNU GPL v3 o successiva (vedi `LICENSE`).
