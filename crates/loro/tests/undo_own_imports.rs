//! `UndoManager::set_record_own_imports`: a peer's own operations made on a fork under the same
//! peer and imported back, while the document has not moved, are one undo step over them, as their
//! local commit would have been. Off, the import is another peer's change and no step.

use loro::{ExportMode, LoroDoc, LoroValue, UndoManager};

fn edited_fork(doc: &LoroDoc) -> (LoroDoc, Vec<u8>) {
    let fork = doc.fork();
    fork.set_peer_id(doc.peer_id()).unwrap();
    let from = fork.oplog_vv();
    let tree = fork.get_tree("tree");
    let node = tree.create(None).unwrap();
    let meta = tree.get_meta(node).unwrap();
    meta.insert("name", "card").unwrap();
    let text = meta
        .insert_container("text", loro::LoroText::new())
        .unwrap();
    text.insert(0, "Kinnan").unwrap();
    fork.get_map("map").insert("k", 2).unwrap();
    fork.commit();
    let bytes = fork.export(ExportMode::updates(&from)).unwrap();
    (fork, bytes)
}

/// The map's `k` and the tree's live nodes: the root tree reads as an empty list once an edit made
/// it, undone or not.
fn state(doc: &LoroDoc) -> (LoroValue, usize) {
    let k = doc.get_map("map").get("k").unwrap().into_value().unwrap();
    (
        k,
        doc.get_tree("tree")
            .nodes()
            .into_iter()
            .filter(|n| !doc.get_tree("tree").is_node_deleted(n).unwrap())
            .count(),
    )
}

fn base() -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_peer_id(7).unwrap();
    doc.get_map("map").insert("k", 1).unwrap();
    doc.commit();
    doc
}

#[test]
fn an_own_import_is_one_step_undone_and_redone() {
    let doc = base();
    let mut undo = UndoManager::new(&doc);
    let before = state(&doc);
    let (fork, bytes) = edited_fork(&doc);
    undo.set_record_own_imports(true);
    doc.import_with(&bytes, "run").unwrap();
    undo.set_record_own_imports(false);
    assert_eq!(doc.get_deep_value(), fork.get_deep_value());
    assert_eq!(undo.undo_count(), 1);
    assert!(undo.undo().unwrap());
    assert_eq!(state(&doc), before);
    assert!(undo.redo().unwrap());
    assert_eq!(doc.get_deep_value(), fork.get_deep_value());
    // A local edit after it is a step of its own.
    doc.get_map("map").insert("k", 3).unwrap();
    doc.commit();
    assert_eq!(undo.undo_count(), 2);
    undo.undo().unwrap();
    assert_eq!(
        doc.get_map("map").get("k").unwrap().into_value().unwrap(),
        LoroValue::I64(2)
    );
    undo.undo().unwrap();
    assert_eq!(state(&doc), before);
}

#[test]
fn off_an_own_import_is_no_step() {
    let doc = base();
    let undo = UndoManager::new(&doc);
    let (_, bytes) = edited_fork(&doc);
    doc.import_with(&bytes, "run").unwrap();
    assert_eq!(undo.undo_count(), 0);
}

#[test]
fn another_peers_import_is_no_step_when_on() {
    let doc = base();
    let mut undo = UndoManager::new(&doc);
    let other = doc.fork();
    other.set_peer_id(8).unwrap();
    let from = other.oplog_vv();
    other.get_map("map").insert("k", 9).unwrap();
    other.commit();
    undo.set_record_own_imports(true);
    doc.import(&other.export(ExportMode::updates(&from)).unwrap())
        .unwrap();
    assert_eq!(undo.undo_count(), 0);
}
