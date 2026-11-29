pub static MAX_CONN: OnceLock<usize> = OnceLock::new();
pub static MAX_REQ: OnceLock<usize> = OnceLock::new();
pub static MPX_REQ: OnceLock<bool> = OnceLock::new();

pub static RESPONDER_HANDLER: OnceLock<fn(Request)> = OnceLock::new();
pub static AUTHENTICATOR_HANDLER: OnceLock<fn(Request)> = OnceLock::new();
pub static FILTER_HANDLER: OnceLock<fn(Request)> = OnceLock::new();

pub fn default_responder(_: Request) {}
pub fn default_authenticator(_: Request) {}
pub fn default_filter(_: Request) {}

use std::{collections::HashMap, sync::OnceLock};

mod client;
use client::Client;

mod listener;
use listener::Listener;

mod records;
use records::{Header, Record};

enum ApplicationRole {
    Responder,
    Authenticator,
    Filter
}

pub struct Request {
    id: u16,
    role: ApplicationRole,
    parameters: Vec<Vec<u8>>,
    stdin: Vec<Vec<u8>>,
    data: Vec<Vec<u8>>,
}

pub fn run<P: Client, L: Listener<P>> (listener: L) {
    let _ = MAX_CONN                .set(1);
    let _ = MAX_REQ                 .set(1);
    let _ = MPX_REQ                 .set(false);
    let _ = RESPONDER_HANDLER       .set(default_responder);
    let _ = AUTHENTICATOR_HANDLER   .set(default_authenticator);
    let _ = FILTER_HANDLER          .set(default_filter);

    // Add env parser
    let allowed_addrs = listener.get_allowed_addrs();

    // single_mode
    if let Some(1) = MAX_CONN.get() {
        loop{
            let conn = listener.accept_fcgi(&allowed_addrs); 
            match conn {
                Ok(mut socket) => loop { read_requests(&mut socket) },
                // Add logging
                Err(_err) => continue
            }
        }
    }

    // multy_mode
    else if let Some(false) = MPX_REQ.get() {
        panic!("FCGI library doesn't support multiple connections. At least yet...");
    }

    // multy_mode_mpx
    else {
        panic!("FCGI library doesn't support multiple connections with request multiplexion. At least yet...");
    }
}

fn read_requests<P: Client>(socket: &mut P) {
    let mut requests: HashMap<u16, Request> = HashMap::new();

    loop {
        match socket.read_fcgi_record() {
            Ok(record) => (),
            // Add logging
            Err(_err) => (),
        }
    }
}



pub fn parse_name_value_pairs(data: Vec<u8>) -> HashMap<String, Vec<u8>> {
    let mut mapa = HashMap::new();

    let mut ptr = 0;
    while ptr < data.len() {
        let key_len = data[ptr] as usize;
        let val_len = data[ptr + 1] as usize;

        ptr = ptr + 2;
        let key = String::from_utf8_lossy(&data[ptr..ptr + key_len]).to_string();

        ptr = ptr + key_len as usize;
        let value = Vec::from(&data[ptr..ptr + val_len]);

        mapa.insert(key, value);
    }

    mapa
}