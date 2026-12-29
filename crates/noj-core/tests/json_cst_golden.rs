#![allow(clippy::unwrap_used, clippy::expect_used)]

use noj_core::api::json_cst::{
    apply_cst_patch, check_type_change_loss, minify_json_cst, normalize_lenient_json,
    parse_json_cst, parse_json_cst_spanned, parse_json_cst_with_limit, print_spanned_cst,
    search_json_cst, CstFieldType, CstPatchOp, CstPathSegment, CstUndoStack, CstValueInput,
    JsonCstPatchError, JsonNode, SpannedKind, TypeChangeCheck, DEFAULT_VFE_DEPTH_LIMIT,
    MAX_CST_UNDO_STEPS,
};

#[test]
fn golden_byte_exact_set_value_preserves_everything_else() {
    let input = "{\"id\": 9007199254740993, \"price\": 1.00, \"dup\": 1, \"dup\": 2, \"dyn\": {{req_id}}, \"name\": \"old\"}\r\n";
    let doc = parse_json_cst_spanned(input).unwrap();
    assert_eq!(print_spanned_cst(input, &doc), input);
    assert_eq!(
        doc.duplicate_paths,
        vec![
            vec![CstPathSegment::ObjectEntry {
                index: 2,
                key: "dup".into(),
            }],
            vec![CstPathSegment::ObjectEntry {
                index: 3,
                key: "dup".into(),
            }],
        ]
    );

    let outcome = apply_cst_patch(
        input,
        &CstPatchOp::SetValue {
            path: vec![CstPathSegment::ObjectEntry {
                index: 5,
                key: "name".into(),
            }],
            value: CstValueInput::String {
                decoded: "new".into(),
            },
        },
    )
    .unwrap();

    assert_eq!(
        outcome.source,
        "{\"id\": 9007199254740993, \"price\": 1.00, \"dup\": 1, \"dup\": 2, \"dyn\": {{req_id}}, \"name\": \"new\"}\r\n"
    );
    assert_eq!(outcome.duplicate_paths.len(), 2);
}

#[test]
fn preserves_special_numbers_surrogates_and_mixed_crlf_lf() {
    let input = "{\r\n  \"a\": 1.00,\n  \"b\": -0,\r\n  \"c\": 1e+5,\n  \"big\": 9007199254740993,\r\n  \"emoji\": \"\\uD83D\\uDE00\"\n}";
    let doc = parse_json_cst_spanned(input).unwrap();
    assert_eq!(print_spanned_cst(input, &doc), input);

    let minified = minify_json_cst(input).unwrap();
    assert_eq!(
        minified,
        r#"{"a":1.00,"b":-0,"c":1e+5,"big":9007199254740993,"emoji":"\uD83D\uDE00"}"#
    );
}

#[test]
fn duplicate_key_edit_delete_and_move_by_index() {
    let input = "{\n  \"dup\": 1,\n  \"mid\": \"x\",\n  \"dup\": 2\n}";

    // Edit 2nd "dup" without touching 1st "dup"
    let edited = apply_cst_patch(
        input,
        &CstPatchOp::SetValue {
            path: vec![CstPathSegment::ObjectEntry {
                index: 2,
                key: "dup".into(),
            }],
            value: CstValueInput::Number { raw: "2.00".into() },
        },
    )
    .unwrap();
    assert_eq!(
        edited.source,
        "{\n  \"dup\": 1,\n  \"mid\": \"x\",\n  \"dup\": 2.00\n}"
    );
    assert_eq!(edited.duplicate_paths.len(), 2);

    // Move 2nd "dup" to index 0
    let moved = apply_cst_patch(
        &edited.source,
        &CstPatchOp::MoveEntry {
            parent: vec![],
            from_index: 2,
            to_index: 0,
        },
    )
    .unwrap();
    assert_eq!(
        moved.source,
        "{\n  \"dup\": 2.00,\n  \"dup\": 1,\n  \"mid\": \"x\"\n}"
    );

    // Delete 1st "dup" (now at index 0) -> duplicate_paths clears
    let deleted = apply_cst_patch(
        &moved.source,
        &CstPatchOp::DeleteEntry {
            path: vec![CstPathSegment::ObjectEntry {
                index: 0,
                key: "dup".into(),
            }],
        },
    )
    .unwrap();
    assert_eq!(deleted.source, "{\n  \"dup\": 1,\n  \"mid\": \"x\"\n}");
    assert!(deleted.duplicate_paths.is_empty());
}

