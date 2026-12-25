use std::{fs, path::Path};

#[test]
fn every_crate_root_refuses_a_bare_start() {
    let builder = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut checked = 0;
    for entry in fs::read_dir(&builder).unwrap() {
        let folder = entry.unwrap().path();
        let manifest = folder.join("Cargo.toml");
        if !folder.is_dir() || !manifest.is_file() {
            continue;
        }
        checked += 1;
        let contents = fs::read_to_string(&manifest)
            .unwrap_or_else(|error| panic!("{}: {error}", manifest.display()));
        let mut lines = contents.lines().map(str::trim);
        assert!(
            lines.any(|line| line == "[lints]")
                && lines
                    .take_while(|line| !line.starts_with('['))
                    .any(|line| line == "workspace = true"),
            "{} must inherit workspace lints with [lints] and workspace = true",
            manifest.display()
        );

        let mut roots = vec![folder.join("src/lib.rs"), folder.join("src/main.rs")];
        let bin = folder.join("src/bin");
        if bin.is_dir() {
            for entry in
                fs::read_dir(&bin).unwrap_or_else(|error| panic!("{}: {error}", bin.display()))
            {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|extension| extension == "rs") {
                    roots.push(path);
                }
            }
        }
        for root in roots.into_iter().filter(|root| root.is_file()) {
            let contents = fs::read_to_string(&root)
                .unwrap_or_else(|error| panic!("{}: {error}", root.display()));
            assert!(
                contents.lines().any(|line| {
                    line == "#![cfg_attr(not(test), deny(clippy::disallowed_methods))]"
                }),
                "{} must deny bare child starts",
                root.display()
            );
        }
    }
    assert!(
        checked >= 11,
        "{}: checked only {checked} crate folders; expected at least eleven",
        builder.display()
    );
}
