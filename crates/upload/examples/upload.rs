//! Puts an event file on the web without the Manager:
//! `cargo run -p op-upload --example upload -- settings.json ID file.asonevent`

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [settings, id, file] = &args[..] else {
        eprintln!("usage: upload SETTINGS.json ID FILE.asonevent");
        std::process::exit(2);
    };
    let read = |path: &str| std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let target = op_upload::Target::parse(&read(settings)).expect("the settings cannot be used");
    if let Err(error) = target.put(&format!("v1/events/{id}"), &read(file)) {
        eprintln!("not uploaded: {error:?}");
        std::process::exit(1);
    }
    println!("uploaded");
}
