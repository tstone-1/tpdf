use crate::textedit::{self, Change};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};

pub(super) const CONTENT: &[u8] = b"/Artifact BMC q EMC /Standard << /MCID 0 >> BDC BT /F1 12 Tf 40 180 Td (FIRST) Tj ET EMC /Standard << /MCID 1 >> BDC BT /F1 12 Tf 40 140 Td (SECOND) Tj ET EMC Q";

pub(super) fn multipage() -> (Document, [ObjectId; 9]) {
    let (mut doc, ids) = fixture(CONTENT);
    let page = doc.add_object(doc.objects[&ids[0]].clone());
    doc.get_dictionary_mut(page)
        .unwrap()
        .set("StructParents", 7);
    let mut extra = Vec::new();
    for old in [ids[3], ids[4]] {
        let id = doc.add_object(doc.objects[&old].clone());
        doc.get_dictionary_mut(id).unwrap().set("Pg", page);
        extra.push(id);
    }
    let pages = doc
        .get_dictionary(page)
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    doc.get_dictionary_mut(pages).unwrap().set(
        "Kids",
        vec![Object::Reference(ids[0]), Object::Reference(page)],
    );
    doc.get_dictionary_mut(pages).unwrap().set("Count", 2);
    // Deliberately interleaved reading order, nonconsecutive page keys, reused
    // MCIDs, and a shared content stream. None of these may retarget an edit.
    doc.get_dictionary_mut(ids[2]).unwrap().set(
        "K",
        vec![
            Object::Reference(ids[3]),
            Object::Reference(extra[0]),
            Object::Reference(ids[4]),
            Object::Reference(extra[1]),
        ],
    );
    doc.get_dictionary_mut(ids[5]).unwrap().set(
        "Nums",
        vec![
            Object::Integer(0),
            Object::Array(vec![ids[3].into(), ids[4].into()]),
            Object::Integer(7),
            Object::Array(extra.iter().copied().map(Object::Reference).collect()),
        ],
    );
    (
        doc,
        [
            ids[0], ids[1], ids[2], ids[3], ids[4], ids[5], page, extra[0], extra[1],
        ],
    )
}

fn flowing() -> (Document, [ObjectId; 9]) {
    let (mut doc, ids) = multipage();
    doc.get_dictionary_mut(ids[2])
        .unwrap()
        .set("K", vec![Object::Reference(ids[3])]);
    doc.get_dictionary_mut(ids[3]).unwrap().set(
        "K",
        vec![
            Object::Integer(0),
            Object::Integer(1),
            dictionary! { "Type" => "MCR", "Pg" => ids[6], "MCID" => 0 }.into(),
            dictionary! { "Type" => "MCR", "Pg" => ids[6], "MCID" => 1 }.into(),
        ],
    );
    doc.get_dictionary_mut(ids[5]).unwrap().set(
        "Nums",
        vec![
            Object::Integer(0),
            Object::Array(vec![ids[3].into(); 2]),
            Object::Integer(7),
            Object::Array(vec![ids[3].into(); 2]),
        ],
    );
    (doc, ids)
}

#[test]
fn textedit_tagged_layout_spacing_and_source_spaces_survive_a_fitting_edit() {
    for key in [
        "StartIndent",
        "EndIndent",
        "SpaceBefore",
        "SpaceAfter",
        "TextIndent",
    ] {
        for indent in [
            Object::Integer(-1_000_000),
            Object::Integer(0),
            Object::Real(1.6),
            Object::Real(1_000_000.0),
        ] {
            let content = std::str::from_utf8(CONTENT)
                .unwrap()
                .replace("(FIRST)", "(FIRST )");
            let (mut doc, ids) = fixture(content.as_bytes());
            doc.get_dictionary_mut(ids[3])
                .unwrap()
                .get_mut(b"A")
                .unwrap()
                .as_dict_mut()
                .unwrap()
                .set(key, indent.clone());
            let before = textedit::scan(&doc, 0).unwrap();
            assert_eq!(before.runs[0].text, "FIRST ");
            let original = doc.objects.clone();
            let edit = Change {
                layout: None,
                page: 0,
                revision: before.revision,
                operator: before.runs[0].operator,
                original: "FIRST ".into(),
                replacement: "IN".into(),
            };
            let mut stale = edit.clone();
            stale.original.pop();
            assert!(textedit::write(&mut doc, &[stale]).is_err());
            assert_eq!(doc.objects, original);
            textedit::write(&mut doc, &[edit]).unwrap();
            let after = textedit::scan(&doc, 0).unwrap();
            assert_eq!(after.runs[0].text, "IN");
            assert_eq!(after.runs[1], before.runs[1]);
            for (id, object) in original {
                if id != ids[0] {
                    assert_eq!(doc.objects[&id], object);
                }
            }
            assert_eq!(
                doc.get_dictionary(ids[3])
                    .unwrap()
                    .get(b"A")
                    .unwrap()
                    .as_dict()
                    .unwrap()
                    .get(key.as_bytes())
                    .unwrap(),
                &indent
            );
        }
    }
}

