pub static MAX_CONN: OnceLock<usize> = OnceLock::new();
pub static MAX_REQ: OnceLock<usize> = OnceLock::new();
pub static MPX_REQ: OnceLock<bool> = OnceLock::new();

pub static RESPONDER_HANDLER: OnceLock<fn(Request) -> Record> = OnceLock::new();
pub static AUTHENTICATOR_HANDLER: OnceLock<fn(Request) -> Record> = OnceLock::new();
pub static FILTER_HANDLER: OnceLock<fn(Request) -> Record> = OnceLock::new();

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

use std::{sync::OnceLock};

mod client;
use client::Client;

mod listener;
use listener::Listener;

mod records;
use records::{Header, Record, Request};
use records::KeyValueList;

use crate::records::RecordType;

#[repr(u8)]
pub enum ApplicationRole {
    Responder,
    Authenticator,
    Filter,
    UnknownRole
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
                Ok(mut socket) =>
                    loop {
                        /* Under developement
                        if let Some(true) = MPX_REQ.get() {
                            read_requests_mpx(&mut socket);
                        }
                        else {
                        */
                            read_requests(&mut socket);
                        //}
                    },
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
    while let Ok(record) = socket.read_fcgi_record() {
        match record.header.get_type() {
            RecordType::GetValues => {
                let reply = handle_get_values(record);
                auto_reply(socket, reply);
                return;
            },
            
            RecordType::UnknownType => {
                let reply = handle_unknown_request(record);
                auto_reply(socket, reply);
                return;
            }

            RecordType::BeginRequest => {
                if let Some(BeginRecordBody(role, keep_conn)) = parse_begin_record_data(&record) {
                    match role {
                        ApplicationRole::Responder => {
                            if let Some(req) = read_input_as_responder(socket, record){
                                RESPONDER_HANDLER.get().unwrap()(req);
                            }
                        },

                        ApplicationRole::Authenticator => (),

                        ApplicationRole::Filter => (),

                        ApplicationRole::UnknownRole => ()
                    };
                }
                else { return }
            }

            _ => continue
        };
    }
    //let mut req ;
}

struct BeginRecordBody(ApplicationRole, bool);

fn parse_begin_record_data(record: &Record) -> Option<BeginRecordBody> {
    if record.data.len() != 8 { return None; }

    // 0-1 bytes - role
    let role =
        match u16::from_be_bytes([record.data[0], record.data[1]]) {
            1 => ApplicationRole::Responder,
            2 => ApplicationRole::Authenticator,
            3 => ApplicationRole::Filter,
            _ => ApplicationRole::UnknownRole
        };
    
    // 2 byte - flags
    let conn_flag = record.data[3] & 1 > 0;

    Some(BeginRecordBody(role, conn_flag))
}

fn read_input_as_responder<P: Client>(socket: &mut P, rec: Record) -> Option<Request> {
    let params = 
        loop {
            match socket.wait_record(RecordType::Params) {
                Some(val) => {
                    if val.header.get_request_id() != rec.header.get_request_id() { continue; }
                    else { break val; }
                },
                None => return None
            }
        };

    let mut stdin: Vec<Vec<u8>> = vec![];

    loop {
        match socket.wait_record(RecordType::Stdin) {
            Some(val) => {
                if val.header.get_request_id() != rec.header.get_request_id() { continue; }
                if val.data.len() > 0 { stdin.push(val.data); }
                else { break; }
            },
            None => return None
        };
    }

    Some(Request {
        id: rec.header.get_request_id(),
        role: ApplicationRole::Responder,
        parameters: KeyValueList(params.data),
        stdin: stdin,
        data: vec![]
    })
}



fn handle_get_values(rec: Record) -> Record {
    let mut reply = vec![];

    let list = KeyValueList(rec.data);

    // Just because i'm not sure that key-value will be needed anywhere again
    let add_key_value = |dest: &mut Vec<u8>, src: &[u8], value: usize| {
        let value = value.to_string();
        dest.push(src.len() as u8);
        dest.push(value.len() as u8);
        dest.extend_from_slice(src);
        dest.extend_from_slice(value.as_bytes());
    };

    for (var, _) in list.iter() {
        match var {
            b"FCGI_MAX_CONNS" => { add_key_value(&mut reply, var, *MAX_CONN.get().unwrap()) }
            b"FCGI_MAX_REQS" =>  { add_key_value(&mut reply, var, *MAX_CONN.get().unwrap()) }
            b"FCGI_MPXS_CONNS" =>  {
                add_key_value(&mut reply,
                              var,
                              if *MPX_REQ.get().unwrap() == false { 0 }
                              else { 1 }
                )
            },

            _ => ()
        }
    }

    let header = Header::create(RecordType::GetValuesResult,
                                        rec.header.get_request_id(),
                                        reply.len() as u16,
                                        0);

    Record {
        header: header,
        data: reply
    }
}

fn handle_unknown_request(rec: Record) -> Record {
    let header = Header::create(RecordType::UnknownType,
                                        rec.header.get_request_id(),
                                        8,
                                        0);

    let mut reply = [0; 8];
    reply[0] = rec.data[1];

    Record {
        header: header,
        data: Vec::from(reply)
    }
}

fn auto_reply<P: Client>(socket: &mut P, rec: Record) {
    let _ = socket.write(&rec.header.data[..]);
    let _ = socket.write(&rec.data[..]);
}

/*fn read_requests_mpx<P: Client>(socket: &mut P){
    let mut requests: HashMap<u16, Request> = HashMap::new();

    loop {
        match socket.read_fcgi_record() {
            Ok(record) => (),
            // Add logging
            Err(_err) => (),
        }
    }
}*/