#[test]
fn insert_rename_and_array_operations_preserve_style() {
    let input = "{\r\n  \"a\": 1,\r\n  \"arr\": [10, 20]\r\n}";

    let inserted = apply_cst_patch(
        input,
        &CstPatchOp::InsertObjectEntry {
            parent: vec![],
            index: 1,
            key: "b".into(),
            value: CstValueInput::Placeholder {
                raw: "{{ $timestamp }}".into(),
            },
        },
    )
    .unwrap();
    assert_eq!(
        inserted.source,
        "{\r\n  \"a\": 1,\r\n  \"b\": {{ $timestamp }},\r\n  \"arr\": [10, 20]\r\n}"
    );

    let renamed = apply_cst_patch(
        &inserted.source,
        &CstPatchOp::RenameKey {
            path: vec![CstPathSegment::ObjectEntry {
                index: 1,
                key: "b".into(),
            }],
            new_key: "ts".into(),
        },
    )
    .unwrap();
    assert_eq!(
        renamed.source,
        "{\r\n  \"a\": 1,\r\n  \"ts\": {{ $timestamp }},\r\n  \"arr\": [10, 20]\r\n}"
    );

    let arr_path = vec![CstPathSegment::ObjectEntry {
        index: 2,
        key: "arr".into(),
    }];
    let pushed = apply_cst_patch(
        &renamed.source,
        &CstPatchOp::InsertArrayItem {
            parent: arr_path.clone(),
            index: 2,
            value: CstValueInput::Number { raw: "30".into() },
        },
    )
    .unwrap();
    assert!(pushed.source.contains("\"arr\": [10, 20, 30]"));

    let reordered = apply_cst_patch(
        &pushed.source,
        &CstPatchOp::MoveEntry {
            parent: arr_path,
            from_index: 2,
            to_index: 0,
        },
    )
    .unwrap();
    assert!(reordered.source.contains("\"arr\": [30, 10, 20]"));
}

#[test]
fn unquoted_placeholders_and_minify_fidelity() {
    let input = "{ \"id\" : {{req_id}} , \"ts\" : {{ $timestamp }} , \"v\" : 1.00 }";
    let cst = parse_json_cst(input).unwrap();
    let JsonNode::Object(entries) = &cst.root else {
        panic!("expected object");
    };
    assert_eq!(
        entries[0].1,
        JsonNode::Placeholder {
            raw: "{{req_id}}".into(),
            name: "req_id".into(),
        }
    );
    assert_eq!(
        entries[1].1,
        JsonNode::Placeholder {
            raw: "{{ $timestamp }}".into(),
            name: "$timestamp".into(),
        }
    );

    let minified = minify_json_cst(input).unwrap();
    assert_eq!(
        minified,
        r#"{"id":{{req_id}},"ts":{{ $timestamp }},"v":1.00}"#
    );
}

