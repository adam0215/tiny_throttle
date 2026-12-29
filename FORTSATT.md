# Tiny Throttle i Blood

Den självständiga kopian ligger i `/Users/adamgustafsson/Code/Blood/tiny_throttle`. Spel, simulering, Studio, labb, scenbygge och modellverktyg är skrivna i Blood 0.0.25. Grafikprogrammen är skrivna för Metal. `scripts` innehåller korta anrop för skalet. [Filmguiden](engine/review/README.md) använder två HTML-mallar med JavaScript för rapporterna som öppnas i webbläsaren. Blood anropar macOS-ramverk, SDL3, libusb och Opus direkt. Databasen använder [bsqlite](package.lock). Inga steg för Cargo eller Rust ingår i bygget.

## Spela

Öppna [Tiny Throttle.app](target/Tiny%20Throttle.app) i Finder för att spela direkt. Genvägen i `target/release` pekar på samma app. [Ikonverktyget](engine/tools/icon.blood) ritar Scout sedd uppifrån på en orange bakgrund. **Tiny Throttle.command** bygger från källkod och startar spelet. **Frottle Studio.command** öppnar editorn. Starta en befintlig version från terminalen med följande kommandon.

```sh
cd /Users/adamgustafsson/Code/Blood/tiny_throttle
./target/tiny_throttle --smoke
./target/tiny_throttle
```

Med `scripts/bundle` bygger du om **target/Tiny Throttle.app** från aktuell källkod. Den innehåller sina egna resurser och dynamiska bibliotek. Appen är lokalt signerad för den här Macen. SDL3 och libusb i just det här bygget anger macOS 27.0 som lägsta version. Ingen notarisering har gjorts. Ljus och terräng lagras i `~/Library/Caches/Tiny Throttle Blood/lighting` vid spel från appen och i `target/lighting` vid spel från källträdet. När du besöker en värld med en äldre ljuscache beräknas den på nytt. Sparade flygningar och inställningar ligger separat.

