pub static MAX_CONN: OnceLock<usize> = OnceLock::new();
pub static MAX_REQ: OnceLock<usize> = OnceLock::new();
pub static MPX_REQ: OnceLock<bool> = OnceLock::new();

pub static RESPONDER_HANDLER: OnceLock<fn(&mut dyn Connection, Request) -> bool> = OnceLock::new();
pub static AUTHENTICATOR_HANDLER: OnceLock<fn(&mut dyn Connection, Request) -> bool> = OnceLock::new();
pub static FILTER_HANDLER: OnceLock<fn(&mut dyn Connection, Request) -> bool> = OnceLock::new();

use std::sync::OnceLock;
use std::io::{Error, ErrorKind};

mod transport;
use transport::{Listener, Connection};

mod client;
use client::FcgiClient;

mod records;
use records::{Request, ApplicationRole, ProtocolStatus};

mod protocol;
use protocol::{RequestConsumer, SystemRequest};

use crate::records::RecordType;


pub fn run<P: Connection, L: Listener<P>> (listener: L) {
    let _ = MAX_CONN                .set(1);
    let _ = MAX_REQ                 .set(1);
    let _ = MPX_REQ                 .set(false);
    let _ = RESPONDER_HANDLER       .set(default_responder);
    let _ = AUTHENTICATOR_HANDLER   .set(default_authenticator);
    let _ = FILTER_HANDLER          .set(default_filter);

    // Add env parser
    let allowed_addrs = listener.get_allowed_addrs();

    // Write warnings for stupid configuration

    // Choose mode on base of settings
    match (MAX_CONN.get(), MPX_REQ.get()) {
        (Some(1), Some(false))  => single_mode(listener, allowed_addrs),
        (Some(1), Some(true))   => single_mode_mpx(listener, allowed_addrs),
        (_, Some(false))        => panic!("FCGI library doesn't support multiple connections. At least yet..."),
        _                       => panic!("FCGI library doesn't support multiple connections with request multiplexion. At least yet...")
    };
}

fn get_handler(req: &Request) -> &fn(&mut dyn Connection, Request) -> bool {
    let handler_place =
        match req.role {
            ApplicationRole::Authenticator  => &AUTHENTICATOR_HANDLER,
            ApplicationRole::Filter         => &FILTER_HANDLER,
            _                               => &RESPONDER_HANDLER            
        };

    handler_place.get().unwrap()
}

///////////////////////////////////////////////////////////////////////////////
//// Single mode                                                             //
///////////////////////////////////////////////////////////////////////////////

fn single_mode<P: Connection, L: Listener<P>> (listener: L, allowed_addrs: Option<std::collections::HashSet<transport::Addr>>) -> Result<(), Error> {
    loop {
        let mut socket = listener.accept_fcgi(&allowed_addrs)?;
        read_requests(&mut socket);
    }
}

fn read_requests(socket: &mut dyn Connection) -> Result<(), Error> {
    loop {
        let req = read_request(socket)?;
        let handler = get_handler(&req);
        let keep_conn = req.keep_conn;
        if !handler(socket, req) { return Ok(()); }
        if !keep_conn { return Ok(()); }
    }
}

fn read_request(socket: &mut dyn Connection) -> Result<Request, Error> {
    let mut sm = RequestConsumer::init();
    while !sm.is_finished() {
        let rec = socket.read_fcgi_record()?; 
        // println!("Received record type {} with {} bytes of data", rec.header.get_type() as u8, rec.data.len());
        if rec.header.get_id() == 0 { SystemRequest::autoreply(socket, rec); }
        else { sm.update(rec); }
    }

    if sm.is_aborted() {
        let err_kind = ErrorKind::Interrupted;
        let err_desc = "Abort request received";
        return Err(Error::new(err_kind, err_desc));
    }

    Ok(sm.complete())
}

///////////////////////////////////////////////////////////////////////////////
//// Single mode with mpx                                                    //
///////////////////////////////////////////////////////////////////////////////

fn single_mode_mpx<P: Connection, L: Listener<P>> (listener: L, allowed_addrs: Option<std::collections::HashSet<transport::Addr>>) -> Result<(), Error>{
    let mut socket = listener.accept_fcgi(&allowed_addrs)?;
    let mut consumers: Vec<RequestConsumer> = Vec::with_capacity(*MAX_REQ.get().unwrap());

    let mut keep_conn = true;

    'read_record: while keep_conn || consumers.len() > 0 {
        let rec = socket.read_fcgi_record()?;

        if rec.header.get_id() == 0 {
            SystemRequest::autoreply(&mut socket, rec);
            continue;
        }

        let mut i = 0;
        while i < consumers.len() {
            let sm = &mut consumers[i];

            if sm.get_id() == rec.header.get_id() {
                sm.update(rec);

                if !sm.is_finished() { continue 'read_record; }

                let sm = consumers.swap_remove(i);
                if sm.is_aborted() { continue 'read_record; }

                let req = sm.complete();
                let handler = get_handler(&req);
                if !handler(&mut socket, req) { keep_conn = false; }

                continue 'read_record;
            }

            i = i + 1;
        }

        if rec.header.get_type() == RecordType::BeginRequest {
            if consumers.len() == consumers.capacity() {
                SystemRequest::request_limit_reached(&mut socket, rec);
            }
            else {
                let mut new_req = RequestConsumer::init();
                new_req.update(rec);
                consumers.push(new_req);
            }
        }
    }

    single_mode_mpx(listener, allowed_addrs)
}

///////////////////////////////////////////////////////////////////////////////
//// Default handlers                                                        //
///////////////////////////////////////////////////////////////////////////////

pub fn default_responder(socket: &mut dyn Connection, req: Request) -> bool {
    let stdout = "Content-type: text/html\r\n\r\n<html><p>sos requested. Fuck you, btw!</htlm>";
    FcgiClient::fcgi_stdout(socket, req.id, stdout.as_bytes());
    FcgiClient::fcgi_stdout(socket, req.id, &[]);
    FcgiClient::fcgi_end_request(socket, req.id, 0, ProtocolStatus::FcgiRequestComplete);

    true
}
pub fn default_authenticator(socket: &mut dyn Connection, req: Request) -> bool {
    FcgiClient::fcgi_end_request(socket, req.id, 0, ProtocolStatus::FcgiRequestComplete);

    true
}
pub fn default_filter(socket: &mut dyn Connection, req: Request) -> bool {
    FcgiClient::fcgi_end_request(socket, req.id, 0, ProtocolStatus::FcgiRequestComplete);

    true
}