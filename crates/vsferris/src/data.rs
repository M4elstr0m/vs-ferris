use serde::Serialize;
use serde::de::DeserializeOwned;
use vsferris_abi::{Op, Writer};

use crate::host;

pub(crate) fn load<T: DeserializeOwned>(op: Op, name: &str) -> Option<T> {
    let json = host::optional(op, Writer::new().str(name), |reader| reader.read_string())?;
    match serde_json::from_str(&json) {
        Ok(value) => Some(value),
        Err(error) => {
            log::error!("cannot read {name}: {error}");
            None
        }
    }
}

pub(crate) fn store<T: Serialize>(op: Op, name: &str, value: &T) {
    match serde_json::to_string_pretty(value) {
        Ok(json) => host::send(op, Writer::new().str(name).str(&json)),
        Err(error) => log::error!("cannot write {name}: {error}"),
    }
}
