//! The few things that differ between the desktop build and the browser
//! (wasm32) build: launch options and where saves are kept.
//!
//! On the desktop, options come from the command line and saves are files.
//! In the browser, options come from the page URL (`?seed=42&ai=hard&spectate`
//! becomes `42 --ai hard --spectate`) and saves live in `localStorage`, keyed
//! by the file name. The browser side is `web/realms.js`.

/// Launch options in command-line form.
#[cfg(not(target_arch = "wasm32"))]
pub fn args() -> Vec<String> {
    std::env::args().skip(1).collect()
}

/// Launch options read from the page URL's query string.
#[cfg(target_arch = "wasm32")]
pub fn args() -> Vec<String> {
    let len = unsafe { web::realms_query() };
    query_to_args(&web::take_output(len))
}

pub fn write_text(path: &str, text: &str) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        web::send_input(path, text);
        if unsafe { web::realms_storage_set() } == 1 {
            Ok(())
        } else {
            Err("browser storage is unavailable or full".into())
        }
    }
}

pub fn read_text(path: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string(path).ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        web::send_input(path, "");
        let len = unsafe { web::realms_storage_get() };
        (len >= 0).then(|| web::take_output(len))
    }
}

/// Where a save made with `write_text(name, ..)` is, for messages.
pub fn describe_save(name: &str) -> String {
    if cfg!(target_arch = "wasm32") {
        "browser storage".into()
    } else {
        name.into()
    }
}

/// Turns a URL query into command-line arguments. `seed=N` is the positional
/// seed, `key=value` is `--key value` (commas split a value into several
/// arguments, as in `look=40,50`), and a bare `key` is the flag `--key`.
/// Options that need a network socket or a file path are dropped; `load` and
/// `replay` read the save kept in browser storage.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn query_to_args(query: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in query.trim_start_matches('?').split('&') {
        let (key, value) = match part.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (part, None),
        };
        match key {
            "" | "host" | "join" => {}
            "seed" => out.extend(value.map(str::to_owned)),
            "load" | "replay" => {
                out.push(format!("--{key}"));
                out.push(crate::SAVE_FILE.to_owned());
            }
            _ => {
                out.push(format!("--{key}"));
                if let Some(v) = value {
                    out.extend(v.split(',').filter(|s| !s.is_empty()).map(str::to_owned));
                }
            }
        }
    }
    out
}

/// Byte-at-a-time bridge to `web/realms.js`. Strings cross as UTF-8: Rust
/// pushes into the JS input buffer, JS answers with a length and Rust pulls
/// the output buffer. Slow per byte but only used at launch and on save.
#[cfg(target_arch = "wasm32")]
mod web {
    extern "C" {
        fn realms_input_clear();
        fn realms_input_push(byte: u32);
        fn realms_output_byte(index: u32) -> u32;
        pub fn realms_query() -> i32;
        pub fn realms_storage_set() -> i32;
        pub fn realms_storage_get() -> i32;
    }

    /// Checked by miniquad's plugin loader against `version` in realms.js.
    #[no_mangle]
    pub extern "C" fn realms_crate_version() -> u32 {
        1
    }

    /// Sends `key`, a NUL, then `value`.
    pub fn send_input(key: &str, value: &str) {
        unsafe {
            realms_input_clear();
            for b in key.bytes().chain([0]).chain(value.bytes()) {
                realms_input_push(b as u32);
            }
        }
    }

    pub fn take_output(len: i32) -> String {
        let bytes: Vec<u8> = (0..len.max(0) as u32)
            .map(|i| unsafe { realms_output_byte(i) } as u8)
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::query_to_args;

    #[test]
    fn query_becomes_command_line() {
        assert_eq!(
            query_to_args("?seed=42&ai=hard&spectate&look=40,50"),
            ["42", "--ai", "hard", "--spectate", "--look", "40", "50"]
        );
        assert_eq!(
            query_to_args("host=7777&join=1.2.3.4:7777&load"),
            ["--load", crate::SAVE_FILE]
        );
        assert!(query_to_args("").is_empty());
    }
}
