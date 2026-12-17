use std::fs;
use trazempo_pose::{Joint, Project};

#[test]
fn regenerate_and_retime_without_baking_body_or_wrist_edits() {
    let dir = std::env::temp_dir().join(format!("scout-motion-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = r#"{"character":"scout","action":"jump","duration":4,"pivots":[[192,171],[0,-45],[0,-35]],"rotation":[[],[],[]],"motion":{"x":[[0,0,"ease_in"],[1,100,"linear"]],"wrist":[[0,5,"hold"]]}}"#;
    let edits = r#"[{"character":"scout","action":"jump","property":"x","delta":[[0,5]]},{"character":"scout","action":"other","property":"x","delta":[[0,100]]},{"character":"scout","action":"jump","joint":"wrist","rotation":[[0,0],[0.5,30],[1,0]]}]"#;
    fs::write(dir.join("scene.json"), source).unwrap();
    fs::write(dir.join("edits.json"), edits).unwrap();
    let project = Project::load(&dir).unwrap();
    let copy = dir.join("copy");
    project
        .with_adjustments(&project.adjustments())
        .unwrap()
        .save(&copy)
        .unwrap();
    for p in [&dir, &copy] {
        let project = Project::load(p).unwrap();
        let sample = project.sample(2.);
        assert_eq!(sample.translation.0, 30.);
        assert_eq!(sample.pose.local(Joint::Wrist).degrees, 35.);
    }
    assert_eq!(fs::read_to_string(dir.join("scene.json")).unwrap(), source);
    fs::write(
        dir.join("scene.json"),
        source.replace(":4,", ":8,").replace("100,", "200,"),
    )
    .unwrap();
    let retimed = Project::load(&dir).unwrap().sample(4.);
    assert_eq!(retimed.translation.0, 55.);
    assert_eq!(retimed.pose.local(Joint::Wrist).degrees, 35.);
    assert_eq!(fs::read_to_string(dir.join("edits.json")).unwrap(), edits);
    fs::remove_dir_all(dir).unwrap();
}