[README](README.md) beskriver installation, kontroller och inspelning. [AGENTS.md](AGENTS.md) beskriver arkitekturen. Läs [Blood-skillen](https://github.com/anomalyco/blood/blob/dev/skills/blood/SKILL.md) inför fortsatt utveckling. Den lokala versionen ligger i `~/.blood/default/share/skill/SKILL.md`.

Om det saknas en Blood-profil kan spelet läsa tidigare inställningar och flygtid från Rust-versionen. En databas med enbart flygtid fungerar också. Sparade inställningar och flygtid skrivs till `~/Library/Application Support/Tiny Throttle Blood/pilot.sqlite`. [Profilsparandet](engine/pilot/store.blood) räknar bara den tid respektive fönster tillfört sedan förra lyckade transaktionen. En gammal, oförändrad profil kan därmed stängas utan att skriva över nya inställningar i ett annat fönster.

Före ett appbyte kör [paketeraren](engine/tools/bundle.blood) spelets `--check-assets` med ett eget [filsystemslager i Blood](game/bundle.blood) som registrerar resurserna när spelet läser dem. Verktyget packar enbart dessa resurser och kontrollerar dem igen från den signerade appen. Du kan köra `./target/tiny_throttle --check-assets` separat för att se filnamn och kontrollsummor.

## Arbeta vidare

- [Flygkärnan](engine/flight/README.md) kör 500 Hz. Spelet och [labbet](scenarios/README.md) delar samma steg och kontaktfrågor. Klockan lämnar över en linjär följd av steg som konsumeras en gång. [Bildkärnan](engine/frame) väljer synliga objekt fyra åt gången med SIMD. Paketens behörigheter håller I/O och GPU-anrop utanför de två kärnorna.
- [Scenbygget](engine/world/README.md) skapar fem världar. Vid världsbyte förbereder separata Blood-uppgifter scen och Metal-program samtidigt. [Ljusberäkningen](engine/lighting/bake.blood) delar upp arbetet med ljusprover, mark och reflektioner. [SIMD-koden](engine/lighting/probes.blood) jämför fyra ljusprover åt gången med närmaste yta. Under flygning kan [synlighet och gräs](engine/render/culling.blood) beräknas medan värdtråden skickar skuggor och reflektioner till GPU:n. [Renderingsguiden](engine/render/README.md) visar hur man kan kontrollera bild och tid.
- [Kontrollerna](game/controls.blood) skiljer kalibrerad gas från en spak som tillfälligt används för menyn. Efter återanslutning krävs faktisk tomgång. Spelet stöder Xbox via USB och spelkontroller som SDL3 känner igen. [Rune](engine/overlay) använder en lokal kopia av [Inter](art/fonts/README.md).
- [Studio](engine/studio/README.md) har separata historiker för varje värld. En ordnad kö sparar och kontrollerar att redigeringarna kan spelas upp före filbyte. [Granskning](engine/review/README.md) täcker inspelningar, röstanteckningar och uppspelning. [Modellguiden](art/README.md) visar hur Blood bygger om scenernas geometri från recept och skapar redigerbara Blender-projekt.

## Jämförelse med originalet

Utgångspunkten var Rust-trädet vid `ef198bb` med lokala ändringar i `src/rehearsal/trailer.rs`, `src/world.rs`, `src/world/mesh.rs`, `src/world/radio.rs` och `src/world/radio_hits.in`. Proverna kördes på Apple M1. Mätningarna gäller testfallen nedan.

Den senaste [kontrollen](target/verification/check-d2-assets.log) godkände 822 tester, varav 403 kördes på nytt och 419 hade sparade resultat. Alla fyra separata tidsprov för CPU:n gick igenom. Den [portabla kontrollen](target/verification/check-d2-subset-portable.log) kördes på Mac före ändringen av paketeringen och godkände 545 tester samt två separata startprov.

| Område | Kontrollerat |
| --- | --- |
| [Flygning](scenarios/README.md) | 46 banor med 21 528 fysiksteg. Varje registrerat mätvärde på varje steg stämde. Det separata flygprovet jämförde 277 200 värden över 3 300 bilder. |
| [Ljud](game/listen_tests.blood) | Tio WAV-filer med 7 863 924 PCM16-sampel stämde byte för byte. Efter optimeringen av ljudstrålarna gav 46 500 jämförda ljudfält samma bitmönster som tidigare. |
| [Ljudutgång](game/speaker.blood) | I ett 20 sekunder långt avsnitt av skärminspelningen föll 256 av 1 024 stereorutor bort i 936 av 936 perioder. Första byggversionen gav samma fel vid uppspelning. [Utgångsprovet](engine/platform/audio_trace.blood) jämförde efter rättningen 223 232 stereorutor inklusive uppstarten i Varvets FPV-vy. Alla 94 208 aktiva rutor var bitidentiska. Inga ändrade rutor eller brister i kön. Ljudet fungerade även vid spelarens omprov på Macens högtalare. |
| [Signerad app](engine/tools/bundle.blood) | Spelet läste in 141 filer, totalt 59 020 363 byte. Alla SHA-256-värden i den signerade appen stämde med källorna. Sju tomma filer, ett saknat typsnitt och en symbolisk länk provades var för sig. Samtliga nio fall stoppade bytet av app. En ovidkommande PCM-fil i en arbetsmapp lämnades utanför. |
| [Material](engine/surfaces/bake_tests.blood) | 40 material med nio upplösningar per material stämde byte för byte med version 36 av originalets materialbibliotek. Sammanlagt 13 980 960 byte. |
| [Terräng](engine/world/ground.blood) | 247 delresultat med 7 368 732 byte stämde. |
| [Ljus](engine/lighting/bake.blood) | Snabb och slutlig bakning av fem världar. Totalt 72 delresultat med 429 675 476 byte. Alla 450 412 använda ytor stämde efter uppslagning på mottagare och sida. Packningsordningen ändrar utfyllnad och höjd i tre ljuskartor. |
| [Ljuscache](engine/workers/cache.blood) | Alla 549 jämförda filer gav identiskt innehåll efter uppackning. Med gemensamt materialbibliotek minskade lagringen från 410 160 428 till 98 118 813 byte (76,1 procent). |
| [Vatten](engine/world/whitecaps.blood) | 268 702 droppar över 7 260 bilder stämde bit för bit med den fullständiga beräkningen. Skärets stänk använder en egen rumsindelning efter uppladdningen till GPU:n. |
| [Modeller](art/README.md) | Alla 82 modellpaket och alla tio OBJ-recept stämde byte för byte. Recepten producerar 67 delar och 68 459 trianglar. Alla 19 exporterade `.blend`-projekt öppnades i Blender 5.3.1. De tio arbetsbänkarna gav exakt samma OBJ-filer vid återexport. |
| [Inspelning](engine/review/README.md) | Ett syntetiskt timprov med 252 000 positioner och individuella rotorvinklar gav 5 455 949 byte rörelsedata och 242 891 byte index. Den sista positionen kunde läsas tillbaka exakt. Ett separat timprov gav 172 800 000 sampel i 30 Opus-filer. |

## Ljus och lagring

Blood läser fyra ljusfält parallellt med `all`. Fält på minst 2 MiB delas samtidigt upp i oberoende Zstandard-ramar på högst 1 MiB. Varje uppgift skriver till sin egen del av resultatet. Läsaren kontrollerar ramarna och hela fältets kontrollsumma. Vid en skadad post beräknas bara det som saknas för den aktuella scenen.

Vi mätte samma slutliga ljusberäkning på Apple M1 med sex arbetstrådar. Båda byggena är skrivna i Blood. Jämförelsebygget sparar okomprimerade fält. Tabellen visar millisekunder för första beräkningen i en tom katalog och medianen av nio återläsningar i samma katalog. Den omfattar ljus och material. Uppladdning till Metal och tid till första spelbara bild ligger utanför mätningen.

| Värld | Första, okomprimerat | Första, nytt | Återbesök, okomprimerat | Återbesök, nytt |
| --- | ---: | ---: | ---: | ---: |
| Blueprint | 599,77 | 373,88 | 11,85 | 11,45 |
| Varvet | 1 466,26 | 819,56 | 76,41 | 46,19 |
| Äppelbacken | 3 770,75 | 1 721,65 | 169,84 | 102,22 |
| Skäret | 1 292,40 | 760,45 | 64,00 | 38,49 |
| Köket | 4 264,89 | 2 684,51 | 13,96 | 13,53 |

Den största tidsvinsten vid återbesök uppmättes i Äppelbacken. Skillnaderna i Blueprint och Köket var under en halv millisekund. De kan ligga inom normal variation.

## Bildtider på Apple M1

Vi mätte samma kamerabanor i releasebyggen med 4× MSAA i 2 560 × 1 440. Varje version fick tre varv per värld och totalt 9 000 mätta bilder. Värdena nedan avser millisekunder för 1 800 bilder per rad och version. Rådata i nanosekunder finns i `target/laps/rust-reference` och `target/laps/verified-3` i den lokala kopian.

| Värld | Rust medel | Rust p95 | Blood medel | Blood p95 | Godkända Blood-varv |
| --- | ---: | ---: | ---: | ---: | ---: |
| Blueprint | 7,628 | 9,571 | 6,520 | 7,907 | 3/3 |
| Varvet | 11,246 | 13,370 | 10,384 | 11,895 | 3/3 |
| Äppelbacken | 11,954 | 15,499 | 10,844 | 13,691 | 3/3 |
| Skäret | 13,063 | 16,011 | 11,676 | 14,021 | 3/3 |
| Köket | 12,818 | 14,913 | 11,094 | 12,763 | 3/3 |

Blood klarade både medel och p95 inom 14,29 ms på samtliga 15 varv. Rust klarade gränsen på sex av 15 varv, alla i Blueprint och Varvet. Båda mätserierna kördes på samma Mac vid olika tidpunkter. Även den tidigare Blood-serien i `target/laps/native-3` klarade 15 av 15 varv. I ett separat försök med tre sätt att rita propellrarna överskred alla varianter p95-gränsen i Köket och Skäret. Rådata ligger i `target/laps/raster-cost`. Belastning och temperatur kan påverka resultatet. Den senaste ordinarie mätningen gjordes före tillägget av resurskontrollen i paketeringen.

## Bild och interaktion

- [Alla 169 kameror](target/photos/all169/rgb.csv) jämfördes i 2 560 × 1 440. Namn och ordning, 1 183 kameravärden och 2 704 koefficienter i projektionsmatriserna stämde numeriskt. Positiv och negativ nolla räknades som samma tal.
- Över 623 001 600 pixlar var den genomsnittliga absoluta skillnaden 0,0794 steg på en 8-bitars färgkanal. Den största avvikelsen per pixel låg vid p95 på högst två steg i alla vyer. 0,0226 procent av pixlarna avvek med mer än åtta steg. Störst andel med den avvikelsen fanns i `skaret/detail` med 0,4965 procent, främst i fogarna mellan gatstenar. Största enskilda skillnaden i hela serien var 216.
- Uppspelning med en förskjuten eller sned projektionsmatris har ett [eget prov](engine/world/view.blood) som kontrollerar att siktlinjerna träffar rätt pixel efter återprojektion.
- På kameran `koket/island` kunde tunna kanter på propellern och kamerafästet få olika färg i två bilder med exakt samma pose. Vi lät tre ritmetoder växla i samma process, med två ritordningar per metod. Varje försök jämförde ordinarie ritning mot tidigt skickade ljuskartor, redan beräknade kartor och parallell siktberäkning. Med automatisk täckning gick 15 av 480 försök över ett färgstegs skillnad. Med explicit täckningsmask och med separat djup per delprov gick ingen av 480 per metod över gränsen. [Flygshadern](shaders/flight/passes.metal) för nu vidare täckningsmasken från Metal. Den behåller djupberäkningen i hårdvaran. I det vanliga spelet gav alla fyra vägarna samma bild 120 gånger med Metals validering och 120 gånger utan. Se [mätningarna](target/map-checks).
- Den signerade appen körde 180 bilder i Varvet och 180 i Köket från en tom arbetskatalog. I Varvet mättes 56 320 aktiva stereorutor och i Köket 98 304. Alla stämde exakt efter mixning i SDL. Inga brister eller enhetsfel. Inspelningen från Köket hade inga tappade bilder. Uppspelningen visade verkstaden, menyn och flygningen. En äldre flygning gick också att läsa.
- Studio provades med fyra arbetsytor, fem världar, omladdning efter shaderfel, lokal kommandokanal och två bilder av samma skorsten med och utan rök. Både standardformatet och `TT_HDR=16` klarade fönsterprovet.

## Upprepa kontrollerna

Kör kommandona i projektroten. Använd en Apple Silicon-Mac för grafik och tidsmätning. Stäng andra grafikprogram innan du mäter.

```sh
scripts/check
scripts/check --portable
./target/tiny_throttle --check-assets
blood --frozen test --release --engine native --tag profile engine/surfaces/bake_tests.blood
./target/tiny_throttle --audio-test 30
TT_AUDIO_STALL_MS=15 ./target/tiny_throttle --audio-test 20
TT_CACHE=0 TT_WORLD=varvet TT_AUDIO_FPV=1 TT_AUDIO_CHECK=1 \
    SDL_AUDIO_DEVICE_SAMPLE_FRAMES=1024 ./target/tiny_throttle --window-test
blood --frozen test game -k 277200
TT_CACHE=0 TT_CHECK_IMAGES=0 MTL_DEBUG_LAYER=1 ./target/tiny_throttle --check-views all
TT_CACHE=0 TT_CHECK_IMAGES=0 TT_MAP_REPEATS=120 ./target/tiny_throttle --check-views maps koket island
TT_CACHE=0 TT_WORLD=skaret ./target/tiny_throttle --profile
TT_CACHE=0 scripts/studio --window-test
TT_CACHE=0 TT_HDR=16 scripts/studio --window-test
TT_CACHE=0 TT_WORLD=koket scripts/fly --window-test
```

Med Arm astcenc 5.7.1 på sökvägen kan du även köra `scripts/check-astc`. För en annan placering, ange sökvägen till programmet efter `--encoder`. Verktyget skapar och mäter ett material åt gången per arbetstråd. Det sparar [kvalitetsmåtten](engine/tools/check_astc.blood) i `target/astc-test/metrics.json`.

Varje mätvarv börjar med 60 uppvärmningsbilder och fortsätter med 600 mätta bilder i 2 560 × 1 440 med 4× MSAA. Mätningen börjar före simuleringen och slutar när GPU:n är färdig. Både medel och p95 ska ligga inom 1/70 sekund, ungefär 14,29 ms. Testet omfattar flygning, kamera, scen och instrument. Fördröjning från handkontroll och skärm ingår inte.

```sh
for world in blueprint varvet appelbacken skaret koket
do
    TT_CACHE=0 TT_LAPS=3 TT_WORLD="$world" ./target/tiny_throttle --bench || break
    ./target/lab budget "target/$world-frames.json"
done
```

## Avgränsningar

- Blood läser både de äldre inspelningarna med 40 kanaler och de nya med 44. Den äldre Rust-versionens läsare kan inte öppna de nya inspelningarna med sparade rotorvinklar.
- Bilderna är jämförda på samma GPU. Enskilda pixelvärden skiljer sig fortfarande mellan Metal-programmen och referensen.
- De ursprungliga CC0-ljudinspelningarna, tre HDR-filer och elva JPEG-filer för kustmaterial saknades i källträdet. Det packade materialet följer med spelet. Sex syntetiska ljudkällor gav samma 363 506 byte vid offlinebearbetning.
- [Ljudprovet](game/speaker_probe.blood) räknar verkliga förfrågningar om mer ljud än vad som låg i kön. Enstaka brister förekom i längre bakgrundsprov med belastning. Vid ett avbrott ökar spelet tillfälligt kön och tonar in motorerna från deras aktuella fas.
- Knappsekvenser, återanslutning och spakrörelser har provats med syntetiska rapporter. Google Chrome höll Xbox-enheten upptagen under fönsterprovet. Kontrollens respons, vibrationer och mikrofon behöver ett separat fysiskt prov. Linux kräver ett eget prov på Linux.
- `TT_CACHE=0` undviker stora ljuscacher vid begränsat diskutrymme. För att packa om externt källmaterial kan verktygen även behöva FFmpeg, ImageMagick och astcenc 5.7.1. Spel och editor använder de befintliga tillgångarna.
