//! The entries against a stand-in host: what they ask SolidCraft to do, and what they refuse.

use ecad_solidcraft_plugin::{Error, Host, execute};
use serde_json::{Value, json};

use crate::common::{example_text, plate_device, with_devices};

/// Answers the commands the plugin uses, keeping what it would keep in the design.
#[derive(Default)]
struct Stand {
    calls: Vec<(String, Value)>,
    next: i64,
    stored: Option<Value>,
}

impl Host for Stand {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Error> {
        self.calls.push((command.into(), args.clone()));
        Ok(match command {
            "component.create" => {
                self.next += 2;
                json!({"component": self.next, "occurrence": self.next + 1})
            }
            "storage.get" => json!({"document": self.stored}),
            "storage.set" => {
                self.stored = Some(args["document"].clone());
                json!({})
            }
            _ => json!({}),
        })
    }
    fn read_file(&mut self, _grant: &str, _path: &str) -> Result<Vec<u8>, Error> {
        Ok(example_text().into_bytes())
    }
    fn write_file(&mut self, _grant: &str, _path: &str, _data: &[u8]) -> Result<(), Error> {
        Ok(())
    }
    fn progress(&mut self, _fraction: f32, _message: &str) {}
    fn cancelled(&mut self) -> bool {
        false
    }
}

#[test]
fn import_names_every_device_by_tag_and_carries_its_ecad_id() {
    let mut h = Stand::default();
    let reply: Value = serde_json::from_str(&execute(&mut h, "import", &json!({"exchange": example_text()}).to_string()).unwrap()).unwrap();
    assert_eq!(reply["devices"], 3);
    let ids: Vec<&str> =
        h.calls.iter().filter(|(c, _)| c == "component.metadata.set").filter_map(|(_, a)| a["properties"]["ecad.device"].as_str()).collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.contains(&"cmp-00000000000000000000000000000051"));
    let names: Vec<&str> = h.calls.iter().filter(|(c, _)| c == "component.create").filter_map(|(_, a)| a["name"].as_str()).collect();
    assert!(names.contains(&"-K01") && names.contains(&"-S01") && names.contains(&"-F01"));
    assert_eq!(h.stored.as_ref().unwrap()["panel"]["fingerprint"].as_str().unwrap().len(), 64);
}

#[test]
fn import_from_the_approved_folder_and_a_second_import_is_refused() {
    let mut h = Stand::default();
    execute(&mut h, "import", &json!({"file": "+CP1.panel.json"}).to_string()).unwrap();
    let again = execute(&mut h, "import", &json!({"file": "+CP1.panel.json"}).to_string());
    assert!(matches!(again, Err(Error::Unsupported(s)) if s.contains("+CP1")));
}

#[test]
fn import_refuses_a_panel_too_large_for_one_run_before_making_anything() {
    let devices = (0..1500).map(|n| plate_device(n, [100.0, 100.0], Some([10.0, 10.0, 10.0]), 0, false)).collect();
    let mut h = Stand::default();
    let r = execute(&mut h, "import", &json!({"exchange": with_devices(devices)}).to_string());
    assert!(matches!(r, Err(Error::Unsupported(s)) if s.contains("commands")));
    assert!(h.calls.iter().all(|(c, _)| c != "component.create"));
}

#[test]
fn drawing_needs_an_imported_panel_and_import_needs_one_source() {
    let mut h = Stand::default();
    assert!(matches!(execute(&mut h, "drawing", "{}"), Err(Error::Unsupported(_))));
    assert!(matches!(execute(&mut h, "import", "{}"), Err(Error::Invalid { .. })));
    assert!(matches!(execute(&mut h, "nothing", "{}"), Err(Error::Invalid { .. })));
}
