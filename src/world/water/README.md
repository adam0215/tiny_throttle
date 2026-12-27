# Vatten och rök i Skäret

Kör `cargo fly` och välj Skäret i menyn. För en tänd skorsten i byn, starta med `TT_SMOKE=1 cargo fly` och välj samma plats. Den står vid ungefär x = −7 m, y = 19,7 m och z = 12,6 m. Båtarnas rörelser, vågorna, rotorvinden och skummet är aktiva i den vanliga miljön.

## Reproducera ett försök

Byt ut `boj` i kommandona för att välja kameratur. För att mäta pålen och hällen utan vågmaskin, välj `--route strand`. Den turen kan köras separat så att de tolv ursprungliga turerna fortfarande går att jämföra som grupp.

| Namn | Vad som händer | Vad man kan kontrollera |
| --- | --- | --- |
| `hamn` | Låg blick längs kajen, under bryggan och mot en förtöjd snipa | Skvalp vid pålarna, vattenlinje, fendrar och förtöjning |
| `branning` | Klippa, boj och segelbåt | Hur samma våg möter tre olika former |
| `strand` | Kameran rör sig i vattenlinjen vid pålen och granithällen | Vanlig vind och dyning, utan vågmaskin eller rotorvind |
| `boj` | Drönaren passerar, hovrar intill bojen och stiger | Hur trycket flyttar vatten och hur spåret dröjer kvar |
| `rotor` | Närbild av en sänkning, en förflyttning i sidled och ett lyft | Hur små ringar övergår i skum vid låg höjd |
| `pale` | Vågmaskinerna riktas mot en tjärad påle och en badstege under sjöboden | Reflektion, uppspolning och stänk under bryggan |
| `korssjo` | Två vågor går mot en boj, först en i taget och sedan tillsammans | När mötet blir tillräckligt brant för att bryta och avge skum och droppar |
| `dyning` | Samma vågor mot den röda snipans långsida | Hur vattenlinjen flyttar sig när båten rullar, reser sig och trycker tillbaka vattnet |
| `svall` | Snipa, låg flygning och ett fall med avslagna motorer | Krusningar, stänkkrona, återfallande droppar och skum |
| `dyk` | Samma sneda nedslag tre gånger, översikt, närbild och ombordkamera | Anslag, bromsning i sidled, skumstråk och övergången under ytan |
| `smoke` | Drönaren korsar en stigande rökplym | Strålens riktning och hur plymen återhämtar sig |
| `still` | Samma skorsten, vind, tid och kamera utan drönare | Kontroll för rökprovet |

```sh
TT_WORLD=skaret cargo fly --bench boj
TT_WORLD=skaret cargo fly --profile boj
TT_WORLD=skaret cargo fly --capture boj | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -framerate 60 -i - -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart target/boj.mp4
scripts/check-fluids skaret-01 --laps 3
scripts/check-fluids skaret-02 --paced --laps 3
scripts/check-fluids skaret-03 --stream --laps 3
scripts/check-fluids strand-01 --stream --route strand --laps 1
scripts/review-fluids skaret-film skaret-03 skaret-01 skaret-02 --light
CARGO_INCREMENTAL=0 cargo test --locked --features native --lib -- world::water world::fluid world::spray world::drift::smoke world::mesh::mooring --nocapture
CARGO_INCREMENTAL=0 cargo test --locked --features native --lib -- fluid_cost --ignored --nocapture --test-threads=1
```

[review-fluids](../../../scripts/review-fluids) spelar in alla scener direkt till en kapitelindelad film och en separat rökfilm utan drönare. Öppna `target/fluids/skaret-film/index.html` i webbläsaren. Välj ett kapitel, dra i tidsreglaget eller klicka på en punkt i bildtidsgrafen för att se motsvarande ögonblick. En länk som `index.html#svall@499` går direkt till bild 499 i nedslagsprovet med första bilden numrerad 0. Knappen **Jämför** i rökkapitlet visar båda förloppen med flyttbar gräns. Med `--before sökväg/tidigare.mp4` går det även att lägga äldre kapitel bredvid motsvarande försök. Använd samma kamera och tidslinje för båda tagningarna. Verktyget kontrollerar kapitelrubriker, tider, bildantal och format. Filmerna kräver `ffmpeg` och `ffprobe` vid inspelning. Spelaren fungerar lokalt. Ange minst en mätserie. Upprepade körningar med samma mätmetod numreras i turordning. Inspelningen kontrollerar att processormodell, grafikval och spelets körbara fil stämmer med mätningarna. Båda skripten kan ta `--no-build` för att använda befintlig `target/release/tiny_throttle`. Kontrollsumman avser då den filen även om källkoden har ändrats.

