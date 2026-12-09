use super::storage::*;
use super::*;

fn account() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn course(id: u64, name: &str) -> CourseMeta {
    CourseMeta {
        id,
        code: format!("202620271{id}"),
        subject_code: format!("COMP{id}"),
        name: name.to_string(),
        term: "2026-2027 秋季学期".into(),
    }
}

#[test]
fn course_folder_keeps_a_renamed_folder() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(&root).unwrap();
    let rel = ensure_course_folder(&root, "2026-2027 秋季学期", &course(1, "计算机组成")).unwrap();
    assert_eq!(rel, "2026-2027 秋季学期/计算机组成");
    let dir = root.join(&rel);
    let renamed = dir.with_file_name("计组");
    fs::rename(&dir, &renamed).unwrap();
    let again =
        ensure_course_folder(&root, "2026-2027 秋季学期", &course(1, "计算机组成")).unwrap();
    assert_eq!(again, "2026-2027 秋季学期/计组");
    assert!(renamed.join(MARKER).is_file());
}

#[test]
fn tree_marks_terms_courses_and_plain_folders() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(&root).unwrap();
    let course_rel =
        ensure_course_folder(&root, "2026-2027 秋季学期", &course(1, "计算机组成")).unwrap();
    fs::write(root.join(&course_rel).join("a.pdf"), b"x").unwrap();
    fs::create_dir_all(root.join("随便建的")).unwrap();
    let nodes = tree(&root).unwrap();
    let term = nodes
        .iter()
        .find(|node| node.path == "2026-2027 秋季学期")
        .unwrap();
    assert_eq!(term.kind, "term");
    let course = nodes.iter().find(|node| node.path == course_rel).unwrap();
    assert_eq!(course.kind, "course");
    assert_eq!(course.files, 1);
    assert_eq!(course.course.as_ref().unwrap().subject_code, "COMP1");
    let plain = nodes.iter().find(|node| node.path == "随便建的").unwrap();
    assert_eq!(plain.kind, "folder");
}

#[test]
fn import_keeps_names_and_renames_a_collision() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(root.join("学期/课程")).unwrap();
    let source = data.path().join("作业.pdf");
    fs::write(&source, b"one").unwrap();
    let lock = Mutex::new(());
    let folder = "学期/课程";
    let first = import_files(
        &root,
        folder,
        &[source.to_string_lossy().to_string()],
        &lock,
    );
    assert!(first[0].file.is_some());
    let second = import_files(
        &root,
        folder,
        &[source.to_string_lossy().to_string()],
        &lock,
    );
    let name = second[0].file.as_ref().unwrap().name.clone();
    assert_eq!(name, "作业 (2).pdf");
    assert_eq!(files(&root, folder).unwrap().len(), 2);
}

#[test]
fn binding_needs_a_course_folder_and_round_trips() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(root.join("随便")).unwrap();
    fs::write(root.join("随便/a.pdf"), b"x").unwrap();
    let lock = Mutex::new(());
    assert!(set_binding(
        &root,
        "随便/a.pdf",
        BindingInput {
            assignment: "第一次作业".into(),
            activity_id: Some(9),
            tags: vec![],
            note: String::new(),
        },
        &lock
    )
    .is_err());
    let course_rel =
        ensure_course_folder(&root, "2026-2027 秋季学期", &course(7, "操作系统")).unwrap();
    fs::write(root.join(&course_rel).join("a.pdf"), b"x").unwrap();
    let file = set_binding(
        &root,
        &format!("{course_rel}/a.pdf"),
        BindingInput {
            assignment: "第一次作业".into(),
            activity_id: Some(9),
            tags: vec!["作业".into()],
            note: "终稿".into(),
        },
        &lock,
    )
    .unwrap();
    assert_eq!(file.activity_id, Some(9));
    assert!(file.course.is_some());
    let listed = files(&root, &course_rel).unwrap();
    assert_eq!(listed[0].assignment, "第一次作业");
}

#[test]
fn paths_cannot_escape_the_root() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    assert!(path_of(&root, "../x").is_err());
    assert!(path_of(&root, "/etc/passwd").is_err());
    assert!(path_of(&root, ".xjtu-course.json").is_err());
    assert!(path_of(&root, "学期/课程/a.pdf").is_ok());
}

#[test]
fn preview_import_checks_files_without_copying() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(root.join("学期/课程")).unwrap();
    let source = data.path().join("作业.pdf");
    fs::write(&source, b"one").unwrap();
    let missing = data.path().join("不存在.pdf").to_string_lossy().to_string();
    let preview = preview_import(
        &root,
        "学期/课程",
        &[source.to_string_lossy().to_string(), missing],
    )
    .unwrap();
    assert_eq!(preview[0].name, "作业.pdf");
    assert_eq!(preview[0].size, 3);
    assert!(preview[0].error.is_none());
    assert!(preview[1].error.is_some());
    assert!(files(&root, "学期/课程").unwrap().is_empty());
}

