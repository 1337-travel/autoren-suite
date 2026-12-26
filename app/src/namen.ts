/** Namen: gewöhnliche Vor- und Nachnamen nach Zeit und Herkunft, dazu erfundene nach Klang. */
const w = (s: string) => s.trim().split(/\s+/);
type Set_ = { f: string[]; m: string[]; n: string[] };
const DE_N = w('Albrecht Arndt Bachmann Behrens Berger Böhm Brandt Busch Dietrich Eckert Engel Falk Fiedler Fink Förster Franke Friedrich Fuchs Gerlach Graf Greve Haas Hahn Harms Hartmann Heinrich Hensel Hoppe Jansen Kaiser Keller Kern Kessler Kluge Köhler Kramer Krüger Kuhn Lange Lehmann Lindner Lorenz Ludwig Marquardt Martens Menzel Metzger Mohr Neumann Oltmann Paulsen Petersen Pohl Reimers Richter Ritter Roth Sander Schade Schiller Schreiber Schütte Seidel Sievers Stein Thiele Tiedemann Ullrich Vogt Wagner Walther Weiß Wendt Wieland Winkler Wolff Zander Ziegler');
export const SETS: Record<string, { name: string } & Set_> = {
  de1900: { name: 'Deutsch, geboren um 1900 bis 1935', f: w('Anna Auguste Berta Charlotte Dora Elfriede Elisabeth Else Emma Erna Frieda Gerda Gertrud Grete Hedwig Helene Herta Hilde Ida Ilse Irmgard Johanna Käthe Klara Lieselotte Lotte Luise Margarete Martha Minna Paula Rosa Ruth Selma Thea Ursula Wilhelmine'), m: w('Albert Alfred Anton Arthur August Bruno Carl Emil Erich Ernst Ferdinand Franz Friedrich Fritz Georg Gustav Hans Heinrich Hermann Hugo Johann Josef Karl Kurt Ludwig Max Oskar Otto Paul Richard Rudolf Walter Werner Wilhelm Willi'), n: DE_N },
  de1950: { name: 'Deutsch, geboren um 1940 bis 1975', f: w('Andrea Angelika Barbara Beate Birgit Brigitte Christa Claudia Cornelia Doris Elke Erika Eva Gabriele Gisela Hannelore Heike Heidi Ingrid Jutta Karin Katrin Kerstin Manuela Marion Martina Monika Petra Regina Renate Rita Sabine Silke Susanne Ulrike Ute'), m: w('Achim Andreas Bernd Detlef Dieter Dirk Frank Gerd Günter Harald Hartmut Heinz Helmut Holger Horst Jörg Jürgen Karsten Klaus Lothar Manfred Michael Norbert Peter Rainer Ralf Reinhard Rolf Siegfried Stefan Thomas Udo Uwe Volker Wolfgang'), n: DE_N },
  de1985: { name: 'Deutsch, geboren um 1980 bis 2000', f: w('Alina Anja Anna Annika Carolin Christina Daniela Eva Franziska Hanna Isabel Jana Jasmin Jennifer Jessica Julia Katharina Kathrin Laura Lena Lisa Maike Maren Mareike Marie Melanie Miriam Nadine Nina Rebecca Sandra Sarah Stefanie Svenja Tanja Vanessa'), m: w('Alexander Benjamin Christian Christoph Daniel David Dennis Dominik Fabian Felix Florian Jan Jannik Jens Johannes Jonas Julian Kevin Lars Lukas Marcel Marco Mathias Max Moritz Nils Oliver Patrick Philipp Robert Sebastian Simon Steffen Sven Tim Tobias'), n: DE_N },
  de2010: { name: 'Deutsch, geboren ab 2005', f: w('Amelie Charlotte Clara Ella Emilia Emma Finja Frieda Greta Hannah Ida Johanna Juna Lea Lilly Lina Lotta Luisa Marlene Mathilda Mia Mila Nele Nora Paula Pia Romy Rosalie Sophie Thea Tilda'), m: w('Anton Ben Carl Elias Emil Fiete Finn Fritz Henri Jakob Jonathan Jonas Karl Konstantin Leo Leon Levi Liam Linus Luca Mats Matteo Mika Milan Noah Oskar Paul Piet Theo Till Tom Valentin'), n: DE_N },
  tr: { name: 'Türkisch', f: w('Ayla Aylin Ayşe Büşra Derya Dilek Ebru Elif Emine Esra Fatma Gülay Hatice Leyla Melek Meryem Nur Özlem Selin Sevda Yasemin Zeynep'), m: w('Ahmet Ali Barış Burak Can Cem Deniz Emre Erkan Hakan Hasan Ibrahim Kemal Kerem Mehmet Murat Mustafa Onur Serkan Tarık Umut Yusuf'), n: w('Acar Aksoy Aydın Çelik Demir Doğan Erdoğdu Güneş Kaplan Kaya Kılıç Koç Kurt Öztürk Polat Şahin Şimşek Yavuz Yıldırım Yıldız') },
  en: { name: 'Englisch', f: w('Alice Amelia Beatrice Charlotte Clara Daisy Edith Eleanor Emily Florence Grace Harriet Hazel Imogen Ivy Jane Louisa Mabel Matilda Molly Nora Olive Poppy Rose Ruth Violet Winifred'), m: w('Albert Arthur Benjamin Charles Daniel Edmund Edward Finley George Harry Henry Hugh Jack James Jasper Leo Miles Oliver Oscar Ralph Samuel Simon Theodore Thomas Walter William'), n: w('Abbott Ashworth Barker Bennett Blackwood Carter Clarke Cooper Ellis Fletcher Graves Hale Harding Holloway Hughes Marsh Mercer Morgan Palmer Pierce Reed Shaw Thorne Turner Walsh Ward Wells Whitaker') },
  fr: { name: 'Französisch', f: w('Agathe Amélie Anaïs Camille Céline Chloé Claire Colette Élise Éloïse Fleur Inès Jeanne Juliette Léa Louise Lucie Madeleine Margaux Marie Odette Sophie Sylvie Zoé'), m: w('Adrien Alain Antoine Baptiste Bastien Benoît Émile Étienne Félix Gaspard Guillaume Henri Hugo Jules Julien Laurent Lucien Marcel Mathieu Olivier Pascal René Théo Yves'), n: w('Aubert Barbier Blanchard Bonnet Chevalier Colin Delacourt Dubois Faure Fontaine Garnier Girard Lambert Laurent Leclerc Lefèvre Marchand Mercier Moreau Perrin Renard Rousseau Tessier Vidal') },
  it: { name: 'Italienisch', f: w('Alessia Bianca Carla Chiara Elena Federica Francesca Giada Ginevra Giulia Ilaria Laura Lucia Marta Paola Rosalia Sara Serena Silvia Sofia Teresa Valentina'), m: w('Alessandro Andrea Bruno Carlo Dario Davide Enzo Fabio Federico Franco Giacomo Giovanni Leonardo Lorenzo Luca Marco Matteo Nino Paolo Riccardo Sandro Tommaso'), n: w('Barbieri Bianchi Caruso Colombo Conti Costa Esposito Ferrara Ferri Galli Gatti Greco Leone Lombardi Mancini Marino Moretti Parisi Ricci Rinaldi Romano Russo Santoro Vitale') },
  no: { name: 'Skandinavisch', f: w('Astrid Birgitta Britta Ebba Elin Freja Frida Greta Hedda Hilma Inga Ingrid Karin Linnea Liv Maja Marit Randi Sigrid Signe Siri Solveig Stina Tuva Ylva'), m: w('Anders Arne Axel Björn Einar Erik Gunnar Håkon Henrik Ivar Jens Johan Jon Kristian Lars Leif Magnus Mikkel Nils Olav Rasmus Rune Sören Sven Tore Viggo'), n: w('Andersen Berg Bergström Dahl Ekström Eriksen Hagen Halvorsen Holm Jensen Karlsson Lind Lindqvist Lund Madsen Nilsen Nyström Olsen Rasmussen Sandberg Solberg Strand Thorsen Vinter') },
  pl: { name: 'Polnisch', f: w('Agnieszka Aleksandra Alicja Barbara Beata Danuta Dorota Ewa Halina Hanna Irena Jadwiga Joanna Kasia Krystyna Magdalena Małgorzata Marta Monika Natalia Olga Wanda Weronika Zofia'), m: w('Adam Andrzej Bartek Bogdan Dariusz Filip Grzegorz Henryk Jacek Jakub Jan Janusz Jerzy Kamil Krzysztof Leszek Łukasz Marek Mateusz Paweł Piotr Stanisław Tomasz Wojciech'), n: w('Adamski Baran Borkowski Czarnecki Dudek Górski Jabłoński Kaczmarek Kamiński Kowalczyk Krawczyk Lewandowski Majewski Nowak Olszewski Pawlak Sikora Sobczak Szymański Wójcik Wróbel Zając Zieliński') },
  ar: { name: 'Arabisch', f: w('Aischa Amal Amina Dina Fatima Hala Hanan Huda Jasmin Karima Laila Lina Maha Mariam Mona Nadja Nour Rania Rim Salma Samira Yara Zahra'), m: w('Adel Ahmad Amir Bilal Fadi Faris Habib Hassan Ibrahim Jamal Kamal Karim Khalil Mahmoud Nabil Omar Rami Rashid Said Samir Tarek Walid Yasin Ziad'), n: w('Abadi Aziz Darwisch El-Amin Farah Haddad Hamdan Hassan Karam Khalil Khoury Mansour Masri Nasser Qasim Rahman Saleh Salim Shaheen Suleiman Tahan Zaki') },
  ru: { name: 'Russisch und Ukrainisch', f: w('Alina Anastassija Darja Galina Irina Jekaterina Jelena Katja Larissa Ljudmila Marina Nadja Natascha Oksana Olga Polina Sofija Swetlana Tamara Tatjana Vera Wiktorija'), m: w('Alexej Andrij Anton Boris Denis Dmitri Fjodor Grigori Igor Ilja Iwan Juri Konstantin Lew Maxim Mychajlo Nikita Oleh Pawel Sascha Sergej Taras Viktor Wladimir'), n: w('Antonow Bondarenko Fedorow Iwanow Karpow Kowalenko Kusnezow Lebedew Melnyk Morosow Orlow Pawlenko Petrow Romanow Schewtschenko Smirnow Sokolow Tkatschenko Wolkow') },
};
export type Klang = 'weich' | 'hart' | 'nordisch' | 'alt' | 'kurz';
export const KLANG: Record<Klang, string> = { weich: 'Weich und fließend', hart: 'Hart und kurz', nordisch: 'Nordisch', alt: 'Alt und feierlich', kurz: 'Zwei Silben' };
const S: Record<Klang, { a: string[]; m: string[]; f: string[]; x: string[] }> = {
  weich: { a: w('Ae A E I La Li Lo Mi Na Ne Sa Se Si The Va Ela Ari Ila Ny Rhi'), m: w('la li lae ra ri re na ni sa se thi va lu mi ne'), f: w('riel lien wen ia ira ael elle ina is ara eth ania'), x: w('rion las dir an ion iel or iander ith ael') },
  hart: { a: w('Bra Dra Gar Gor Gru Kar Kra Mor Rag Rok Skar Tar Thra Tor Ur Var Zar Bol Dur'), m: w('g k r dr rg kk z tt'), f: w('a ga ka ra scha zha da'), x: w('ok ak ur oth gar nak mor dak run usk') },
  nordisch: { a: w('As Björ Dag Ei Frey Gud Hal Ing Jor Ket Rag Sig Sol Stein Thor Ulf Vig Yng Ran Hild'), m: w('r l n v f'), f: w('dis hild run vor gerd frid a ny veig'), x: w('ar leif mund stein vald rik geir ulf bjorn i') },
  alt: { a: w('Au Cas Cor Do Flo Ju Lu Mar Oc Pris Ser Ti Va Aure Vale Quin Sera Hel'), m: w('re li vi ni ti ri ci'), f: w('ina illa ia ana entia ilia ora'), x: w('us ius ian anus or ian entius ax') },
  kurz: { a: w('Ba Be Da Do Fe Ha Io Ja Ka Ke Li Lo Ma Mi Ne No Ra Re Si Ta Te Vi Wa Yo Ze'), m: [''], f: w('ra la na ya li sha mi ni ve'), x: w('ro ko n r k s t ran len mo') },
};
const pick = <T,>(l: T[], r: () => number) => l[Math.floor(r() * l.length)];
export function invent(k: Klang, g: 'f' | 'm' | '', r = Math.random): string {
  const s = S[k];
  const mid = r() < 0.55 && k !== 'kurz' ? pick(s.m, r) : '';
  const end = pick(g === 'f' ? s.f : g === 'm' ? s.x : [...s.f, ...s.x], r);
  const n = pick(s.a, r) + mid + end;
  // Dreimal derselbe Buchstabe oder zu viele Mitlaute liest niemand gern
  return n.replace(/(.)\1\1+/gi, '$1$1').replace(/([bcdfghjklmnpqrstvwxz]{3})[bcdfghjklmnpqrstvwxz]+/gi, '$1').replace(/aa+/g, 'a');
}
const PRE = w('Ahorn Alten Birken Blau Brand Eichen Eis Falken Grau Grün Hoch Kalten Krähen Linden Mond Nebel Nieder Nord Raben Rot Salz Schwarz Silber Stein Sturm Süd Tannen Tief Wasser Weiden Weiß Wester Winter Wolfs');
const POST = w('au bach berg bruch brück burg feld fels furt grund hafen hagen heim hof horst hütte kamp mark moor mühle ried rode sand see stedt tal thal tor wald warder werder wiek');
export const place = (r = Math.random) => pick(PRE, r) + pick(POST, r);
export function person(set: string, g: 'f' | 'm' | '', last: boolean, r = Math.random): string {
  const s = SETS[set];
  const x = g || (r() < 0.5 ? 'f' : 'm');
  const n = pick(s.n, r);
  // Polnische Nachnamen auf -ski haben eine weibliche Form, ebenso russische auf -ow und -ew
  const fam = x === 'f' ? n.replace(/(sk|ck|dzk)i$/, '$1a').replace(/([oe]w|in)$/, (m) => (set === 'ru' ? `${m}a` : m)) : n;
  return pick(s[x], r) + (last ? ` ${fam}` : '');
}
/** Welche vorhandene Figur liest sich so ähnlich, dass man sie verwechselt? */
export function confusing(name: string, others: string[]): string | null {
  const f = (s: string) => s.trim().split(/\s+/)[0].toLowerCase();
  const a = f(name);
  for (const o of others) {
    const b = f(o);
    if (!b || !a) continue;
    if (a === b) return o;
    const same = a[0] === b[0] && Math.abs(a.length - b.length) <= 1 && (a.slice(0, 3) === b.slice(0, 3) || a.at(-1) === b.at(-1));
    if (same || dist(a, b) <= 1 || (a.length > 4 && dist(a, b) <= 2 && a[0] === b[0])) return o;
  }
  return null;
}
function dist(a: string, b: string): number {
  let p = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) { const q = [i]; for (let j = 1; j <= b.length; j++) q[j] = Math.min(p[j] + 1, q[j - 1] + 1, p[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)); p = q; }
  return p[b.length];
}