Med `--light` tillkommer en ljusstudie. Välj **Ljus** i spelaren eller öppna `ljus.html` bredvid filmen. Alla 30 originalbilder finns i mappen `dagljus`. De visar sex fasta kameror vid fem soltider med samma vågtid, 4,00 s. Upprepa bildtidsmätningarna med till exempel `TT_HOUR=6.5 scripts/check-fluids morgon --stream --laps 1`. I dessa mätningar används de tolv vanliga proven. Galleriets fasta kameror används för att studera ljuset.

Varje filmat försök innehåller 660 bilder vid 60 Hz. Flygvarvet `flight` kör i stället spelets befintliga testbana i steg om 14,286 ms. Även vid `--paced` behåller den samma styrsignaler och simulerade tid per bild så att varven går att jämföra. Kamerorna, hovringen och genomflygningen är regisserade. I `svall` börjar en ny tidslinje efter klippet vid 7,5 s. Drönaren faller fritt från 1,159 m. Spelets `Quad::step_in` styr anslag, bromsning och sjunkförlopp. I `dyk` startar fysiken från samma tillstånd var 220:e bild med 3,32 m/s horisontell fart, 2,71 m starthöjd och 21 % gas. Vid 3,67 s byter vi till närbild och vid 7,33 s till drönarens egen kamera.

I `korssjo`, `dyning` och `pale` arbetar två [virtuella vågmaskiner](tank.rs). Först kommer en puls från vänster vid 0,33 s och en från höger vid 2,35 s. Båda startar vid 4,37 s och följs av en osymmetrisk serie vid 6,47 s. De styr normalhastigheten i två rader. Höjd, bubbelfält och stänk uppstår i beräkningen. Resten av havet fortsätter röra sig.

Bildproven körs i release på Apple Silicon. Välj ett nytt namn för varje körning med [check-fluids](../../../scripts/check-fluids). Den sparar alla tider i ns, loggar och en CSV i `target/fluids/<namn>`. Varje varv ger 60 uppvärmningsbilder och 600 mätvärden, fram till färdig GPU-bild i 2 560 × 1 440 med 4× MSAA. Bara `flight` använder det ordinarie provvarvet med styrsignaler, flygfysik och instrument. Kameraåkningarna mäts separat. Filmkodning, väntan på skärmen och fördröjning från handkontroll ingår inte.

Försöksgränsen är 1 000/60 = 16,666… ms. En enda bild över gränsen ger felkod när alla proven är klara. Lägsta hastighet över 60 bilder beräknas för alla överlappande intervall inom varje varv. Spelets ordinarie kontroll `cargo lab budget` har kvar sin 70 Hz-gräns för medel och p95. `--profile` jämför delsteg på glesare kamerapositioner. Flera fysiksteg kan då falla på ett enda anrop.

Med `--paced` får varje bild en absolut starttid med 1/60 s mellanrum. Nästa sluttid flyttas aldrig fram om föregående bild blev sen. I `*-stages.csv` ingår `start_delay_ns` i `through_submit_ns`. Lägg till `wait_ns` för att få den totala tiden i JSON. I standardprovet startar nästa bild direkt vid föregående GPU-slut. Båda lägena väntar efter varje bild.

`--stream` mäter hur ofta grafikkortet faktiskt avslutar en bild när två bilder får vara under arbete. Det är samma antal flygsteg, geometri och pixlar. Varje intervall beräknas från tidsstämplarna i slutet av två på varandra följande kompositionspass. Intervallet till den första mätbilden börjar vid sista uppvärmningsbilden i samma varv. I spårfilen är `release_ns` och `observed_ns` start och observerad sluttid på värddatorn. `through_submit_ns` är tiden till inskickad bild. `gpu_ns` sträcker sig från skuggpasset till färdig komposition. När kön meddelar att arbetet är klart kan nästa bild använda samma mål. Kontrollens anrop för att hämta meddelandet görs med minst 1 ms paus om det behöver upprepas. Den väntetiden påverkar när värden kan lämna in mer arbete. Den ersätter aldrig kortets egna tidsstämplar. Summan av intervallen jämförs med värddatorns klocka över varje varv. Köandet gör att en bild kan ta längre tid från styrsignal till färdig bild än vad som går mellan två bildslut. Inget av de tre proven kan mäta när skärmen visar bilden.

