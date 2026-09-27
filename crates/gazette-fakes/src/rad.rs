//! The fake `rad`: `rad self --did` and `rad self --alias` from `RAD_HOME`.

use std::path::Path;

pub fn main(args: &[String]) -> i32 {
    let Some(home) = std::env::var_os("RAD_HOME") else {
        eprintln!("rad: RAD_HOME is not set");
        return 1;
    };
    let file = match args {
        [command, flag] if command == "self" && flag == "--did" => "fake-did",
        [command, flag] if command == "self" && flag == "--alias" => "fake-alias",
        _ => {
            eprintln!("rad: the fake answers only self --did and self --alias");
            return 1;
        }
    };
    match std::fs::read_to_string(Path::new(&home).join(file)) {
        Ok(value) => {
            println!("{}", value.trim());
            0
        }
        Err(_) => {
            eprintln!("rad: no profile in {}", Path::new(&home).display());
            1
        }
    }
}

pub fn write_profile(rad_home: &Path, did: &str, alias: &str) {
    std::fs::create_dir_all(rad_home).expect("RAD_HOME is created");
    std::fs::write(rad_home.join("fake-did"), did).expect("the DID is written");
    std::fs::write(rad_home.join("fake-alias"), alias).expect("the alias is written");
}
