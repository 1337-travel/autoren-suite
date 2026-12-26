fn main() {
    let t = "Der Bus hielt an der letzten Haltestelle, und Greta war die Einzige, die ausstieg. Der Fahrer sah ihr im Spiegel nach, als wollte er fragen, ob sie sich nicht verfahren habe. Dann schlossen sich die Türen, und das Dröhnen verlor sich zwischen den Feldern.\nSie blieb stehen, bis nichts mehr zu hören war. Früher hatte hier ein Laden gestanden, mit einer Glocke über der Tür und Gläsern voller Himbeerbonbons, die man einzeln kaufen konnte. Jetzt klebten Plakate an den Scheiben, eines über dem anderen, und das unterste kündigte ein Feuerwehrfest an, das neun Jahre zurücklag.\n„Sie wollen zum Haus vom Sievers?“, fragte jemand hinter ihr.\nDer Mann trug Gummistiefel und eine Jacke, die ihm zu groß war. Er hatte einen Eimer bei sich, in dem etwas lebte.\n„Woher wissen Sie das?“\n„Sonst kommt hier keiner an.“ Er stellte den Eimer ab. „Der Schlüssel liegt nicht mehr unter dem Stein. Da hat der Bürgermeister drauf bestanden.“\nGreta dachte an den Brief in ihrer Tasche, an die vier Zeilen, die ihr Vater geschrieben hatte, ohne Anrede und ohne Gruß. Sie hatte ihn auf der ganzen Fahrt nicht noch einmal gelesen, weil sie ihn auswendig kannte. Es wurde langsam dunkel. Eigentlich hätte sie umkehren sollen, irgendwie war ihr das klar, aber der nächste Bus fuhr erst am Montag.\n„Und wer hat ihn jetzt, den Schlüssel?“\nDer Mann lächelte, zum ersten Mal, und es machte ihn nicht freundlicher. „Kommen Sie“, sagte er. „Meine Frau hat Suppe gekocht.“\nDer Weg führte am Friedhof vorbei. Hinter der Mauer brannte ein einzelnes Licht, und als sie näher kamen, erkannte Greta, dass es kein Grablicht war. Jemand saß dort auf einer Bank, eine Taschenlampe im Schoß, und schnitt Rosen.";
    let b: Vec<String> = t.split('\n').map(String::from).collect();
    for l in 1..=3 {
        let a = suite_style::analyze(&b, &suite_style::Opts { level: l, ..Default::default() });
        println!("Stufe {l}: {} Hinweise auf {} Wörter", a.findings.len(), a.metrics.words);
        for f in &a.findings {
            let u: Vec<u16> = b[f.block].encode_utf16().skip(f.from).take(f.to - f.from).collect();
            println!("   {:14} {:28} {}", f.cat, String::from_utf16_lossy(&u).chars().take(28).collect::<String>(), f.hint);
        }
    }
}
