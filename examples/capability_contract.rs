//! Print the published known-identifier contract.
//!
//! `cargo run --example capability_contract` prints it to stdout.
//! `cargo run --example capability_contract -- --write` regenerates
//! `data/capability/v1.json` and the consumer fixture templates.

use lib_conxian_core::capability::{
    consumer_declaration_template, known_identifier_contract_json, CAPABILITY_CONSUMER_REPOSITORIES,
};

fn main() {
    let write = std::env::args().skip(1).any(|arg| arg == "--write");
    let contract = known_identifier_contract_json();
    if !write {
        print!("{contract}");
        return;
    }
    std::fs::create_dir_all("data/capability").expect("create data/capability");
    std::fs::write("data/capability/v1.json", &contract).expect("write contract artifact");
    std::fs::create_dir_all("fixtures/capability/consumers").expect("create consumer fixtures");
    for repository in CAPABILITY_CONSUMER_REPOSITORIES {
        let name = repository
            .rsplit('/')
            .next()
            .expect("repository has a name");
        let mut json = serde_json::to_string_pretty(&consumer_declaration_template(repository))
            .expect("consumer template is serializable");
        json.push('\n');
        std::fs::write(format!("fixtures/capability/consumers/{name}.json"), json)
            .expect("write consumer fixture");
    }
}
