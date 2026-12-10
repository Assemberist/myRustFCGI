pub static MAX_CONN: OnceLock<usize> = OnceLock::new();
pub static MAX_REQ: OnceLock<usize> = OnceLock::new();
pub static MPX_REQ: OnceLock<bool> = OnceLock::new();

pub static RESPONDER_HANDLER: OnceLock<fn(Request) -> Record> = OnceLock::new();
pub static AUTHENTICATOR_HANDLER: OnceLock<fn(Request) -> Record> = OnceLock::new();
pub static FILTER_HANDLER: OnceLock<fn(Request) -> Record> = OnceLock::new();

use std::{sync::OnceLock};

mod client;
use client::Client;

mod listener;
use listener::Listener;

mod records;
use records::{Header, Record, Request};

use crate::records::RecordType;

mod protocol;
use protocol::RequestConsumer;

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
                Ok(mut socket) =>
                    loop {
                        /* Under developement
                        if let Some(true) = MPX_REQ.get() {
                            read_requests_mpx(&mut socket);
                        }
                        else {
                        */
                            let mut sm = RequestConsumer::init();
                            while !sm.is_finished() {
                                match socket.read_fcgi_record() {
                                    Ok(rec) => {
                                        println!("Received record type {} with {} bytes of data", rec.header.get_type() as u8, rec.data.len());
                                        if rec.header.get_request_id() == 0 { () /* add handler of system requests */ }
                                        else if rec.header.get_type() != RecordType::BeginRequest &&
                                                rec.header.get_request_id() != sm.get_id()
                                                    { continue; }
                                        else {
                                            sm.update(rec);
                                        }
                                    },

                                    // Add handler later!!!
                                    Err(_) => ()
                                }
                            }


                            if !sm.is_aborted() {
                                let keep_conn = sm.get_keep_conn();

                                let req = sm.complete();
                                let out = RESPONDER_HANDLER.get().unwrap()(req);
                                
                                let stdout = "Content-type: text/html\r\n\r\n<html><p>sos requested. Fuck you, btw!</htlm>";
                                let stdout_header = Header::create(RecordType::Stdout,
                                                                           out.header.get_request_id(),
                                                                           stdout.len() as u16,
                                                                           0);

                                let stdout_null = Header::create(RecordType::Stdout,
                                                                         out.header.get_request_id(),
                                                                         0,
                                                                         0);

                                socket.write(&stdout_header.data[..]);
                                socket.write(stdout.as_bytes());
                                socket.write(&stdout_null.data[..]);
                                socket.write(&out.header.data[..]);
                                socket.write(&out.data[..]);
                                
                                if !keep_conn { break; }
                            }
                        //}
                    },
                // Add handler later!!!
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



pub fn default_responder(req: Request) -> Record {
    // 4 bytes of app status
    // 1 byte protocol status
    Record {
        header: Header::create(RecordType::EndRequest,
                               req.id,
                               8,
                               0),
        data: Vec::from([0; 8])
    }
}
pub fn default_authenticator(req: Request) -> Record {
    Record {
        header: Header::create(RecordType::EndRequest,
                               req.id,
                               8,
                               0),
        data: Vec::from([0; 8])
    }    
}
pub fn default_filter(req: Request) -> Record {
    Record {
        header: Header::create(RecordType::EndRequest,
                               req.id,
                               8,
                               0),
        data: Vec::from([0; 8])
    }    
}