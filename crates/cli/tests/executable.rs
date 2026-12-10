use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};
struct Project(PathBuf);
const SETTINGS: &str = "[project]\nname='app'\n[compile]\noutput='meta/build.ondbuild'\ncache-dir='cache'\n[link]\noutput='out/game.bin'\nstartup='external'\nstack-size=256\n[link.ram]\nbase=0x10000000\nsize=65536\n[link.exit]\nmode='loop'\n";
impl Project {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = Self(std::env::temp_dir().join(format!(
            "ond-binary-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        )));
        fs::create_dir_all(p.0.join("app")).unwrap();
        fs::create_dir_all(p.0.join("run")).unwrap();
        p.put("ond.toml", SETTINGS);
        p.put("main.ond", "package main\nfunc main(){}\n");
        p
    }
    fn put(&self, path: &str, text: &str) {
        let path = self.0.join("app").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ond"))
            .current_dir(self.0.join("run"))
            .args(args)
            .output()
            .unwrap()
    }
    fn ok(&self, args: &[&str]) -> Output {
        let o = self.run(args);
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        o
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn cli_01_configured_project_paths_and_binary_output() {
    let p = Project::new();
    p.ok(&["compile", "../app"]);
    assert!(p.0.join("app/meta/build.ondbuild").exists());
    p.ok(&["link", "--project", "../app"]);
    let bytes = fs::read(p.0.join("app/out/game.bin")).unwrap();
    assert_eq!(&bytes[..4], b"ONDX");
    assert!(p.0.join("app/out/game.onddebug").exists());
    let stdout = p.ok(&["link", "--project", "../app", "-o", "-"]);
    assert_eq!(stdout.stdout, bytes);
    assert_eq!(
        p.run(&["link", "--project", "../app", "--project", "../app"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        p.run(&["link", "--project", "../app", "--ram", "0:16"])
            .status
            .code(),
        Some(2)
    );
}
#[test]
fn cli_01_closed_settings_reject_unknown_and_invalid_values() {
    let p = Project::new();
    p.ok(&["compile", "../app"]);
    for text in [
        SETTINGS.replace("startup='external'", "startup='external'\nunknown=1"),
        SETTINGS.replace("size=65536", ""),
        SETTINGS.replace("stack-size=256", "stack-size='256'"),
        SETTINGS.replace("size=65536", "size=4294967296"),
        format!("{SETTINGS}\n[link.rom]\nbase=0x10000000\nsize=65536\n"),
        SETTINGS.replace("mode='loop'", "mode='loop'\naddress=4"),
        SETTINGS.replace("mode='loop'", "mode='loop'\nunknown=4"),
        SETTINGS.replace("output='out/game.bin'", "output=5"),
    ] {
        p.put("ond.toml", &text);
        let result = p.run(&["link", "--project", "../app"]);
        assert_eq!(result.status.code(), Some(1), "accepted {text}");
        assert!(!p.0.join("app/out/game.bin").exists());
    }
}
#[test]
fn removed_test_output_settings_are_unknown_keys() {
    let p = Project::new();
    for text in [
        SETTINGS.replace(
            "cache-dir='cache'",
            "cache-dir='cache'\ntest-output='meta/tests.ondbuild'",
        ),
        SETTINGS.replace(
            "startup='external'",
            "startup='external'\ntest-output='out/tests.bin'",
        ),
    ] {
        p.put("ond.toml", &text);
        let output = p.run(&["compile", "../app"]);
        assert_eq!(output.status.code(), Some(1), "{text}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("test-output"));
    }
}
#[test]
fn cli_01_selection_argument_errors_and_no_automatic_compile() {
    let p = Project::new();
    p.ok(&["compile", "../app"]);
    fs::remove_file(p.0.join("app/main.ond")).unwrap();
    p.ok(&["link", "--project", "../app"]);
    fs::remove_file(p.0.join("app/meta/build.ondbuild")).unwrap();
    assert_eq!(
        p.run(&["link", "--project", "../app"]).status.code(),
        Some(1)
    );
    assert!(!p.0.join("app/meta/build.ondbuild").exists());
    fs::write(p.0.join("ond.toml"), SETTINGS).unwrap();
    assert_eq!(p.run(&["link"]).status.code(), Some(1));
    for args in [
        vec!["compile", "../app", "-v", "-v"],
        vec!["compile", "../app", "--test", "--test"],
        vec!["compile", "../app", "--cache-dir", "other"],
        vec!["link", "--project", "../app", "-o", "one", "-o", "two"],
        vec!["link", "--project", "-o", "x"],
        vec!["link", "--project"],
        vec!["link", "one", "two"],
        vec!["link", "--stack", "4"],
        vec!["link", "--read-only", "0:16"],
        vec!["link", "--return-to", "0"],
    ] {
        assert_eq!(p.run(&args).status.code(), Some(2), "{args:?}");
    }
    let o = p.run(&["link", "--project", "../app", "--", "--ram"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--ram"));
}
fn hash(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
fn decode(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .flat_map(|s| {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>()
        })
        .collect()
}
#[test]
fn hash_01_fixed_binary_vectors() {
    let w = decode(
        "4f4e4458 01000000 01000000 04000000 54000000 50000010 00010010 02000000 01000000 50000000 04000000 50000010 04000000 04000000 04000000 00000000 00000000 54000010 04000000 04000000 000000c0",
    );
    assert_eq!(
        hash(&w),
        "0ce3e1162096eb6b3ce413b0bca4cf3f31209b64b8e1421dcd7563b993ccea72"
    );
    let mut prefixed = vec![0; 4];
    prefixed.extend(w);
    assert_eq!(
        hash(&prefixed),
        "d18d30621891323192bc9c4180cc36a4824be51752b6211e211d449920a34d72"
    );
}
#[test]
fn bin_03_all_startups_debug_sidecars_and_final_addresses() {
    use ond_protocol::{executable::Executable, object::SectionKind};
    for startup in ["ram", "rom", "self"] {
        let p = Project::new();
        let mut settings = SETTINGS.to_string();
        if startup != "ram" {
            settings += &format!(
                "\n[link.rom]\nbase={}\nsize=65536\n",
                if startup == "self" { 0 } else { 4096 }
            );
        }
        if startup == "self" {
            settings = settings.replace("startup='external'", "startup='self'");
        }
        p.put("ond.toml", &settings);
        p.put(
            "main.ond",
            "package main\nvar Counter:u32=3\nfunc main(){}\n",
        );
        p.put("main_test.ond","package main\nimport \"app/dep\"\nfunc TestOne(){var value=Counter+dep.Value(); unsafe {*(536871168 as raw *u32)=value}}\nfunc TestTwo(){unsafe {*(536871168 as raw *u32)=Counter+1}}\n");
        p.put(
            "dep/dep.ond",
            "package dep\nvar Seed:u32=7\nfunc Value()->u32{return Seed}\n",
        );
        p.ok(&["compile", "../app"]);
        let manifest: ond_protocol::CompilationManifest =
            serde_json::from_slice(&fs::read(p.0.join("app/meta/build.ondbuild")).unwrap())
                .unwrap();
        assert!(
            serde_json::to_value(&manifest)
                .unwrap()
                .get("tests")
                .is_none()
        );
        assert_eq!(manifest.program.initializers.len(), 2);
        p.ok(&["link", "../app/meta/build.ondbuild", "--project", "../app"]);
        let bytes = fs::read(p.0.join("app/out/game.bin")).unwrap();
        let prefix = if startup == "self" { 172 } else { 0 };
        let wire = Executable::read(&bytes[prefix..]).unwrap();
        let text = wire
            .sections
            .iter()
            .find(|s| s.kind == SectionKind::Text)
            .unwrap();
        let debug: ond_protocol::debug::DebugInfo =
            serde_json::from_slice(&fs::read(p.0.join("app/out/game.onddebug")).unwrap()).unwrap();
        assert_eq!(debug.build_id, hash(&bytes));
        assert!(!p.0.join("app/out/game.ondtest").exists());
        for function in debug.functions {
            assert!(
                function.address >= text.memory_address
                    && function.address + function.size <= text.memory_address + text.memory_size
            );
            for row in function.unwind {
                assert!(
                    row.address >= text.memory_address
                        && row.address < text.memory_address + text.memory_size
                );
            }
        }
        for range in debug.ranges {
            assert!(
                range.start >= text.memory_address
                    && range.end <= text.memory_address + text.memory_size
            );
        }
        for s in &wire.sections {
            if startup == "ram" && !s.data.is_empty() {
                assert_eq!(s.memory_address, 0x10000000 + s.file_offset);
            }
            if startup != "ram" && matches!(s.kind, SectionKind::Text | SectionKind::Rodata) {
                assert_eq!(
                    s.memory_address,
                    (if startup == "self" {
                        prefix as u32
                    } else {
                        4096
                    }) + s.file_offset
                );
            }
        }
        let stdout = p.ok(&[
            "link",
            "../app/meta/build.ondbuild",
            "--project",
            "../app",
            "-o",
            "-",
        ]);
        assert_eq!(stdout.stdout, bytes);
    }
}
#[test]
fn cli_01_compile_only_and_library_requires_an_application_entry() {
    let p = Project::new();
    p.put("ond.toml", "[project]\nname='app'\n");
    p.ok(&["compile", "../app"]);
    assert_eq!(
        p.run(&["link", "--project", "../app"]).status.code(),
        Some(1)
    );
    p.put("ond.toml", SETTINGS);
    fs::remove_file(p.0.join("app/main.ond")).unwrap();
    p.put("lib.ond", "package app\nvar Value:u32=3\n");
    p.put(
        "lib_test.ond",
        "package app\nfunc TestValue()->u32{return Value}\n",
    );
    assert_eq!(p.run(&["compile", "../app"]).status.code(), Some(1));
}
#[test]
fn cli_01_failures_preserve_binary_and_debug_sidecar() {
    let p = Project::new();
    p.put("main_test.ond", "package main\nfunc TestOne(){}\n");
    p.ok(&["compile", "../app"]);
    p.ok(&["link", "--project", "../app"]);
    let paths = ["app/out/game.bin", "app/out/game.onddebug"];
    let previous = paths.map(|path| fs::read(p.0.join(path)).unwrap());
    assert_eq!(
        p.run(&[
            "link",
            "--project",
            "../app",
            "-o",
            "../app/out/game.onddebug"
        ])
        .status
        .code(),
        Some(1)
    );
    p.put("ond.toml", &SETTINGS.replace("size=65536", "size=256"));
    assert_eq!(
        p.run(&["link", "--project", "../app"]).status.code(),
        Some(1)
    );
    for (path, bytes) in paths.iter().zip(&previous) {
        assert_eq!(fs::read(p.0.join(path)).unwrap(), *bytes);
    }
}
#[cfg(windows)]
#[test]
fn cli_01_publish_io_failure_restores_already_replaced_binary() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = Project::new();
    p.ok(&["compile", "../app"]);
    p.ok(&["link", "--project", "../app"]);
    let binary = p.0.join("app/out/game.bin");
    let debug = p.0.join("app/out/game.onddebug");
    let before_binary = fs::read(&binary).unwrap();
    let before_debug = fs::read(&debug).unwrap();
    p.put("main.ond", "package main\nfunc main(){var _=42}\n");
    p.ok(&["compile", "../app"]);
    // Allow snapshot reads but deny rename/delete of the sidecar during publication.
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&debug)
        .unwrap();
    let result = p.run(&["link", "--project", "../app"]);
    assert_eq!(result.status.code(), Some(1));
    drop(lock);
    assert_eq!(fs::read(&binary).unwrap(), before_binary);
    assert_eq!(fs::read(&debug).unwrap(), before_debug);
}
