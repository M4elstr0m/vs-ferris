use std::fmt::Write;
use std::fs;
use std::path::Path;

use vsferris_translate::{DESCRIBED_MODULE, Interface, export_member};

use crate::{build, game};

/// The module's side of the host, with nothing behind it.
fn stand_in(exports: &[String], namespace: &str) -> String {
    let mut source = format!(
        "using System;\nnamespace {namespace};\n\n\
         internal sealed partial class GuestModule\n{{\n    \
         private byte[] memory = new byte[1];\n    \
         internal byte[] Memory => memory;\n    \
         internal struct Checkpoint {{ }}\n    \
         internal Checkpoint Save() => default;\n    \
         internal void Restore(Checkpoint checkpoint) {{ }}\n    \
         private void Initialize() {{ }}\n    \
         internal void export_vsf_init() {{ }}\n    \
         internal int export_vsf_slots() => 0;\n    \
         internal int export_vsf_mark() => 0;\n    \
         internal void export_vsf_recover(int mark) {{ }}\n    \
         internal void export_vsf_release_closure(int id) {{ }}\n    \
         internal void export_vsf_release_instance(int id) {{ }}\n    \
         internal void export_vsf_closure(int id, int slots) {{ }}\n    \
         internal int export_vsf_alloc(int size, int align) => 0;\n    \
         internal void export_vsf_free(int pointer, int size, int align) {{ }}\n"
    );
    for (index, name) in exports.iter().enumerate() {
        let member = export_member(index, name);
        if name.starts_with("n|") {
            let _ = writeln!(source, "    internal int {member}(int slots) => 0;");
        } else if name.starts_with("o|") {
            let _ = writeln!(
                source,
                "    internal void {member}(int instance, int slots) {{ }}"
            );
        }
    }
    source.push_str("}\n");
    source
}

#[test]
#[ignore = "needs a Vintage Story install and several minutes"]
fn every_binding_compiles() {
    let generated = Path::new(vsferris::GENERATED_DIR);
    let read = |file: &str| -> Vec<String> {
        fs::read_to_string(generated.join(file))
            .expect("the generator writes this file")
            .split('\n')
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let interface = Interface {
        imports: read("imports.txt")
            .into_iter()
            .map(|spec| (DESCRIBED_MODULE.to_owned(), spec))
            .collect(),
        signatures: Vec::new(),
        exports: read("exports.txt"),
    };
    let namespace = "VsFerris.everything";
    let glue = super::generate(&interface, namespace).expect("glue for every binding");

    let work = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/every-binding");
    build::write_project(
        &work,
        "everything",
        vec![
            ("GuestModule.g.cs", stand_in(&interface.exports, namespace)),
            ("Glue.g.cs", glue),
        ],
    )
    .expect("the sources are written");
    build::compile_csharp(&work, "everything", &game::install_dir().expect("the game"))
        .expect("every binding compiles");
}