## Så hänger modellerna ihop

1. [Den gemensamma vattenytan](../../../crates/flight/src/water.rs) ger höjd, lutning, ytans vertikala hastighet och vattenpartiklarnas rörelse. Sex riktade vågor har olika perioder och spridning. I Skäret och Varvet korsas de av tre kortare vindvågor med våglängder på 50–98 cm. [Stranden](shore.rs) bestämmer lokalt djup, ström, vindskydd och fas. Fysik, kamerasvep, ljud och bild använder samma vågtid.
2. [Hamnen](harbour.rs) löser skillnaden mellan infallande och reflekterat vatten vid inläsning. 1 026 × 320 prov med 1/6 m mellanrum täcker bryggorna och de närmaste skären. En blockerad cellkant tar bort det infallande flödet genom väggen. Även den återvändande vågen kan reflekteras. De två dominerande frekvensernas sinus- och cosinuskoefficienter ryms i fyra byte per prov. Under flygning behövs fyra prov för både höjd och derivator, oavsett antalet pålar. Utanför rektangeln återstår den allmänna havsytan och lokala störningar.
3. [En vattenlinje](../mesh/mooring/waterline.rs) fås genom att skära modellens trianglar vid medelvatten och ta det konvexa höljet. [Sex mätpunkter](../../../crates/flight/src/mooring.rs) ger höjd, stampning och rullning. Samma fördröjning och mätpunkter används för skrovets första bidrag till vågfältet. Bidraget till de långa vågorna förberäknas. Korta vågor mäts längs en [våt remsa runt skrovet](buoyancy.rs). Remsan driver en dämpad rörelse som flyttar vatten tillbaka längs samma kant. Vikterna väljs så att remsan får samma area och första moment som tvärsnittet vid vattenlinjen. Därmed fungerar förskjutningen även när fören lyfts högre än aktern. Alla modellgrupper, spegelbilder, vimplar och fysiska delar använder samma rörelse. Förens fästpunkt rör sig medan bryggänden ligger kvar.
4. [Det lokala fältet](wake.rs) har 96 × 96 celler med 6,25 cm mellan centrum. Det flyttar sig i hela celler när drönaren lämnar mitten. Gamla vågor ligger kvar i världen så länge de ryms i rutan. Varje motor har en egen stråle och ett eget tryckfält från varvtal och propellerstorlek. Ett trädäck kan skärma bara två av de fyra strålarna. Trycket skapar en grop och en utgående våg. Under flygning driver pilotens 500 Hz-klocka vattnet i steg om 1/60 s. [Flygkärnan](../../../crates/flight/src/water/ripple.rs) läser höjd, ytans vertikala hastighet och flöde mellan stegen. Rörelsen hos de flytande kollisionsytorna följer samma prov. Den aktiva rutan uppdaterar 48 KiB i en befintlig textur, varav 36 KiB för vågen, 4 KiB för [vattenmärket](film.rs) och 8 KiB för skummets rörelse. I vila görs varken vätskesteg eller uppladdning av rutan.
5. [Flödet](../fluid.rs) beräknas en gång per delad cellkant. Lika mycket vatten lämnar den ena cellen som når den andra. Vid branta mötande fronter dämpas rörelsen och luft blandas in. Den öppna ytterzonen absorberar utgående vågor. [Stänket](../spray.rs) fördelar anslagsimpulsen mellan kroppen och de fyra motorerna med olika fördröjning vid lutning. När gropen sluts kan en [vattenstråle](../spray/rebound.rs) skjuta upp från mitten. Dropparna har samma startvärden på CPU och GPU. Varje återvändande droppe kan sätta i gång en ny liten våg. Lokalt skum följer strömmen och avtar. Längs stranden uppskattas äldre skum från tidigare vågkammar. [Bubbelmönstret](foam.rs) delar upp mängden luft i mindre strukturer.
6. [Skorstensröken](../drift/smoke.rs) använder samma flöden, trycksteg, transport, rotorlast och [återspelning](../fluid/history.rs). I ett vertikalt snitt driver densiteten ett uppåtriktat flöde. Små virvlar dämpas när flödet passerar från cell till cell. I rökfyllda delar återförs därför en del av rotationen med [vorticity confinement enligt Fedkiw, Stam och Jensen](https://physbam.stanford.edu/papers/stanford2001-01.pdf). Rotationen mäts vid varje hörn och en liten tangentiell kraft delas mellan de intilliggande cellkanterna. Varje grupp om 3 × 3 celler transporterar också en förskjutning och en hastighet i sidled. De används både för att avgöra avståndet till luftstrålens axel och för att placera de genomskinliga partiklarna. Vid en verklig flygning hämtas läge och varvtal direkt från flygklockan. Åtta sekunders historik lagras med en ögonblicksbild vart åttonde steg.

Även en drönare som glider med avstängda motorer flyttar luft. Beräkningen använder det kortaste avståndet till den sträcka som kroppen färdats på ett steg. På så sätt träffas även luft mellan två prov. Den antagna frontarean för ram och batteri på femtummaren är 80 cm². Den fördelas över en mjuk profil på minst två cellradier. Rotorns bidrag beräknas för sig.

### Detaljer vid ytan

Vid inläsning skärs [vattenlinjen](runup.rs) genom terrängens trianglar och fasta bryggdelar. Två riktningar följer med varje punkt. Den ena pekar ut i vattnet. Den andra anger hur långt in på hällen vattnet når när det stiger en meter. På en lutande påle följer den senare riktningen pålens axel. När kameran närmar sig ritas ett smalt veck längs snittet. Avståndet till vattenlinjen styr detaljen. Vecket tonas ned mellan 5,5 och 9,5 meter. Bara närliggande grupper som skär kamerans synfält skickas till grafikkortet.

[Vågfronten](../runup.wgsl) känner av höjd, lutning och stighastighet en bit utanför hindret. På en rund påle når den sidan mot vågen först. Vid en häll flyttas krönet både uppåt och inåt. När vattnet vänder slår läppen ut över foten och en svagare front löper tillbaka över nästa våg. I vågläppen bestämmer tjockleken och små luftfickor hur många av de fyra bildproverna som täcks. Det tunna vattnet bryter även ljuset från väggen i speglingsbilden. När trycket släpper sjunker vecket under nätet så att bara en spegling syns. Stänk kan lämna en stigande front och falla tillbaka medan vattenlinjen redan är på väg ned.

Vågens sammanhängande del styr kontakten med flygkroppen och båtarnas rörelser. Vecket och de lösa dropparna är en visuell approximation av luftblandat vatten. De ger ingen extra lyftkraft. Jämför `TT_WORLD=skaret cargo fly --capture strand` med `pale` för att se skillnaden mellan vanliga vindvågor och påtvingade pulser. Kör `cargo test --locked --features native --lib near_water_matches_flight_height_and_normal -- --ignored --nocapture` på Metal för att jämföra höjd, lutning och stighastighet mellan flygkärnan och bilden samt uppspolningen i stänk- och bildberäkningen.

Formen bygger på idén med en vikbar yta över ett höjdfält i [Thürey med flera](https://cgl.ethz.ch/Downloads/Publications/Papers/2007/Thue07b/Thue07b.pdf). Här bestäms tvärsnittet direkt av det lokala vågtrycket. Inget separat nät behöver tidsintegreras eller lagras vid återspolning. [Chentanez och Müller](https://diglib.eg.org/items/d0320015-4b07-416b-8f41-047485c9f7f3) beskriver hur fristående partiklar kan bära vatten ovanför ett höjdfält.

Vattennätet i Skäret har [193 snitt per axel](lattice.rs). Koordinaterna beräknas på processorn och delas av synlighetskontrollen och grafikkortet. De innersta punkterna ligger fast på samma rutnät som de korta vågorna vid låg flyghöjd. Längre ut glesas de ut gradvis. En kameravridning ändrar bara vilka delar som syns. [Sikten mot havet](visibility/ridge.rs) kan utesluta både hav och spegelbild när alla siktlinjer ned mot högsta möjliga vågtopp spärras av terräng. Annars prövas 12 × 12 delar av vattennätet var för sig. När kameran passerar en halv cell flyttar sig numreringen ett steg. På långt håll tonas förskjutningen ut och vågorna syns genom sina normaler.

Vid en vägg kopieras vattenstånd och stighastighet till det första torra provet vid avläsning. Annars drar interpoleringen ned vågen mot medelvatten precis vid väggen. Lösaren håller fortfarande flödet genom väggen noll. Om samma torra punkt gränsar till vatten på två motsatta sidor lämnas den tom. En våg som träffar kanten kan lämna ett vått band. Övre gränsen fås ur vattenståndet och rörelseenergin hos det inkommande vattnet. Bandet rinner av med 24 mm/s. Dess 32 × 32 provpunkter flyttar sig i steg om tre flödesceller så att märket står kvar på samma påle när drönaren flyttar sig. En uppskattning av avståndet till den belysta ytan använder strandens lokala tangentplan. Det gör att spegelbildens fot sitter kvar under pålen även när den avlägsna horisonten bryts upp i vågen.

[Rotorerna](../drift.rs) trycker på vattnet med en profil proportionell mot (1 − r²/R²)². Profilens integral är πR²/3. Vid 10 760 varv/min och 22 cm flyghöjd ger de fyra strålarna 6,14 N i provet, efter spridning och förluster. Hovringsvikten är 6,81 N. [Tryckfördjupningen vid en luftstråle](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/abs/cavities-formed-on-liquid-surfaces-by-impinging-gaseous-jets/980558BD9DCACEF430B4FB978AAE5D68) motiverar sambandet mellan tryckhöjd och grop.

För små krusningar används dispersionssambandet ω² = gk + σk³/ρ med k = 144 rad/m, en våglängd på 4,36 cm. Varje stråle som verkligen träffar vattnet kan starta sådana ringar. En andra, empirisk regel uppskattar luftinblandningen från gropens brantaste flank. [Kapillärlängden](https://ocw.mit.edu/courses/18-357-interfacial-phenomena-fall-2010/04759cfc15c79928ca9f72a18b3864dd_MIT18_357F10_lec_all.pdf#page=59) på cirka 2,7 mm används som skala. Detta är ett modellval och har ingen uppmätt tröskel för de här propellrarna.

De små bubblorna följer två kartor över hur långt ytan förflyttats. Kartorna använder [samma transport](../fluid/material.rs) som rökens sidoförskjutning. När strömmen vänder bär de med sig var bubblorna befann sig före vändningen. En karta i taget nollställs när den är helt uttonad, så att mönstret får sträckas högst 0,6 s. De övre och undre åtta bitarna i varje koordinat filtreras var för sig och adderas efteråt. Metal-provet med 12,83 cm största förflyttning gav 0,008 mm största avvikelse vid kartans provpunkter och mitt emellan dem.

### När drönaren träffar vattnet

Den första svepta kontakten bryter motoreffekten. När drönaren glider över ytan mäter flygkärnan den tangentiella rörelsemängd som försvinner i vattenmotståndet. Varje vattensteg får skillnaden över åtta eller nio flygsteg. En kvadratisk B-spline fördelar den på de öppna cellkanterna i respektive riktning, med hänsyn till massan på vardera sidan. Inverkan på ytan avtar mellan 15 och 45 cm djup.

Efter den första stöten kan det vattenfyllda skrovet passera genom ytan. En uppskattning av andelen under vatten styr tillsatsmassa, flytkraft och kvadratiskt motstånd. För en helt nedsänkt drönare har jag antagit att det undanträngda vattnet väger 63 % av farkostens vikt. Effektiv motståndsarea i lodled är 24 % av rektangeln runt motorerna inklusive propellrar. Värdena är val för försöket. En tät farkost eller flytkroppar skulle behöva andra värden.

Kameralinsen byter medium vid den lokala ytan. Från undersidan bryts ljuset enligt Snells lag. Utanför fönstret mot himlen inträffar totalreflektion. Ovanför ytan används den lokala himmelsbilden och omgivningsproberna för den brutna strålen. Den förenklade bottenbilden och den vattenfärgade sikten under ytan använder samma färgberoende dämpning som ljuset på väg upp genom vattnet.

[Luftbubblorna](../drift/submerged.rs) startar vid drönarens tidigare positioner. Den tillgängliga luftmängden halveras på 0,74 s. Storlek, stighastighet och fas varierar från bubbla till bubbla. Fina partiklar följer i stället bakgrundsströmmen. Refraktion, uppvirvlat material och ljusstråk är optiska approximationer. De påverkar inte flygfysiken.

### Kontrollförsök

| Försök | Utfall i de numeriska proven |
| --- | --- |
| Vågor från vänster, höger och samtidigt, stilla bakgrund utan boj | 20,2 mm, 20,8 mm och 33,7 mm vid mittgivaren. Den lokala luftindikatorn går från under 0,002 till 0,225 när vågorna möts. |
| En sekund med 10 760 varv/min vid 65, 22 respektive 11 cm höjd | Djupaste punkt vid avläsningen ligger 2,05 mm, 7,31 mm respektive 11,59 mm under ytan. Det svagaste trycket ger ingen luftinblandning. |
| Stigande vatten vid en lodrät vägg | Avläst höjd 25,47 mm med den nya kantbehandlingen. Den tidigare avläsningen gav 12,74 mm trots samma tillförsel. |
| Hel vägg och öppning i samma vägg | Givaren i lä mäter 0 mm respektive 0,538 mm. Fritt vatten ger 0,565 mm. |
| Sidovåg mot röda snipan utan omgivande dyning | Extra höjdrörelse 8,26 mm och största lutning längs X cirka 0,43°. Modellen och kollisionsdelarna kontrolleras mot samma vattenplan. |
| Plan rörelse på alla 17 skrov och 7 bojar | Största volymskillnad för ett bestämt lyft med lutning är 0,007 ml mellan skrovsnittet och den våta remsan. |
| Avläsning på Metal av Skärets vattenyta | Största höjdskillnad för grundvågen med korta vindvågor är 0,0077 mm och för den packade lokala vågen 0,2461 mm. För 16 fuktspår bland 1 024 mätpunkter är största skillnaden 0,841 mm. |
| Fall från 27 cm med 14 % gas | Med återkoppling från rotorvågen sker träffen sju flygsteg tidigare, alltså 14 ms. Samma förlopp med bild var åttonde respektive var 39:e flygsteg ger identiskt vattenfält. |
| [Glidning i 3 m/s](../../../scenarios/skimming.json) | Första steget överför 0,02222 N·s i färdriktningen. Beräknat värde före luftmotstånd är 0,02225 N·s. |
| [Nedsänkning](../../../scenarios/submergence.json) | Efter 2,2 s sjunker femtummaren i 0,504 m/s. Kraftbalansen för helt nedsänkt farkost ger 0,507 m/s. |
| Genomflygning av rök med bild var åttonde respektive var 39:e flygsteg | Identiska tätheter, hastigheter och djupförskjutningar efter 3,5 s. |
| Glidflykt i 3,4 m/s med avstängda motorer | Summan av absoluta skillnader i täthet motsvarar 2,63 % av referensplymens totala täthet vid avläsningen. Kontrollflygningen går två meter vid sidan om. |
| Rotorlast på var sin sida om skorstenen | Plymens tyngdpunkt i mätbandet flyttar sig cirka 20 cm åt motsatta håll vid samma pådrag. |

Siffrorna beskriver dessa försök i modellen. Varken luftindikatorn eller de uppskattade massorna hos båtarna är kalibrerade mot uppmätta värden i en verklig hamn.

### Mätning med vindvågor och uppspolning

På en MacBook Air med Apple M1 och 16 GB delat minne tog Skärets flygvarv i release 13,39 ms i snitt och 16,21 ms vid p95. Mätningen väntade på varje färdig bild vid 2 560 × 1 440, 4× MSAA, lokala speglingar och vattenkvalitet 2. De första 60 bilderna ingick inte. Sju av de följande 600 bilderna tog mer än 1/60 s. **Varvet missade den interna gränsen på 14,29 ms vid p95.** Med samtidig skrivbordsaktivitet gav två andra varv 17,94 och 18,17 ms vid p95.

Med två bilder under arbete och i övrigt ledig GPU gav `scripts/check-fluids` med `--stream --laps 1` följande intervall mellan färdiga bilder. Kör med `--route flight --route pale --route branning --route hamn` för samma urval.

| Tur | Bilder/s | p95, ms | Längst, ms |
| --- | ---: | ---: | ---: |
| Flygvarv | 94,8 | 12,68 | 12,99 |
| Påle | 85,0 | 12,21 | 12,58 |
| Klippa, boj och köl | 81,0 | 13,51 | 13,69 |
| Hamn | 83,6 | 13,65 | 13,82 |

I en separat serie med samtliga tolv turer och samtidig skrivbordsaktivitet tog 151 av 7 200 bildintervall mer än 1/60 s. Av dem kom 108 i `branning`. Extraturen `strand` gav 73,9 bilder/s, p95 15,38 ms och 0 av 600 över gränsen. Den seriella budgetkontrollen gäller även när det går att hålla flera bilder under arbete.

Tidigare mätserier nedan gäller versionen före de korta vindvågorna, de veckade vågfronterna och sammanslagningen med det nya materialarbetet.

### Tidigare bildtider på Apple M1

Proven gjordes på en MacBook Air med 16 GB delat minne. Samma releasefil användes i hela serien. Upplösning, 4× MSAA, lokala speglingar, vattenkvalitet 2, bloom och tonkurvan Film hölls fasta. Kolumnen lägsta takt avser den långsammaste följden av 60 bilder. Kolumnen högsta p95 avser det mest krävande delprovet i varje rad. Bråktalen visar hur många enskilda mätvärden som passerade exakt 1/60 s.

| Prov | Högsta p95, ms | Lägsta takt, bilder/s | Längst, ms | Sena bilder |
| --- | ---: | ---: | ---: | ---: |
| Två bilder under arbete, 12 prov × 9 varv | 11,51 | 86,6 | 33,06 | 5 / 64 800 |
| Tänd skorsten, 4 prov × 10 varv | 11,59 | 85,7 | 16,80 | 1 / 24 000 |
| Morgon 06.30, 12 prov × 1 varv | 10,62 | 94,4 | 12,03 | 0 / 7 200 |
| Mitt på dagen 12.00 | 10,74 | 93,3 | 11,26 | 0 / 7 200 |
| Eftermiddag 15.30 | 11,60 | 86,2 | 14,56 | 0 / 7 200 |
| Skymning 18.15 | 11,01 | 91,1 | 11,13 | 0 / 7 200 |
| Natt 21.00 | 10,98 | 91,2 | 11,13 | 0 / 7 200 |
| Väntan efter varje bild, 12 prov × 3 varv | 14,66 | 68,7 | 54,68 | 50 / 21 600 |
| Fasta starttider vid 60 Hz, 12 prov × 1 varv | 17,73 | – | 22,73 | 170 / 7 200 |

De första sju raderna avser intervall mellan färdiga GPU-bilder. Totalt passerade 6 av 124 800 intervall gränsen. Fem hörde till vattenproven och ett till röken. Ingen av de 14 400 mätningarna under det ordinarie flygvarvet passerade gränsen i detta läge. Den första raden innehåller tre separata omgångar om tre varv. Den femte är en egen upprepning med samma soltid inom ljusstudien. Långprovet med tänd skorsten omfattar `flight`, `svall`, `rotor` och `branning`. I övriga körningar tänds skorstenen bara i `smoke` och `still`.

**Kravet på varje enskild bild uppfylldes inte.** För det längsta intervallet på 33,06 ms i `svall` gick 34,94 ms mellan två starter på processorn och GPU-arbetet för den senare bilden tog 8,70 ms från skugga till komposition. Vid en annan försening tog själva GPU-spannet 20,27 ms. Spåren visar när förseningarna uppstår men räcker inte för att avgöra orsaken. Varken hög medelhastighet eller ködjup garanterar en yttersta tidsgräns för varje bild.

I det ordinarie flygvarvet med väntan efter varje bild gav 1 800 bilder 93,1 bilder/s och p95 12,55 ms. Fem enskilda tider var över 16,67 ms. Projektets ordinarie kontroll för medel och p95 vid 70 Hz godkände även ett separat varv i var och en av de fem världarna. De övriga kamerorna kan ha högre p95. Exempelvis gav `branning` 14,66 ms vid seriell mätning.

`TT_WORLD=skaret cargo fly --profile-water piles` mätte samma 600 kamerapositioner per läge. Under bryggan tog hela scenen med platt färg 7,84 ms i medel, med vattenoptik 10,35 ms och med speglingar 11,33 ms. Vid `tide` blev motsvarande tider 8,84, 11,05 och 12,07 ms. Dessa prov saknar pilot, drönare och instrument. De isolerar skillnader mellan grafiklägen i den nya versionen.

### Vad den nya vattenytan kostade

På en MacBook Air med Apple M1 jämfördes bygget med `b53e198`. Kontrollbygget fick enbart de nya kamerabanorna och rotorrörelserna för de fyra gemensamma scenerna. I varje scen kördes två varv per version. Ordningen var först gammal, ny, ny, gammal och vändes för nästa scen. Tabellen visar medelvärde och p95 i ms för 1 200 bilder per version och scen. Här väntade värddatorn efter varje bild, utan extra klockspårning.

| Scen | Tidigare medel | Nuvarande medel | Skillnad | Tidigare p95 | Nuvarande p95 | Sena bilder tidigare → nu |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Flygvarv | 10,42 | 10,81 | +0,39 | 12,14 | 12,63 | 2 → 0 |
| Rotorvind | 8,63 | 12,18 | +3,54 | 9,58 | 13,86 | 2 → 1 |
| Hamn | 11,71 | 12,37 | +0,65 | 13,10 | 13,74 | 1 → 1 |
| Boj | 7,78 | 10,01 | +2,22 | 8,40 | 11,23 | 2 → 0 |
| Klippa och köl | 11,18 | 12,31 | +1,13 | 13,23 | 14,47 | 6 → 5 |

Skillnaden beräknas före avrundning. Den omfattar alla ändringar mellan versionerna. Några få förseningar räcker inte för att avgöra om en version har färre tillfälliga stopp. Vid jämförelse med vriden kamera i `--stability` ökade andelen avvikande pixlar vid bankning från 0,48 % till 1,41 % för `tide` och från 0,44 % till 0,82 % för `piles`. Särskilt vid speglingarnas kanter kan det därför förekomma flimmer. Identiska, stillastående vyer återger samma pixlar.

Vid ett separat CPU-prov med den optimerade testprofilen tog 1 800 steg med rotorer, vatten och skrov i snitt 0,199 ms per steg. Förberedelserna för flygkärnans avläsningar lade till 0,016 ms och packningen av 48 KiB till grafikkortet 0,057 ms. Själva uppladdningen och renderingen ingick inte. Vid inaktivt fält uteblir de lokala stegen. Rökkärnan ensam tog 0,128 ms per steg.

### Avgränsningar

Hav och lokala vågor har en höjd per punkt. Överhängande vågor, inneslutna luftfickor och strömning under en köl är approximationer. Droppar återförs vid anslagets vattenhöjd. Båtarnas lägen i sidled och kurs är bundna till förtöjningen. Vid kontakt räknas både dyning och korta vågor med. Skrovsnittet i flödesfältet ligger kvar vid medelvatten. Delar av skrovet utanför den aktiva rutan antas omges av ostört hav. Förberäknad belysning utgår från viloläget. Rökmodellen kan böjas i djupled och har bara ett genomsnittligt djup per grupp. Långa hopp utanför historiken återställer lokala fält.

### Bakgrund

[Wētā FX, Pahi](https://www.wetafx.co.nz/assets/Uploads/PDFs/2023-Pahi-A-unified-water-pipeline-and-toolset.pdf) beskriver hur stora vattenrörelser kan driva stänk, dimma, luft och skum i flera steg. [Tessendorf, Interactive Water Surfaces](https://jtessen.people.clemson.edu/reports/papers_files/Interactive_Water_Surfaces.pdf) behandlar samspelet mellan utbredda vågor och lokala störningar. [Chentanez och Müller, Real-time Simulation of Large Bodies of Water with Small Scale Details](https://diglib.eg.org/items/d0320015-4b07-416b-8f41-047485c9f7f3) kombinerar ett höjdfält med partiklar. [Vatteninträde i Journal of Fluid Mechanics](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/impact-force-reduction-by-consecutive-water-entry-of-spheres/1F76DB78B53CCB244257451F22A244ED) ger en referens för strålen efter ett anslag. Här prövas en kombination av ett litet förberäknat frekvenssvar, skrovsnitt och ett rörligt lokalt fält för att hålla nere arbetet under flygning.