#[test]
fn textedit_tagged_shared_layout_spacing_preserves_all_pages_and_attributes() {
    for indirect in [false, true] {
        let (mut doc, ids) = multipage();
        let attributes = dictionary! {
            "O" => "Layout", "Placement" => "Block", "StartIndent" => -2,
            "EndIndent" => 3, "SpaceBefore" => 0.12f32, "SpaceAfter" => 4, "TextIndent" => -1.2f32,
        };
        let attributes = if indirect {
            Object::Reference(doc.add_object(attributes))
        } else {
            Object::Dictionary(attributes)
        };
        for id in [ids[3], ids[4], ids[7], ids[8]] {
            doc.get_dictionary_mut(id)
                .unwrap()
                .set("A", attributes.clone());
        }
        // The same constraints are valid on a heading resolved via RoleMap.
        doc.get_dictionary_mut(ids[1])
            .unwrap()
            .set("RoleMap", dictionary! { "Standard" => "H2" });
        let before = textedit::scan(&doc, 0).unwrap();
        let other = textedit::scan(&doc, 1).unwrap();
        let original = doc.objects.clone();
        textedit::write(
            &mut doc,
            &[Change {
                layout: None,
                page: 0,
                revision: before.revision,
                operator: before.runs[0].operator,
                original: "FIRST".into(),
                replacement: "IN".into(),
            }],
        )
        .unwrap();
        let after = textedit::scan(&doc, 0).unwrap();
        assert_eq!(after.runs[0].text, "IN");
        assert_eq!(after.runs[0].matrix, before.runs[0].matrix);
        assert_eq!(after.runs[1], before.runs[1]);
        assert_eq!(textedit::scan(&doc, 1).unwrap().runs, other.runs);
        for (id, value) in original {
            if id != ids[0] {
                assert_eq!(doc.objects[&id], value);
            }
        }
    }
}

#[test]
fn textedit_tagged_layout_spacing_rejects_invalid_values_and_document_scope() {
    for key in [
        "StartIndent",
        "EndIndent",
        "SpaceBefore",
        "SpaceAfter",
        "TextIndent",
    ] {
        for indent in [
            Object::Integer(1_000_001),
            Object::Integer(-1_000_001),
            Object::from(f32::INFINITY),
            Object::from(f32::NEG_INFINITY),
            Object::from(f32::NAN),
            Object::Null,
            Object::Boolean(true),
            Object::string_literal("1.6"),
            Object::Array(vec![Object::Integer(1)]),
            Object::Reference((999, 0)),
        ] {
            let (mut doc, ids) = fixture(CONTENT);
            doc.get_dictionary_mut(ids[3])
                .unwrap()
                .get_mut(b"A")
                .unwrap()
                .as_dict_mut()
                .unwrap()
                .set(key, indent);
            assert!(textedit::scan(&doc, 0).is_err());
        }
        let (mut doc, ids) = fixture(CONTENT);
        doc.get_dictionary_mut(ids[2]).unwrap().set(
            "A",
            dictionary! { "O" => "Layout", "Placement" => "Block", key => 1 },
        );
        assert!(textedit::scan(&doc, 0).is_err());
    }
}

#[test]
fn textedit_tagged_flowing_paragraph_preserves_every_item_and_page() {
    for page in [0, 1] {
        let (mut doc, ids) = flowing();
        let before = textedit::scan(&doc, page).unwrap();
        let other = textedit::scan(&doc, 1 - page).unwrap();
        let original = doc.objects.clone();
        let edit = Change {
            layout: None,
            page,
            revision: before.revision,
            operator: before.runs[0].operator,
            original: "FIRST".into(),
            replacement: "IN".into(),
        };
        textedit::write(&mut doc, &[edit]).unwrap();
        let after = textedit::scan(&doc, page).unwrap();
        assert_eq!(after.runs[0].text, "IN");
        assert_eq!(after.runs[1], before.runs[1]);
        assert_eq!(textedit::scan(&doc, 1 - page).unwrap().runs, other.runs);
        for (id, object) in original {
            if id != ids[if page == 0 { 0 } else { 6 }] {
                assert_eq!(doc.objects[&id], object);
            }
        }
    }
    // Item order is reading order, not paint order. The element's page can be
    // either page; local integer IDs follow that page and MCRs name the other.
    let (mut doc, ids) = flowing();
    doc.get_dictionary_mut(ids[3]).unwrap().set("Pg", ids[6]);
    let items = doc
        .get_dictionary_mut(ids[3])
        .unwrap()
        .get_mut(b"K")
        .unwrap()
        .as_array_mut()
        .unwrap();
    for item in &mut items[2..] {
        item.as_dict_mut().unwrap().set("Pg", ids[0]);
    }
    items.reverse();
    for page in [0, 1] {
        assert_eq!(textedit::scan(&doc, page).unwrap().runs.len(), 2);
    }
}