#[test]
fn depth_over_100_emits_raw_fallback() {
    let depth = DEFAULT_VFE_DEPTH_LIMIT + 5;
    let mut input = String::new();
    for _ in 0..depth {
        input.push('[');
    }
    input.push_str("42");
    for _ in 0..depth {
        input.push(']');
    }

    let doc = parse_json_cst_spanned(&input).unwrap();
    let mut cur = &doc.root;
    loop {
        match &cur.kind {
            SpannedKind::Array { items } => {
                cur = &items[0];
            }
            SpannedKind::RawFallback { raw, depth: d } => {
                assert_eq!(*d, DEFAULT_VFE_DEPTH_LIMIT);
                assert_eq!(raw, "[[[[[42]]]]]");
                break;
            }
            other => panic!("unexpected node: {other:?}"),
        }
    }

    // Custom smaller limit works too
    let small = parse_json_cst_with_limit(r#"{"a":{"b":[1,2]}}"#, 2).unwrap();
    let SpannedKind::Object { entries } = &small.root.kind else {
        panic!("expected object");
    };
    let SpannedKind::Object { entries: inner } = &entries[0].value.kind else {
        panic!("expected inner object");
    };
    assert_eq!(
        inner[0].value.kind,
        SpannedKind::RawFallback {
            raw: "[1,2]".into(),
            depth: 2,
        }
    );
}

#[test]
fn type_change_safe_vs_lossy_rejection() {
    let input = r#"{"numStr": "123", "badStr": "abc", "obj": {"k": 1}}"#;

    assert!(matches!(
        check_type_change_loss(
            &JsonNode::String {
                raw: "\"123\"".into(),
                decoded: "123".into(),
            },
            CstFieldType::Number
        ),
        TypeChangeCheck::Safe {
            preview: CstValueInput::Number { ref raw }
        } if raw == "123"
    ));

    // Safe conversion succeeds without confirmed_lossy
    let safe = apply_cst_patch(
        input,
        &CstPatchOp::ChangeType {
            path: vec![CstPathSegment::ObjectEntry {
                index: 0,
                key: "numStr".into(),
            }],
            target_type: CstFieldType::Number,
            confirmed_lossy: false,
        },
    )
    .unwrap();
    assert_eq!(
        safe.source,
        r#"{"numStr": 123, "badStr": "abc", "obj": {"k": 1}}"#
    );

    // Lossy non-numeric string -> number rejected when confirmed_lossy == false
    let err = apply_cst_patch(
        input,
        &CstPatchOp::ChangeType {
            path: vec![CstPathSegment::ObjectEntry {
                index: 1,
                key: "badStr".into(),
            }],
            target_type: CstFieldType::Number,
            confirmed_lossy: false,
        },
    )
    .unwrap_err();
    assert!(matches!(err, JsonCstPatchError::LossyTypeChange { .. }));

    // Lossy non-empty object -> string rejected unless confirmed_lossy == true
    let obj_err = apply_cst_patch(
        input,
        &CstPatchOp::ChangeType {
            path: vec![CstPathSegment::ObjectEntry {
                index: 2,
                key: "obj".into(),
            }],
            target_type: CstFieldType::String,
            confirmed_lossy: false,
        },
    )
    .unwrap_err();
    assert!(matches!(obj_err, JsonCstPatchError::LossyTypeChange { .. }));

    let confirmed = apply_cst_patch(
        input,
        &CstPatchOp::ChangeType {
            path: vec![CstPathSegment::ObjectEntry {
                index: 2,
                key: "obj".into(),
            }],
            target_type: CstFieldType::String,
            confirmed_lossy: true,
        },
    )
    .unwrap();
    assert_eq!(
        confirmed.source,
        r#"{"numStr": "123", "badStr": "abc", "obj": ""}"#
    );
}

#[test]
fn undo_stack_caps_at_100_steps_and_supports_redo() {
    let mut stack = CstUndoStack::new();
    assert!(!stack.can_undo());
    assert!(!stack.can_redo());

    for i in 0..120usize {
        stack.apply(
            format!("edit-{i}"),
            format!("{{\"n\":{i}}}"),
            format!("{{\"n\":{}}}", i + 1),
        );
    }
    assert_eq!(stack.len(), MAX_CST_UNDO_STEPS);
    assert!(stack.can_undo());
    assert!(!stack.can_redo());

    let prev = stack.undo().unwrap();
    assert_eq!(prev, "{\"n\":119}");
    assert!(stack.can_redo());

    let redone = stack.redo().unwrap();
    assert_eq!(redone, "{\"n\":120}");

    // New edit after undo clears redo branch
    let _ = stack.undo().unwrap();
    stack.apply("branch", "{\"n\":119}", "{\"n\":999}");
    assert!(!stack.can_redo());
    assert_eq!(stack.undo(), Some("{\"n\":119}"));
}

#[test]
fn search_json_cst_matches_keys_and_values_case_insensitively() {
    let input = r#"{"UserName": "Alice", "meta": {"tag": "ADMIN", "dyn": {{req_id}}}, "list": ["alice@example.com", 42]}"#;
    let hits = search_json_cst(input, "ALICE").unwrap();
    assert_eq!(
        hits,
        vec![
            vec![CstPathSegment::ObjectEntry {
                index: 0,
                key: "UserName".into(),
            }],
            vec![
                CstPathSegment::ObjectEntry {
                    index: 2,
                    key: "list".into(),
                },
                CstPathSegment::ArrayIndex(0),
            ],
        ]
    );

    let key_hits = search_json_cst(input, "req_id").unwrap();
    assert_eq!(
        key_hits,
        vec![vec![
            CstPathSegment::ObjectEntry {
                index: 1,
                key: "meta".into(),
            },
            CstPathSegment::ObjectEntry {
                index: 1,
                key: "dyn".into(),
            },
        ]]
    );
}

#[test]
fn normalize_lenient_json_strips_comments_and_trailing_commas() {
    let input = r#"{
  // line comment
  "url": "https://example.com/*not a comment*/",
  /* block
     comment */
  "items": [1, 2,],
}"#;

    let res = normalize_lenient_json(input).unwrap();
    assert_eq!(res.stripped_comments, 2);
    assert_eq!(res.stripped_trailing_commas, 2);
    assert!(res
        .normalized
        .contains("https://example.com/*not a comment*/"));
    assert!(parse_json_cst(&res.normalized).is_ok());
}
