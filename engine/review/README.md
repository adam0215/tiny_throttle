# Granska flygningar och vätskor

Kör kommandona från projektets rot. Verktygen bygger sina Blood-program när de startar. För film och ljudanalys behövs även FFmpeg med `ffprobe`.

## Hitta ett ögonblick

```sh
scripts/review-recording
scripts/review-recording --at 7.5
scripts/review-recording --at 7.5 --render
scripts/review-recording --notes
```

Utan sökväg väljs den senast ändrade inspelningsmappen med `timeline.jsonl` i `~/Library/Application Support/Tiny Throttle Blood/Recordings` eller den äldre `Tiny Throttle/Recordings`. Ange en mapp som första argument för ett bestämt pass.

`--at` visar den sista tillgängliga posen vid angiven tid. Kameran är knuten till posens tidsstämpel. Ett eventuellt ljudklipp får ett separat läge vid exakt den tid du angav. `--render` kör spelets Metal-vy och skriver en PNG i `target/`. `--notes` hittar hörbara avsnitt i lokala mikrofonklipp och anger var drönaren befann sig. Även rumsljud kan ge utslag.

Använd Blood-versionens `scripts/review-recording` för nya inspelningar. Verktyget läser både äldre flygningar med 40 kanaler och nya med 44. De fyra sista sparar propellrarnas vinklar exakt som de visades, även efter motorstopp eller återspolning. För äldre bilder uppskattar spelet vinklarna från tid och varvtal som i originalet. Formatet `tiny-throttle-1` anger antalet kolumner per block, inklusive tidsstämpeln. JSON-rapporten har samma fält för båda varianterna.

## Spela in röst

Slå på mikrofonen med **M** under en pågående inspelning. En ny knapptryckning stänger den. [Inläsningen](../../game/microphone.blood) och [Opus-kodningen](../../game/voice.blood) körs i varsin Blood-uppgift. När mikrofonen stängs sparas redan mottagna ljudblock. Varje öppning har ett eget nummer så att sena svar från en tidigare öppning aldrig hamnar i nästa klipp.

Kön rymmer 256 block. Om en långsam disk får kön att fyllas ersätts förlorade sampel med tystnad för att hålla rösten i takt med filmen. Fältet `missing` i `voice.jsonl` anger antalet ersatta sampel per klipp. Om mikrofonen slutar svara eller ett ljudblock försvinner markeras inspelningen med `voice_error` i tidslinjens slutrad. Rörelsen och redan färdiga klipp finns kvar.

Vid avslut stängs mikrofonen för nya block innan spelet väntar på att spara profilen eller ladda färdigt en värld. Varje slutfört Opus-klipp får en egen rad i indexet. Spelet byter ut indexfilen först när alla rader har skrivits färdigt. En avbruten sista rad i ett äldre index hoppas över vid nästa skrivning.

## Mät och filma Skäret

Välj ett nytt namn för varje mätning. Stäng andra program som belastar grafikkortet. En försenad bild ger felkod när alla valda prov har körts. Mätvärdena sparas ändå under `target/fluids/<namn>/`.

```sh
scripts/check-fluids skaret-serie --laps 3
scripts/check-fluids skaret-takt --paced --laps 3
scripts/check-fluids skaret-ko --stream --laps 3
scripts/review-fluids skaret-film skaret-ko skaret-serie skaret-takt --light
```

Varje varv består av 60 uppvärmningsbilder och 600 mätbilder vid 2560 × 1440 med 4× MSAA. Standardläget inväntar varje färdig bild. `--paced` räknar från fasta starttider med 60 Hz. `--stream` mäter tiden mellan färdiga GPU-bilder när två bilder får vara under arbete. Gränsen för dessa prov är 1/60 s per bild. Spelets ordinarie 70 Hz-budget kontrolleras med `scripts/lab budget target/frames.json`.

Upprepa `--route` för att välja prov, exempelvis `--route rotor --route dyk`. Den separata vattenlinjeturen `--route strand` används enbart för mätning. `--no-build` återanvänder spelet i `target/tiny_throttle`. Filmverktyget jämför dess SHA-256, processormodell, grafikval och mätvärden med de sparade serierna innan det startar inspelningen.

Öppna `target/fluids/skaret-film/index.html` lokalt. Länken `index.html#svall@499` går direkt till bild 499 i nedslagsprovet med första bilden numrerad 0. **Jämför** visar röken med och utan drönare. Lägg till `--before sökväg/Skaret.mp4` för att jämföra motsvarande kapitel med en äldre film. `--light` lägger till sex kameror vid fem soltider under **Ljus**.

## Kör längre prov

```sh
blood test engine/review
BLOOD_NO_VERDICT_CACHE=1 blood test --release --tag profile --show-output game/recording_cost_tests.blood
```

Timproven använder en syntetisk bana och tysta ljudblock. De kontrollerar 252 000 poser vid 70 Hz och 30 synkroniserade Opus-klipp vid 48 kHz. Med `TT_TRACE` kan du välja en inspelningsmapp med minst sju sekunders flygning som underlag för banan. Provfilerna tas bort automatiskt.

## Metod, kontrollförsök och källor

De filmade kapitlen använder samma [kameraturer och styrsignaler](../../game/fluids.blood) som mätningarna. Varje kapitel innehåller 660 bilder vid 60 Hz. Första mätpunkten motsvarar tiden 1,00 s i filmen. Vid flera varv räknas den långsammaste följden av 60 bilder inom varje varv. I `flight` körs i stället spelets eget flygvarv med 70 simulerade steg per sekund.

| Jämför | Vad försöket visar |
| --- | --- |
| `strand` och `pale` | Vanliga vindvågor vid pålen och hällen jämfört med pulser från [vågmaskinerna](../world/tank.blood). |
| `korssjo` och `dyning` | Hur två vågor möts och hur [ett rörligt skrov](../world/buoyancy.blood) svarar på vågorna. |
| `rotor` och `boj` | Hur [rotorernas tryckfält](../world/wake.blood) flyttar vatten vid stillastående och i rörelse. |
| `svall` och `dyk` | Skillnaden mellan ett fritt fall och en inflygning med fart. `dyk` upprepar samma förlopp ur tre vinklar. |
| `smoke` och `still` | Hur [skorstensröken](../world/smoke.blood) förändras av drönaren vid samma kamerarörelse, tid och vind. |

[Flygkärnan](../flight/water.blood) och [bildberäkningen](../../shaders/flight/water.metal) använder samma vågtid. Det lokala vattenfältet uppdateras 60 gånger per sekund. [Flödesproven](../world/fluid_tests.blood), [skrovproven](../world/buoyancy_tests.blood) och [rökproven](../world/smoke_tests.blood) kontrollerar modellen med fasta ingångsvärden. För att följa en enskild kontakt finns scenarierna [glidning](../../scenarios/skimming.json) och [nedsänkning](../../scenarios/submergence.json).

```sh
scripts/lab trace scenarios/skimming.json
scripts/lab trace scenarios/submergence.json
BLOOD_NO_VERDICT_CACHE=1 blood test --release --tag profile --show-output engine/world/fluid_cost_tests.blood
```

Bakgrundsläsning ur projektets ursprungliga källförteckning omfattar [Tessendorf om vattenytor](https://jtessen.people.clemson.edu/reports/papers_files/Interactive_Water_Surfaces.pdf), [Chentanez och Müller om höjdfält och partiklar](https://diglib.eg.org/items/d0320015-4b07-416b-8f41-047485c9f7f3) och [Fedkiw, Stam och Jensen om virvlar i rök](https://physbam.stanford.edu/papers/stanford2001-01.pdf).