#[test]
fn textedit_tagged_flowing_items_refuse_bad_ownership_without_mutation() {
    for mode in 0..15 {
        let (mut doc, ids) = flowing();
        let before = textedit::scan(&doc, 1).unwrap();
        let edit = Change {
            layout: None,
            page: 1,
            revision: before.revision,
            operator: before.runs[0].operator,
            original: "FIRST".into(),
            replacement: "IN".into(),
        };
        let items = doc
            .get_dictionary_mut(ids[3])
            .unwrap()
            .get_mut(b"K")
            .unwrap()
            .as_array_mut()
            .unwrap();
        match mode {
            0 => items[2].as_dict_mut().unwrap().set("Stm", ids[0]),
            1 => items[2].as_dict_mut().unwrap().set("StmOwn", ids[0]),
            2 => items[2]
                .as_dict_mut()
                .unwrap()
                .set("ActualText", Object::string_literal("STALE")),
            3 => items[2].as_dict_mut().unwrap().set("Type", "SYNTHETIC"),
            4 => {
                items[2].as_dict_mut().unwrap().remove(b"Pg");
            }
            5 => items[2].as_dict_mut().unwrap().set("Pg", ids[1]),
            6 => items[2].as_dict_mut().unwrap().set("MCID", -1),
            7 => items[2]
                .as_dict_mut()
                .unwrap()
                .set("MCID", Object::Real(0.0)),
            8 => items[2].as_dict_mut().unwrap().set("Pg", ids[0]),
            9 => {
                items.pop();
            }
            10 => items[2].as_dict_mut().unwrap().set("MCID", 2),
            11 => items.clear(),
            12 => items[2] = Object::Reference(ids[3]),
            13 => items[2].as_dict_mut().unwrap().set("MCID", 128),
            14 => items[3] = items[2].clone(),
            _ => unreachable!(),
        }
        let original = doc.objects.clone();
        for page in [0, 1] {
            assert!(
                textedit::scan(&doc, page).is_err(),
                "mode {mode}, page {page}"
            );
        }
        assert!(textedit::write(&mut doc, &[edit]).is_err(), "mode {mode}");
        assert_eq!(doc.objects, original);
    }
    // Acrobat can list one MCR several times in the same element. The parent
    // tree names that element for the slot, so the repeat is the same claim.
    let (mut doc, ids) = flowing();
    let items = doc
        .get_dictionary_mut(ids[3])
        .unwrap()
        .get_mut(b"K")
        .unwrap()
        .as_array_mut()
        .unwrap();
    items.push(items[2].clone());
    let before = textedit::scan(&doc, 1).unwrap();
    assert_eq!(before.runs.len(), 2);
    let edit = Change {
        layout: None,
        page: 1,
        revision: before.revision,
        operator: before.runs[0].operator,
        original: "FIRST".into(),
        replacement: "IN".into(),
    };
    textedit::write(&mut doc, &[edit]).unwrap();
    assert_eq!(textedit::scan(&doc, 1).unwrap().runs[0].text, "IN");
    // An empty paragraph alongside fully claimed content is preserved.
    let (mut doc, ids) = flowing();
    doc.get_dictionary_mut(ids[4])
        .unwrap()
        .set("K", Vec::<Object>::new());
    doc.get_dictionary_mut(ids[2])
        .unwrap()
        .set("K", vec![ids[3].into(), ids[4].into()]);
    assert!(textedit::scan(&doc, 0).is_ok());
}

#[test]
fn textedit_tagged_one_paragraph_still_bounds_repeated_content_items() {
    for count in [4096, 4097] {
        let (mut doc, ids) = fixture(CONTENT);
        doc.get_dictionary_mut(ids[2])
            .unwrap()
            .set("K", vec![Object::Reference(ids[3])]);
        let mut items = vec![Object::Integer(0); count - 1];
        items.push(Object::Integer(1));
        doc.get_dictionary_mut(ids[3]).unwrap().set("K", items);
        doc.get_dictionary_mut(ids[5]).unwrap().set(
            "Nums",
            vec![
                Object::Integer(0),
                Object::Array(vec![ids[3].into(), ids[3].into()]),
            ],
        );
        let result = textedit::scan(&doc, 0);
        if count == 4096 {
            assert_eq!(result.unwrap().runs.len(), 2);
        } else {
            assert!(result.is_err());
        }
    }
}

#[test]
fn textedit_tagged_empty_role_name_cannot_hide_duplicate_items() {
    let (mut doc, ids) = fixture(CONTENT);
    let mut roles = Dictionary::new();
    roles.set(Vec::<u8>::new(), Object::Name(b"P".to_vec()));
    doc.get_dictionary_mut(ids[1])
        .unwrap()
        .set("RoleMap", roles);
    // Otherwise valid ownership: each empty-named element claims its own MCID.
    // An empty name is the unowned-slot sentinel, so only the RoleMap key check
    // stands between these elements and claims that look unclaimed.
    for id in [ids[3], ids[4]] {
        doc.get_dictionary_mut(id)
            .unwrap()
            .set("S", Object::Name(Vec::new()));
    }
    assert_eq!(
        super::Tags::read(&doc, ids[0], &[ids[0]]).err().unwrap(),
        "tagged RoleMap contains unsupported or conflicting roles"
    );
    // Control: the same elements with a named role are accepted.
    let (mut doc, ids) = fixture(CONTENT);
    for id in [ids[3], ids[4]] {
        doc.get_dictionary_mut(id).unwrap().set("S", "Standard");
    }
    assert!(super::Tags::read(&doc, ids[0], &[ids[0]]).is_ok());
}

