fn main() {
    let mut md = String::from("# Grammar licenses\n\n");
    for l in two_face::acknowledgement::listing().for_syntaxes() {
        l.write_md(&mut md);
    }
    std::fs::write("docs/NOTICE.md", md).unwrap();
    let ss = two_face::syntax::extra_newlines();
    for s in ss.syntaxes() {
        println!("{}: {}", s.name, s.file_extensions.join(", "));
    }
}
