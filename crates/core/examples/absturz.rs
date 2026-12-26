//! Schreibt fortlaufend Text und bestätigt jede gespeicherte Änderung auf stdout. Wird vom Test hart beendet.
use suite_core::{ydoc, Node, Project};
use yrs::{ReadTxn, Transact};
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let mut p = if dir.join("projekt.db").exists() { Project::open(&dir).unwrap() } else { Project::create(&dir, "Absturz", "novel", "de").unwrap() };
    let id = p.manuscript(false).unwrap().iter().find(|(_, m)| m["kind"] == "scene").unwrap().1["id"].as_str().unwrap().to_string();
    let d = ydoc::new_doc();
    ydoc::apply(&d, &p.scene_state(&id, None).unwrap()).unwrap();
    let mut n = ydoc::to_node(&d);
    let start = n.content.len();
    for i in start..start + 100000 {
        n.content.push(Node::para(&format!("Satz Nummer {i} mit etwas Text.")));
        let _ = d.transact().state_vector();
        let up = ydoc::set_content(&d, &n);
        p.scene_update(&id, &up).unwrap();
        println!("{}", i + 1);
    }
}