#[test]
fn textedit_tagged_flowing_batch_is_atomic_across_pages() {
    let (mut doc, _) = flowing();
    let edits = [0, 1].map(|page| {
        let before = textedit::scan(&doc, page).unwrap();
        Change {
            layout: None,
            page,
            revision: before.revision,
            operator: before.runs[0].operator,
            original: "FIRST".into(),
            replacement: if page == 0 { "IN".into() } else { "IS".into() },
        }
    });
    let original = doc.objects.clone();
    let mut bad = edits.clone();
    bad[1].replacement = "S".repeat(80);
    assert!(textedit::write(&mut doc, &bad).is_err());
    assert_eq!(doc.objects, original);
    textedit::write(&mut doc, &edits).unwrap();
    assert_eq!(textedit::scan(&doc, 0).unwrap().runs[0].text, "IN");
    assert_eq!(textedit::scan(&doc, 1).unwrap().runs[0].text, "IS");
}

#[test]
fn textedit_tagged_pages_keep_local_ids_and_shared_streams_isolated() {
    for page in [0, 1] {
        let (mut doc, ids) = multipage();
        let before = textedit::scan(&doc, page).unwrap();
        let other = textedit::scan(&doc, 1 - page).unwrap();
        let objects = doc.objects.clone();
        let edit = Change {
            layout: None,
            page,
            revision: before.revision,
            operator: before.runs[0].operator,
            original: "FIRST".into(),
            replacement: "IN".into(),
        };
        textedit::write(&mut doc, &[edit]).unwrap();
        assert_eq!(textedit::scan(&doc, page).unwrap().runs[0].text, "IN");
        assert_eq!(textedit::scan(&doc, 1 - page).unwrap().runs, other.runs);
        let changed_page = if page == 0 { ids[0] } else { ids[6] };
        for (id, object) in objects {
            if id != changed_page {
                assert_eq!(doc.objects[&id], object);
            }
        }
    }
    // Identical names and MCIDs alone cannot detect returning the first page's
    // map for every request. Give page two a different valid paragraph tag.
    let (mut doc, ids) = multipage();
    for id in [ids[7], ids[8]] {
        doc.get_dictionary_mut(id).unwrap().set("S", "P");
    }
    let content = std::str::from_utf8(CONTENT)
        .unwrap()
        .replace("/Standard", "/P");
    let stream = doc.add_object(Stream::new(Dictionary::new(), content.into_bytes()));
    doc.get_dictionary_mut(ids[6])
        .unwrap()
        .set("Contents", stream);
    assert_eq!(textedit::scan(&doc, 1).unwrap().runs.len(), 2);
    assert_eq!(textedit::scan(&doc, 0).unwrap().runs.len(), 2);
}

#[test]
fn textedit_tagged_multi_page_batches_validate_before_writing() {
    let (mut doc, ids) = multipage();
    let edits = [0, 1].map(|page| {
        let before = textedit::scan(&doc, page).unwrap();
        Change {
            layout: None,
            page,
            revision: before.revision,
            operator: before.runs[0].operator,
            original: "FIRST".into(),
            replacement: if page == 0 { "IN".into() } else { "IS".into() },
        }
    });
    let original = doc.objects.clone();
    let mut bad = edits.clone();
    bad[1].replacement = "S".repeat(80);
    assert!(textedit::write(&mut doc, &bad).is_err());
    assert_eq!(doc.objects, original);
    textedit::write(&mut doc, &edits).unwrap();
    assert_eq!(textedit::scan(&doc, 0).unwrap().runs[0].text, "IN");
    assert_eq!(textedit::scan(&doc, 1).unwrap().runs[0].text, "IS");
    for id in [ids[1], ids[2], ids[3], ids[4], ids[5], ids[7], ids[8]] {
        assert_eq!(doc.objects[&id], original[&id]);
    }
}

#[test]
fn textedit_tagged_multi_page_parent_keys_and_owners_must_agree() {
    for mode in 0..11 {
        let (mut doc, ids) = multipage();
        match mode {
            0 => doc
                .get_dictionary_mut(ids[6])
                .unwrap()
                .set("StructParents", 0),
            1 => doc
                .get_dictionary_mut(ids[6])
                .unwrap()
                .set("StructParents", 9),
            2 => doc.get_dictionary_mut(ids[7]).unwrap().set("Pg", ids[0]),
            3 => doc
                .get_dictionary_mut(ids[7])
                .unwrap()
                .set("E", Object::string_literal("STALE")),
            4 => doc.get_dictionary_mut(ids[5]).unwrap().set(
                "Nums",
                vec![
                    Object::Integer(7),
                    Object::Array(vec![ids[7].into(), ids[8].into()]),
                    Object::Integer(0),
                    Object::Array(vec![ids[3].into(), ids[4].into()]),
                ],
            ),
            5 => doc.get_dictionary_mut(ids[5]).unwrap().set(
                "Nums",
                vec![
                    Object::Integer(0),
                    Object::Array(vec![ids[3].into(), ids[4].into()]),
                ],
            ),
            6 => doc.get_dictionary_mut(ids[5]).unwrap().set(
                "Nums",
                vec![
                    Object::Integer(0),
                    Object::Array(vec![ids[3].into(), ids[4].into()]),
                    Object::Integer(7),
                    Object::Array(vec![ids[3].into(), ids[4].into()]),
                ],
            ),
            7 => doc
                .get_dictionary_mut(ids[6])
                .unwrap()
                .set("StructParent", 7),
            8 => doc
                .get_dictionary_mut(ids[7])
                .unwrap()
                .set("K", vec![Object::Integer(2)]),
            9 => {
                doc.get_dictionary_mut(ids[5])
                    .unwrap()
                    .get_mut(b"Nums")
                    .unwrap()
                    .as_array_mut()
                    .unwrap()
                    .push(Object::Integer(99));
            }
            10 => {
                let nums = doc
                    .get_dictionary_mut(ids[5])
                    .unwrap()
                    .get_mut(b"Nums")
                    .unwrap()
                    .as_array_mut()
                    .unwrap();
                nums[3]
                    .as_array_mut()
                    .unwrap()
                    .push(Object::Reference(ids[7]));
            }
            _ => unreachable!(),
        }
        for page in [0, 1] {
            assert!(
                textedit::scan(&doc, page).is_err(),
                "accepted mode {mode}, page {page}"
            );
        }
    }
    let (mut doc, ids) = multipage();
    doc.get_dictionary_mut(ids[2]).unwrap().set("Pg", ids[6]);
    assert_eq!(textedit::scan(&doc, 0).unwrap().runs.len(), 2);
}

