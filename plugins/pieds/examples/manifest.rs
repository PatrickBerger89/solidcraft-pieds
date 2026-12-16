//! Écrit le plugin.json du plugin : `cargo run --quiet -p pieds --example pieds-manifest`.

fn main() {
    print!("{}", pieds::plugin_json());
}
