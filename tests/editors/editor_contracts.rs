use omniform_editors::*;
use std::fs;

fn temp_dir(label: &str) -> std::path::PathBuf {
    let path =
        std::env::temp_dir().join(format!("omniform-editors-{label}-{}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn preview_detects_magic_and_records_stable_metadata() {
    let dir = temp_dir("preview");
    let input = dir.join("wrong-extension.bin");
    fs::write(&input, b"%PDF-1.7\ncontent").unwrap();
    let preview = PreviewMetadata::inspect(&input).unwrap();
    assert_eq!(preview.kind, Some(EditorKind::Pdf));
    assert_eq!(preview.mime, "application/pdf");
    assert_eq!(preview.size_bytes, 16);
    assert!(!preview.sha256_like_fingerprint.is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn operation_models_have_stable_ids_and_kinds() {
    assert_eq!(
        EditorOperation::Image(ImageOperation::Crop).id(),
        "image.crop"
    );
    assert_eq!(
        EditorOperation::Pdf(PdfOperation::Redact).kind(),
        Some(EditorKind::Pdf)
    );
    assert_eq!(EditorOperation::Copy.kind(), None);
}

#[test]
fn job_plan_rejects_mismatched_editor_and_input() {
    let dir = temp_dir("plan-kind");
    let input = dir.join("sample.png");
    let output = dir.join("out.png");
    fs::write(&input, b"\x89PNG\r\n\x1a\n").unwrap();
    let error = JobPlan::build(
        &input,
        &output,
        EditorOperation::Pdf(PdfOperation::Compress),
        OverwritePolicy::Never,
    )
    .unwrap_err();
    assert!(error.to_string().contains("incompatible"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn job_plan_refuses_same_path_and_existing_output() {
    let dir = temp_dir("plan-safety");
    let input = dir.join("sample.txt");
    let output = dir.join("out.txt");
    fs::write(&input, b"safe").unwrap();
    fs::write(&output, b"existing").unwrap();
    assert!(JobPlan::build(
        &input,
        &input,
        EditorOperation::Copy,
        OverwritePolicy::Never
    )
    .is_err());
    assert!(JobPlan::build(
        &input,
        &output,
        EditorOperation::Copy,
        OverwritePolicy::Never
    )
    .is_err());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn copy_executes_atomically_and_can_backup_existing_output() {
    let dir = temp_dir("copy");
    let input = dir.join("input.txt");
    let output = dir.join("output.txt");
    fs::write(&input, b"new value").unwrap();
    fs::write(&output, b"old value").unwrap();
    let plan = JobPlan::build(
        &input,
        &output,
        EditorOperation::Copy,
        OverwritePolicy::BackupThenReplace,
    )
    .unwrap();
    plan.execute_copy().unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"new value");
    assert_eq!(fs::read(&plan.undo.backup).unwrap(), b"old value");
    fs::remove_dir_all(dir).unwrap();
}

fn valid_redaction() -> PermanentRedactionRequest {
    PermanentRedactionRequest {
        targets: vec![RedactionTarget {
            page: 1,
            bounds: PageBounds {
                width: 612.0,
                height: 792.0,
            },
            rect: RedactionRect {
                x: 10.0,
                y: 20.0,
                width: 100.0,
                height: 40.0,
            },
        }],
        confirmed: true,
        flattened_output: true,
        allow_annotation_only: false,
    }
}

#[test]
fn permanent_redaction_requires_confirmation_and_flattening() {
    let mut request = valid_redaction();
    request.confirmed = false;
    assert!(validate_permanent_redaction(&request).is_err());
    let mut request = valid_redaction();
    request.flattened_output = false;
    assert!(validate_permanent_redaction(&request).is_err());
    let mut request = valid_redaction();
    request.allow_annotation_only = true;
    assert!(validate_permanent_redaction(&request).is_err());
}

#[test]
fn permanent_redaction_rejects_invalid_page_geometry() {
    let mut request = valid_redaction();
    request.targets[0].rect.x = 600.0;
    assert!(validate_permanent_redaction(&request).is_err());
    let mut request = valid_redaction();
    request.targets[0].page = 0;
    assert!(validate_permanent_redaction(&request).is_err());
}

#[test]
fn permanent_redaction_accepts_valid_targets() {
    validate_permanent_redaction(&valid_redaction()).unwrap();
}

#[test]
fn image_session_validates_crop_and_redaction_geometry() {
    let mut image = ImageEditState::new(1920, 1080).unwrap();
    image
        .set_crop(RedactionRect {
            x: 10.0,
            y: 20.0,
            width: 500.0,
            height: 400.0,
        })
        .unwrap();
    image
        .add_redaction(RedactionRect {
            x: 30.0,
            y: 40.0,
            width: 40.0,
            height: 40.0,
        })
        .unwrap();
    assert!(image
        .set_crop(RedactionRect {
            x: 1900.0,
            y: 0.0,
            width: 30.0,
            height: 30.0
        })
        .is_err());
}

#[test]
fn media_timeline_supports_playhead_and_safe_trim() {
    let mut timeline = MediaTimeline::new(120.0).unwrap();
    timeline.set_playhead(42.0).unwrap();
    timeline
        .add_clip(MediaClip {
            id: "intro".into(),
            start: 0.0,
            end: 30.0,
            source: "intro.wav".into(),
        })
        .unwrap();
    timeline.trim_clip("intro", 5.0, 25.0).unwrap();
    assert_eq!(timeline.clips[0].start, 5.0);
    assert!(timeline.set_playhead(121.0).is_err());
}

#[test]
fn media_timeline_merge_rejects_overlap_and_preserves_order() {
    let mut timeline = MediaTimeline::new(120.0).unwrap();
    timeline
        .merge_clip(MediaClip {
            id: "a".into(),
            start: 0.0,
            end: 20.0,
            source: "a.wav".into(),
        })
        .unwrap();
    assert!(timeline
        .merge_clip(MediaClip {
            id: "overlap".into(),
            start: 19.0,
            end: 30.0,
            source: "b.wav".into()
        })
        .is_err());
    timeline
        .merge_clip(MediaClip {
            id: "b".into(),
            start: 20.0,
            end: 30.0,
            source: "b.wav".into(),
        })
        .unwrap();
    assert_eq!(
        timeline
            .clips
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b"]
    );
}

#[test]
fn multipage_preview_and_metadata_are_editable_contracts() {
    let mut preview = MultiPagePreview::new("Report", 3, 800, 1100).unwrap();
    preview.select_page(2).unwrap();
    assert_eq!(preview.current_page, 2);
    let mut metadata = MetadataDocument::default();
    metadata.set("Title", "Quarterly report").unwrap();
    metadata.set("Author", "OMNIFORM").unwrap();
    metadata.remove("Author").unwrap();
    assert_eq!(metadata.entries.len(), 1);
}

#[test]
fn workflow_dag_rejects_cycles_and_unknown_edges() {
    let mut dag = WorkflowDag {
        version: 1,
        ..Default::default()
    };
    dag.add_node(WorkflowNode {
        id: "input".into(),
        operation: "inspect".into(),
    })
    .unwrap();
    dag.add_node(WorkflowNode {
        id: "output".into(),
        operation: "convert".into(),
    })
    .unwrap();
    dag.connect("input", "output").unwrap();
    assert!(dag.connect("output", "input").is_err());
    assert!(dag.connect("missing", "output").is_err());
    assert_eq!(dag.execution_order().unwrap(), vec!["input", "output"]);
}