pub(super) fn fixture(content: &[u8]) -> (Document, [ObjectId; 6]) {
    let (mut doc, _, _, _) = textedit::fonts::tests::fixture();
    let page = crate::pagetree::ordered_pages(&doc)[0];
    let pages = doc
        .get_dictionary(page)
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    let pages = doc.get_dictionary_mut(pages).unwrap();
    pages.set("Kids", vec![Object::Reference(page)]);
    pages.set("Count", 1);
    let stream = doc.add_object(Stream::new(Dictionary::new(), content.to_vec()));
    let root = doc.new_object_id();
    let document = doc.new_object_id();
    let first = doc.new_object_id();
    let second = doc.new_object_id();
    let parents = doc.add_object(dictionary! { "Nums" => vec![Object::Integer(0), Object::Array(vec![first.into(), second.into()])] });
    doc.objects.insert(root, dictionary! { "Type" => "StructTreeRoot", "K" => vec![Object::Reference(document)], "ParentTree" => parents, "RoleMap" => dictionary! { "Standard" => "P" } }.into());
    doc.objects.insert(document, dictionary! { "Type" => "StructElem", "S" => "Document", "P" => root, "Pg" => page, "K" => vec![Object::Reference(first), Object::Reference(second)] }.into());
    for (id, mcid) in [(first, 0), (second, 1)] {
        doc.objects.insert(id, dictionary! { "Type" => "StructElem", "S" => "Standard", "P" => document, "Pg" => page, "K" => vec![Object::Integer(mcid)], "A" => dictionary! { "O" => "Layout", "Placement" => "Block" } }.into());
    }
    let dict = doc.get_dictionary_mut(page).unwrap();
    dict.set("Contents", stream);
    dict.set("StructParents", 0);
    let catalog = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
    doc.get_dictionary_mut(catalog)
        .unwrap()
        .set("StructTreeRoot", root);
    (doc, [page, root, document, first, second, parents])
}

#[test]
fn textedit_tagged_limits_have_valid_boundary_controls() {
    for count in [4096, 4097] {
        let (mut doc, ids) = fixture(CONTENT);
        let mut slots = vec![Object::Reference(ids[3]), Object::Reference(ids[4])];
        slots.resize(count, Object::Null);
        doc.get_dictionary_mut(ids[5])
            .unwrap()
            .set("Nums", vec![Object::Integer(0), Object::Array(slots)]);
        let result = textedit::scan(&doc, 0);
        if count == 4096 {
            assert_eq!(result.unwrap().runs.len(), 2);
        } else {
            assert_eq!(
                result.unwrap_err(),
                "tagged parent content is empty or exceeds its limit"
            );
        }
    }
    let (mut doc, ids) = fixture(CONTENT);
    let second = doc.add_object(doc.objects[&ids[0]].clone());
    let pages = doc
        .get_dictionary(ids[0])
        .unwrap()
        .get(b"Parent")
        .unwrap()
        .as_reference()
        .unwrap();
    doc.get_dictionary_mut(pages).unwrap().set(
        "Kids",
        vec![Object::Reference(ids[0]), Object::Reference(second)],
    );
    doc.get_dictionary_mut(pages).unwrap().set("Count", 2);
    assert!(textedit::scan(&doc, 0).is_err());
}

#[test]
fn textedit_tagged_round_trip_preserves_structure_and_marked_content() {
    let (mut doc, ids) = fixture(CONTENT);
    let before = textedit::scan(&doc, 0).unwrap();
    let objects = doc.objects.clone();
    let edit = Change {
        layout: None,
        page: 0,
        revision: before.revision,
        operator: before.runs[0].operator,
        original: "FIRST".into(),
        replacement: "IN".into(),
    };
    textedit::write(&mut doc, &[edit]).unwrap();
    let after = textedit::scan(&doc, 0).unwrap();
    assert_eq!(after.runs[0].text, "IN");
    assert_eq!(after.runs[1], before.runs[1]);
    for (id, object) in objects {
        if id != ids[0] {
            assert_eq!(doc.objects[&id], object);
        }
    }
    let content = lopdf::content::Content::decode_strict(&doc.get_page_content(ids[0])).unwrap();
    let original = lopdf::content::Content::decode_strict(CONTENT).unwrap();
    assert_eq!(content.operations.len(), original.operations.len());
    for (a, b) in content.operations.iter().zip(original.operations) {
        if a.operator != "Tj" {
            assert_eq!(a.operator, b.operator);
            assert_eq!(a.operands, b.operands);
        }
    }
    // Structure order need not be drawing order; preserve the authored order.
    doc.get_dictionary_mut(ids[2]).unwrap().set(
        "K",
        vec![Object::Reference(ids[4]), Object::Reference(ids[3])],
    );
    assert_eq!(textedit::scan(&doc, 0).unwrap().runs.len(), 2);
}

