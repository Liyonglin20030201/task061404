use std::path::Path;

#[test]
fn test_detect_node_project() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("node_project");
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Node);
}

#[test]
fn test_detect_python_project() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("python_project");
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Python);
}

#[test]
fn test_detect_go_project() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("go_project");
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Go);
}

#[test]
fn test_detect_unknown_project() {
    let dir = std::env::temp_dir();
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Unknown);
}

#[test]
fn test_project_type_from_str() {
    assert_eq!(
        deployer::project::ProjectType::from_str("node"),
        deployer::project::ProjectType::Node
    );
    assert_eq!(
        deployer::project::ProjectType::from_str("python"),
        deployer::project::ProjectType::Python
    );
    assert_eq!(
        deployer::project::ProjectType::from_str("go"),
        deployer::project::ProjectType::Go
    );
    assert_eq!(
        deployer::project::ProjectType::from_str("unknown"),
        deployer::project::ProjectType::Unknown
    );
}