#[test]
fn archive_copies_once_and_binds_without_erasing_user_fields() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(&root).unwrap();
    let course_rel =
        ensure_course_folder(&root, "2026-2027 秋季学期", &course(3, "计算机网络")).unwrap();
    let source = data.path().join("答案.md");
    fs::write(&source, b"answer").unwrap();
    let lock = Mutex::new(());
    let report = archive_files(
        &root,
        &course_rel,
        &[source.to_string_lossy().to_string()],
        42,
        "第二章作业",
        &lock,
    );
    assert!(report.warnings.is_empty());
    assert!(report.files[0].copied);
    assert_eq!(report.files[0].name, "答案.md");

    // The user adds a note and a tag, then submits the same file again.
    let relative = report.files[0].path.clone();
    set_binding(
        &root,
        &relative,
        BindingInput {
            assignment: "第二章作业".into(),
            activity_id: Some(42),
            tags: vec!["终稿".into()],
            note: "老师要求 A4".into(),
        },
        &lock,
    )
    .unwrap();
    let again = archive_files(
        &root,
        &course_rel,
        &[source.to_string_lossy().to_string()],
        42,
        "第二章作业",
        &lock,
    );
    assert!(again.warnings.is_empty());
    assert!(!again.files[0].copied);
    assert_eq!(again.files[0].path, relative);
    let listed = files(&root, &course_rel).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].note, "老师要求 A4");
    assert_eq!(listed[0].tags, vec!["终稿"]);
    assert_eq!(listed[0].activity_id, Some(42));
}

#[test]
fn archive_keeps_a_file_already_in_the_workbench() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(&root).unwrap();
    let course_rel =
        ensure_course_folder(&root, "2026-2027 秋季学期", &course(4, "操作系统")).unwrap();
    fs::write(root.join(&course_rel).join("a.pdf"), b"x").unwrap();
    let lock = Mutex::new(());
    let source = root.join(&course_rel).join("a.pdf");
    let report = archive_files(
        &root,
        &course_rel,
        &[source.to_string_lossy().to_string()],
        7,
        "第一次作业",
        &lock,
    );
    assert!(report.warnings.is_empty());
    assert!(!report.files[0].copied);
    assert_eq!(files(&root, &course_rel).unwrap().len(), 1);
    assert_eq!(
        files(&root, &course_rel).unwrap()[0].assignment,
        "第一次作业"
    );
}

#[test]
fn search_matches_names_assignments_tags_and_folders() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(&root).unwrap();
    let course_rel =
        ensure_course_folder(&root, "2026-2027 秋季学期", &course(5, "计算机网络")).unwrap();
    fs::write(root.join(&course_rel).join("答案.md"), b"x").unwrap();
    fs::write(root.join(&course_rel).join("笔记.md"), b"y").unwrap();
    let lock = Mutex::new(());
    set_binding(
        &root,
        &format!("{course_rel}/答案.md"),
        BindingInput {
            assignment: "第二章作业".into(),
            activity_id: Some(9),
            tags: vec!["终稿".into()],
            note: String::new(),
        },
        &lock,
    )
    .unwrap();
    assert_eq!(search(&root, "第二章", 10).unwrap()[0].name, "答案.md");
    assert_eq!(search(&root, "终稿", 10).unwrap()[0].name, "答案.md");
    assert_eq!(search(&root, "计算机网络", 10).unwrap().len(), 2);
    assert!(search(&root, "  ", 10).is_err());
}

#[test]
fn old_flat_library_is_moved_to_unfiled() {
    let data = tempfile::tempdir().unwrap();
    let root = root(data.path(), &account());
    fs::create_dir_all(root.join("files")).unwrap();
    fs::write(root.join("files/abc.pdf"), b"legacy").unwrap();
    fs::write(
        root.join("index.json"),
        r#"{"version":1,"entries":[{"id":"00000000-0000-4000-8000-000000000000","name":"作业.pdf","storedName":"abc.pdf","size":6,"sha256":"00","addedAt":1,"updatedAt":1,"assignment":"第一次作业","note":"旧"}]}"#,
    )
    .unwrap();
    let nodes = tree(&root).unwrap();
    assert!(nodes.iter().any(|node| node.path == "未归类"));
    let listed = files(&root, UNFILED).unwrap();
    assert_eq!(listed[0].name, "作业.pdf");
    assert_eq!(listed[0].assignment, "第一次作业");
    assert!(!root.join("files/abc.pdf").exists());
}