#[test]
fn textedit_tagged_refuses_semantic_overrides_and_stale_layout_attributes() {
    // Alt, ActualText and a title are kept and pin their element instead;
    // see pinned_tests. C needs a ClassMap, which this fixture does not have.
    for index in [2, 3, 4] {
        for key in ["E", "C"] {
            let (mut doc, ids) = fixture(CONTENT);
            let before = textedit::scan(&doc, 0).unwrap();
            let edit = Change {
                layout: None,
                page: 0,
                revision: before.revision,
                operator: before.runs[0].operator,
                original: "FIRST".into(),
                replacement: "IN".into(),
            };
            doc.get_dictionary_mut(ids[index])
                .unwrap()
                .set(key, Object::string_literal("OLD TEXT"));
            let objects = doc.objects.clone();
            assert!(
                textedit::write(&mut doc, &[edit]).is_err(),
                "accepted {key} on {index}"
            );
            assert_eq!(doc.objects, objects);
        }
    }
    for key in ["BBox", "Width", "Height", "TextAlign"] {
        let (mut doc, ids) = fixture(CONTENT);
        doc.get_dictionary_mut(ids[3])
            .unwrap()
            .get_mut(b"A")
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set(key, 1);
        assert!(textedit::scan(&doc, 0).is_err(), "accepted {key}");
    }
}

#[test]
fn textedit_tagged_requires_both_parent_directions_and_bounded_unique_ids() {
    for mode in 0..14 {
        let (mut doc, ids) = fixture(CONTENT);
        match mode {
            0 => doc.get_dictionary_mut(ids[3]).unwrap().set("P", ids[1]),
            1 => doc.get_dictionary_mut(ids[3]).unwrap().set("Pg", ids[1]),
            2 => doc
                .get_dictionary_mut(ids[3])
                .unwrap()
                .set("K", vec![Object::Integer(1)]),
            3 => doc
                .get_dictionary_mut(ids[3])
                .unwrap()
                .set("K", vec![Object::Integer(-1)]),
            4 => doc
                .get_dictionary_mut(ids[3])
                .unwrap()
                .set("K", vec![Object::Integer(128)]),
            5 => doc.get_dictionary_mut(ids[5]).unwrap().set(
                "Nums",
                vec![
                    Object::Integer(0),
                    Object::Array(vec![ids[4].into(), ids[3].into()]),
                ],
            ),
            6 => doc
                .get_dictionary_mut(ids[0])
                .unwrap()
                .set("StructParents", 1),
            7 => doc
                .get_dictionary_mut(ids[2])
                .unwrap()
                .set("K", vec![Object::Reference(ids[3]); 129]),
            8 => doc
                .get_dictionary_mut(ids[2])
                .unwrap()
                .set("K", vec![Object::Reference(ids[3]); 2]),
            9 => doc
                .get_dictionary_mut(ids[2])
                .unwrap()
                .set("K", vec![Object::Reference(ids[2])]),
            10 => doc
                .get_dictionary_mut(ids[3])
                .unwrap()
                .set("K", vec![Object::Reference(ids[2])]),
            11 => doc
                .get_dictionary_mut(ids[1])
                .unwrap()
                .set("RoleMap", dictionary! { "Standard" => "Figure" }),
            12 => doc
                .get_dictionary_mut(ids[5])
                .unwrap()
                .set("Kids", vec![Object::Reference(ids[5])]),
            13 => doc.get_dictionary_mut(ids[3]).unwrap().set("Type", "Other"),
            _ => unreachable!(),
        }
        assert!(textedit::scan(&doc, 0).is_err(), "accepted mode {mode}");
    }
}

#[test]
fn textedit_tagged_requires_balanced_unique_markers_and_paragraph_text() {
    let source = std::str::from_utf8(CONTENT).unwrap();
    for text in [
        format!("/Standard << /MCID 0 >> BDC BT /F1 12 Tf 40 210 Td (FIRST) Tj ET EMC {source}"),
        source.replace("/MCID 0", "/MCID 1"),
        source.replace("/MCID 0", "/MCID -1"),
        source.replace("/MCID 0", "/MCID 1000000"),
        source.replace("/MCID 0", "/MCID 0 /ActualText (OLD)"),
        source.replace("/Standard << /MCID 0 >> BDC", "/Artifact BMC"),
        source.replace("/Standard << /MCID 0 >> BDC", ""),
        source.replace("/Artifact BMC q EMC", "/Artifact BMC q"),
        source.replace("/Standard << /MCID 0 >> BDC", "/Artifact << /MCID 0 >> BDC"),
        source.replace(
            "/Standard << /MCID 0 >> BDC",
            "/Standard /NamedProperties BDC",
        ),
        source.replace("(FIRST) Tj", ""),
        source.replace("ET EMC Q", "ET Q"),
        source.replace("BT /F1", "BT EMC /F1"),
    ] {
        let (doc, _) = fixture(text.as_bytes());
        assert!(textedit::scan(&doc, 0).is_err(), "accepted {text}");
    }
}

