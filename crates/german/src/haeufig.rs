//! Häufig vertippte Wörter. Nur Formen, die es im Deutschen nie gibt: So findet die Prüfung sie auch ohne geladenes Wörterbuch.
const FALSCH: &str = "
addresse Adresse|addressen Adressen|adrese Adresse|agression Aggression|agressionen Aggressionen|agressiv aggressiv|agressive aggressive|agressiven aggressiven|akkustisch akustisch|algorythmus Algorithmus
anderst anders|annulieren annullieren|apparrat Apparat|assessoir Accessoire|athmosphäre Atmosphäre|atmosphere Atmosphäre|atmossphäre Atmosphäre|aufeinmal auf_einmal|aufgrundessen aufgrund_dessen|aufjedenfall auf_jeden_Fall
aufkeinenfall auf_keinen_Fall|ausserden außerdem|authetisch authentisch|außerden außerdem|außversehen aus_Versehen|bestehlung Bestellung|bestimt bestimmt|billiard Billard|bischen bisschen|brilliant brillant
brilliante brillante|chaffeur Chauffeur|chauffeuer Chauffeur|definitif definitiv|definitv definitiv|defintiv definitiv|dilletant Dilettant|dillettant Dilettant|diskusion Diskussion|disskusion Diskussion
disskussion Diskussion|eigendlich eigentlich|eigenltich eigentlich|eigentlch eigentlich|eigentlih eigentlich|endgegen entgegen|endgültich endgültig|endlang entlang|endlassen entlassen|endscheiden entscheiden
endscheidung Entscheidung|endschuldigen entschuldigen|endschuldigung Entschuldigung|endtäuscht enttäuscht|endtäuschung Enttäuschung|endweder entweder|entgültig endgültig|entgültige endgültige|entlich endlich|enttäuchung Enttäuschung
erinern erinnern|erinerung Erinnerung|erschreken erschrecken|ersteinmal erst_einmal|exestieren existieren|exestiert existiert|existiren existieren|extase Ekstase|fahrad Fahrrad|fahradfahrer Fahrradfahrer
fantasihe Fantasie|fröhlig fröhlich|gallerie Galerie|gallerien Galerien|garkein gar_kein|garkeine gar_keine|garkeinen gar_keinen|garnicht gar_nicht|garnichts gar_nichts|garnie gar_nie
gelantine Gelatine|gemeinsahm gemeinsam|gesammt gesamt|gesammte gesamte|gesammten gesamten|geschwindikeit Geschwindigkeit|gestallten gestalten|gleichmäsig gleichmäßig|gradwanderung Gratwanderung|grundsätzlch grundsätzlich
größtenteills größtenteils|herrausfordern herausfordern|hofentlich hoffentlich|hoffendlich hoffentlich|hoffentlch hoffentlich|hälst hältst|imens immens|imformation Information|immernoch immer_noch|immitation Imitation
immitieren imitieren|informtion Information|interesant interessant|interesiert interessiert|interessannt interessant|interresant interessant|interressant interessant|interresse Interesse|interressiert interessiert|intressant interessant
irgendjemannd irgendjemand|irgendwan irgendwann|irgentjemand irgendjemand|irgentwann irgendwann|irgentwas irgendwas|irgentwie irgendwie|irgentwo irgendwo|jeh je|jehmals jemals|jemannd jemand
katasthrophe Katastrophe|katastrofe Katastrophe|kathastrophe Katastrophe|kolege Kollege|kolegen Kollegen|kolegin Kollegin|komisar Kommissar|komissar Kommissar|komission Kommission|kommentarr Kommentar
kommisar Kommissar|kommision Kommission|komplet komplett|kompletzt komplett|konkurenz Konkurrenz|krankenhauß Krankenhaus|kreatief kreativ|kreiren kreieren|labyrinht Labyrinth|labyrint Labyrinth
langeweille Langeweile|leidinschaft Leidenschaft|leutnand Leutnant|lizens Lizenz|loosgehen losgehen|mancheiner manch_einer|manchma manchmal|mannchmal manchmal|maschiene Maschine|maschienen Maschinen
maschinne Maschine|miesverständnis Missverständnis|milimeter Millimeter|milion Million|milionen Millionen|millimmeter Millimeter|morgends morgens|nachhinen Nachhinein|nemlich nämlich|nichteinmal nicht_einmal
nichtmal nicht_mal|niewieder nie_wieder|nirgens nirgends|nirgentwo nirgendwo|nocheinmal noch_einmal|nochimmer noch_immer|nochnicht noch_nicht|nochnie noch_nie|nächtse nächste|nähmlich nämlich
nämmlich nämlich|obwol obwohl|obwoll obwohl|offensichtlch offensichtlich|offizel offiziell|offiziel offiziell|orginal Original|orginale Originale|orginell originell|packet Paket
packete Pakete|paralell parallel|parallell parallel|parralel parallel|parrallel parallel|pasiert passiert|passirt passiert|persöhnlich persönlich|persöhnliche persönliche|persöhnlichkeit Persönlichkeit
phsychisch psychisch|plötlich plötzlich|plötzich plötzlich|plötzlch plötzlich|plözlich plötzlich|prohjekt Projekt|projeckt Projekt|pschologe Psychologe|psychater Psychiater|pötzlich plötzlich
repariren reparieren|reperatur Reparatur|reperaturen Reparaturen|reperieren reparieren|resourcen Ressourcen|ressurcen Ressourcen|restorant Restaurant|resturant Restaurant|revolutzion Revolution|rhythmuß Rhythmus
rhytmus Rhythmus|rythmus Rhythmus|rückgrad Rückgrat|rückrad Rückgrat|satelit Satellit|sateliten Satelliten|sattelit Satellit|scheinbahr scheinbar|schlieslich schließlich|schließlch schließlich
schüchtig schüchtern|selbstständich selbstständig|selbstverständich selbstverständlich|selbstverstänlich selbstverständlich|seperat separat|seperate separate|seperaten separaten|seperates separates|soffort sofort|sogennant sogenannt
soger sogar|sovohl sowohl|sovort sofort|sowieo sowieso|sowiso sowieso|sowisso sowieso|spazieregang Spaziergang|standart Standard|standarts Standards|sympatie Sympathie
sympatisch sympathisch|symphatie Sympathie|symphatisch sympathisch|tatsachlich tatsächlich|tatsechlich tatsächlich|tatsächlch tatsächlich|tatsälich tatsächlich|terasse Terrasse|terassen Terrassen|terrase Terrasse
terrorissmus Terrorismus|tollerant tolerant|tolleranz Toleranz|tollpatschich tollpatschig|totkrank todkrank|totlangweilig todlangweilig|totmüde todmüde|trotzdehm trotzdem|trotztdem trotzdem|trozdem trotzdem
tunell Tunnel|umsomehr umso_mehr|unbedigt unbedingt|unbedinngt unbedingt|ungefehr ungefähr|ungefäht ungefähr|ungefär ungefähr|unterschid Unterschied|verantwortunng Verantwortung|verlihren verlieren
verlohren verloren|verlorn verloren|verwannt verwandt|verzweifeld verzweifelt|verückt verrückt|vieleicht vielleicht|viellecht vielleicht|vielleciht vielleicht|vielleich vielleicht|vileicht vielleicht
villeicht vielleicht|vorallem vor_allem|vorraus voraus|vorrausgesetzt vorausgesetzt|vorraussetzung Voraussetzung|vorraussetzungen Voraussetzungen|vorraussichtlich voraussichtlich|vorrüber vorüber|vorrübergehend vorübergehend|vorsichtich vorsichtig
völig völlig|wahrheid Wahrheit|wahrscheinlch wahrscheinlich|warheit Wahrheit|warnehmen wahrnehmen|warnehmung Wahrnehmung|warscheinlich wahrscheinlich|weihnachen Weihnachten|weinachten Weihnachten|weiterhinn weiterhin
wesendlich wesentlich|wiederlich widerlich|wiederrum wiederum|wiederspiegeln widerspiegeln|wiederspiegelt widerspiegelt|wiedersprach widersprach|wiedersprechen widersprechen|wiederspricht widerspricht|wiederspruch Widerspruch|wiedersprüche Widersprüche
wiederstand Widerstand|wiederwille Widerwille|wiederwillen Widerwillen|wiederwillig widerwillig|wilkommen willkommen|willkomen willkommen|währenddesen währenddessen|währendessen währenddessen|wärend während|wärendessen währenddessen
zerreisen zerreißen|ziehmlich ziemlich|ziemlch ziemlich|zimlich ziemlich|zufälig zufällig|zuhfällig zufällig|zumindestens zumindest|zurrück zurück|zurük zurück|zusamen zusammen
zusammenn zusammen|zusätzlch zusätzlich|zuviele zu_viele|zwichen zwischen|zwieschen zwischen|überaschend überraschend|überascht überrascht|überaschung Überraschung|überhaubt überhaupt|überhauptnicht überhaupt_nicht
überraschd überrascht|übrigends übrigens|ürigens übrigens
";
use std::{collections::HashMap, sync::LazyLock};
static LISTE: LazyLock<HashMap<&str, String>> = LazyLock::new(|| {
    FALSCH.split(['|', '\n']).filter_map(|p| p.trim().split_once(' ')).filter(|(a, b)| a.to_lowercase() != b.to_lowercase()).map(|(a, b)| (a, b.replace('_', " "))).collect()
});
/// Die richtige Schreibweise, wenn das Wort sicher falsch ist.
pub fn richtig(w: &str) -> Option<String> {
    let r = LISTE.get(w.to_lowercase().as_str())?;
    // Am Satzanfang groß lassen; Nomen sind in der Liste schon groß
    Some(if w.chars().next()?.is_uppercase() { let mut c = r.chars(); c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str())? } else { r.clone() })
}