#[test]
fn textedit_tagged_artifact_and_unmarked_text_remain_read_only() {
    for wrapped in [false, true] {
        let source = std::str::from_utf8(CONTENT).unwrap();
        let extra = "BT /F1 12 Tf 10 10 Td (FIRST) Tj ET";
        let extra = if wrapped {
            format!("/Artifact BMC {extra} EMC")
        } else {
            extra.into()
        };
        let (mut doc, ids) = fixture(format!("{source} {extra}").as_bytes());
        let before = textedit::scan(&doc, 0).unwrap();
        assert_eq!(before.runs.len(), 2);
        let inspection = textedit::inspect(&doc, 0).unwrap();
        assert_eq!(inspection.preserved.len(), 1);
        assert_eq!(inspection.preserved[0].text, "FIRST");
        textedit::write(
            &mut doc,
            &[Change {
                layout: None,
                page: 0,
                revision: before.revision,
                operator: before.runs[0].operator,
                original: "FIRST".into(),
                replacement: "IN".into(),
            }],
        )
        .unwrap();
        assert_eq!(textedit::scan(&doc, 0).unwrap().runs[0].text, "IN");
        assert!(String::from_utf8(doc.get_page_content(ids[0]))
            .unwrap()
            .trim_end()
            .ends_with(&extra));
    }
}

#[test]
fn textedit_tagged_painted_content_preserves_structure_and_refuses_items_that_paint_nothing() {
    for path in [
        "/Im Do",
        "0 0 20 20 re f",
        "0 0 20 20 re S",
        "0 0 20 20 re B*",
        "0 0 m 20 20 l S",
        "0 0 m 20 20 l h S",
        "0 0 m 20 20 l n",
        "0 0 m 20 20 l h n",
        "0 0 20 20 re n",
        "0 0 300 240 re W n",
        "n",
        "q Q",
        ".5 g",
        "",
    ] {
        let painted = matches!(
            path,
            "/Im Do"
                | "0 0 20 20 re f"
                | "0 0 20 20 re S"
                | "0 0 20 20 re B*"
                | "0 0 m 20 20 l S"
                | "0 0 m 20 20 l h S"
        ) || path.is_empty();
        // Paint outside the item must not make an item that paints nothing
        // valid. An item with no operator at all -- InDesign's empty
        // paragraph -- holds nothing the editor does not model, and is kept.
        let body = format!("0 0 20 20 re f /Standard << /MCID 0 >> BDC {path} EMC /Standard << /MCID 1 >> BDC BT /F1 12 Tf 40 140 Td (SECOND) Tj ET EMC");
        let (mut doc, ids) = fixture(body.as_bytes());
        if path == "/Im Do" {
            let image = doc.add_object(Stream::new(
                dictionary! {
                    "Subtype" => "Image", "Width" => 1, "Height" => 1,
                    "BitsPerComponent" => 8, "ColorSpace" => "DeviceGray",
                },
                vec![127],
            ));
            let mut resources = textedit::resources(&doc, ids[0]).unwrap().clone();
            resources.set("XObject", dictionary! { "Im" => image });
            doc.get_dictionary_mut(ids[0])
                .unwrap()
                .set("Resources", resources);
        }
        let objects = doc.objects.clone();
        let result = textedit::scan(&doc, 0);
        assert_eq!(result.is_ok(), painted, "{path}: {result:?}");
        if !painted {
            assert_eq!(result.unwrap_err(), super::INVALID);
            continue;
        }
        let before = result.unwrap();
        assert_eq!(before.runs.len(), 1);
        textedit::write(
            &mut doc,
            &[Change {
                layout: None,
                page: 0,
                revision: before.revision,
                operator: before.runs[0].operator,
                original: "SECOND".into(),
                replacement: "IN".into(),
            }],
        )
        .unwrap();
        assert_eq!(textedit::scan(&doc, 0).unwrap().runs[0].text, "IN");
        for (id, object) in objects {
            if id != ids[0] {
                assert_eq!(doc.objects[&id], object);
            }
        }
        let original = lopdf::content::Content::decode_strict(body.as_bytes()).unwrap();
        let after = lopdf::content::Content::decode_strict(&doc.get_page_content(ids[0])).unwrap();
        assert_eq!(original.operations.len(), after.operations.len());
        for (a, b) in original.operations.iter().zip(after.operations) {
            assert_eq!(a.operator, b.operator);
            if a.operator != "Tj" {
                assert_eq!(a.operands, b.operands);
            }
        }
    }
}

#[test]
fn textedit_inline_separators_retain_tagged_paragraph_ownership() {
    let span = "/Span << /ActualText <FEFF0009> >> BDC ( ) Tj EMC";
    let source = std::str::from_utf8(CONTENT)
        .unwrap()
        .replace("(FIRST) Tj", &format!("(FIRST) Tj {span}"));
    let (mut doc, ids) = fixture(source.as_bytes());
    let original: Vec<_> = ids[1..].iter().map(|id| doc.objects[id].clone()).collect();
    let runs = textedit::scan(&doc, 0).unwrap();
    assert_eq!(runs.runs.len(), 2);
    textedit::write(
        &mut doc,
        &[Change {
            layout: None,
            page: 0,
            revision: runs.revision,
            operator: runs.runs[0].operator,
            original: "FIRST".into(),
            replacement: "FI".into(),
        }],
    )
    .unwrap();
    assert_eq!(
        ids[1..]
            .iter()
            .map(|id| doc.objects[id].clone())
            .collect::<Vec<_>>(),
        original
    );
    assert_eq!(textedit::scan(&doc, 0).unwrap().runs.len(), 2);
    let unmarked = format!("BT /F1 12 Tf 10 10 Td (SIDE) Tj {span} ET");
    let (mut doc, ids) = fixture(format!("{source} {unmarked}").as_bytes());
    let runs = textedit::scan(&doc, 0).unwrap();
    assert_eq!(
        runs.runs
            .iter()
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>(),
        ["FIRST", "SECOND"]
    );
    assert!(textedit::inspect(&doc, 0)
        .unwrap()
        .preserved
        .iter()
        .any(|r| r.text == "SIDE"));
    textedit::write(
        &mut doc,
        &[Change {
            layout: None,
            page: 0,
            revision: runs.revision,
            operator: runs.runs[0].operator,
            original: "FIRST".into(),
            replacement: "FI".into(),
        }],
    )
    .unwrap();
    assert!(String::from_utf8(doc.get_page_content(ids[0]))
        .unwrap()
        .trim_end()
        .ends_with(&unmarked));
}

#[test]
fn textedit_tagged_metadata_representations_preserve_the_original_graph() {
    for flags in 0..16 {
        let (mut doc, ids) = fixture(CONTENT);
        let direct = textedit::scan(&doc, 0).unwrap();
        for (bit, owner, key) in [
            (1, ids[1], "RoleMap"),
            (2, ids[3], "A"),
            (4, ids[5], "Nums"),
        ] {
            if flags & bit != 0 {
                let value = doc
                    .get_dictionary(owner)
                    .unwrap()
                    .get(key.as_bytes())
                    .unwrap()
                    .clone();
                let reference = doc.add_object(value);
                doc.get_dictionary_mut(owner).unwrap().set(key, reference);
            }
        }
        if flags & 8 != 0 {
            for id in &ids[2..5] {
                doc.get_dictionary_mut(*id).unwrap().remove(b"Type");
            }
        }
        let before = textedit::scan(&doc, 0).unwrap();
        assert_eq!(before.runs, direct.runs);
        let objects = doc.objects.clone();
        let change = Change {
            layout: None,
            page: 0,
            revision: before.revision,
            operator: before.runs[0].operator,
            original: "FIRST".into(),
            replacement: "IN".into(),
        };
        textedit::write(&mut doc, &[change]).unwrap();
        let after = textedit::scan(&doc, 0).unwrap();
        assert_eq!(after.runs[0].text, "IN");
        assert_eq!(after.runs[1], before.runs[1]);
        for (id, object) in objects {
            if id != ids[0] {
                assert_eq!(doc.objects[&id], object);
            }
        }
    }
}

#[test]
fn textedit_tagged_metadata_references_keep_validation_and_atomic_refusal() {
    for (owner, key) in [(1, "RoleMap"), (3, "A"), (5, "Nums")] {
        for mode in 0..8 {
            let (mut doc, ids) = fixture(CONTENT);
            let before = textedit::scan(&doc, 0).unwrap();
            let edit = Change {
                layout: None,
                page: 0,
                revision: before.revision,
                operator: before.runs[0].operator,
                original: "FIRST".into(),
                replacement: "IN".into(),
            };
            let value = match mode {
                0 => Object::Null,
                1 => Object::Boolean(false),
                2 => Object::Array(vec![]),
                3 => Object::Reference((999999, 0)),
                4 => {
                    let cycle = doc.new_object_id();
                    doc.objects.insert(cycle, Object::Reference(cycle));
                    Object::Reference(cycle)
                }
                5 => {
                    let a = doc.new_object_id(); let b = doc.new_object_id();
                    doc.objects.insert(a, b.into()); doc.objects.insert(b, a.into());
                    Object::Reference(a)
                }
                6 | 7 => match key {
                    "RoleMap" => dictionary! { "Standard" => "Figure" }.into(),
                    "A" => dictionary! { "O" => "Layout", "Placement" => "Block", "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()] }.into(),
                    _ => Object::Array(vec![0.into(), Object::Array(vec![ids[4].into(), ids[3].into()])]),
                },
                _ => unreachable!(),
            };
            // Check the same semantic error both inline and behind a reference.
            let value = if mode == 7 {
                value
            } else {
                Object::Reference(doc.add_object(value))
            };
            doc.get_dictionary_mut(ids[owner]).unwrap().set(key, value);
            let objects = doc.objects.clone();
            assert!(
                textedit::scan(&doc, 0).is_err(),
                "accepted {key} mode {mode}"
            );
            assert!(textedit::write(&mut doc, &[edit]).is_err());
            assert_eq!(doc.objects, objects);
        }
    }
    for value in [
        Object::Null,
        Object::Boolean(false),
        Object::Name(b"Other".to_vec()),
        Object::Reference((999999, 0)),
    ] {
        for owner in [2, 3, 4] {
            let (mut doc, ids) = fixture(CONTENT);
            doc.get_dictionary_mut(ids[owner])
                .unwrap()
                .set("Type", value.clone());
            assert!(textedit::scan(&doc, 0).is_err());
        }
    }
}
