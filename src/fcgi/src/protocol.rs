use crate::transport::Connection;
use crate::records::{ApplicationRole, Record, RecordType, Request, Header, KeyValueList};

use crate::{MAX_CONN, MAX_REQ, MPX_REQ};

#[repr(u8)]
#[derive(PartialEq, Clone)]
pub enum Phase {
    Init,
    Params,
    Stdin,
    Data,

    Abort,
    Finished
}

pub struct RequestConsumer {
    phase: Phase,
    role: ApplicationRole,
    keep_conn: bool,
    id: u16,
    params: Vec<Vec<u8>>,
    stdin: Vec<Vec<u8>>,
    data: Vec<Vec<u8>>
}

impl RequestConsumer {
    pub fn init() -> Self {
        RequestConsumer {
            phase: Phase::Init,
            id: 0,
            role: ApplicationRole::UnknownRole,
            keep_conn: false,
            params: vec![],
            stdin: vec![],
            data: vec![]
        }
    }

    pub fn get_id(&self) -> u16 { self.id }

    pub fn is_finished(&self) -> bool { self.phase == Phase::Finished || self.is_aborted() }
    pub fn is_aborted(&self) -> bool { self.phase == Phase::Abort }

    pub fn update(&mut self, rec: Record) {
        // Immediatelly process Abort
        if rec.header.get_type() == RecordType::AbortRequest {
            self.phase = self.handle_abort(rec);
            return;
        }

        // Drop records for other requests
        if self.phase != Phase::Init {
            if self.id != rec.header.get_id() {
                return;
            }
        }

        let handler =
                match self.phase {
                    Phase::Init => RequestConsumer::handle_init,
                    Phase::Params => RequestConsumer::handle_params,
                    Phase::Stdin => RequestConsumer::handle_stdin,
                    Phase::Data => RequestConsumer::handle_data,

                    Phase::Abort => return,
                    Phase::Finished => return
                };
    
        self.phase = handler(self, rec);
    }

    fn handle_init(&mut self, rec: Record) -> Phase {
        match rec.header.get_type() {
            RecordType::BeginRequest => {
                if let Some((role, keep_conn)) = parse_begin_data(rec.data){
                    if role == ApplicationRole::UnknownRole {
                        // Add handler
                    }

                    self.keep_conn = keep_conn;
                    self.id = rec.header.get_id();
                    self.role = role;

                    Phase::Params
                }
                else { Phase::Init }
            },

            _ => Phase::Init
        }
    }

    fn handle_params(&mut self, rec: Record) -> Phase { 
        match rec.header.get_type() {
            RecordType::Params => {
                // Stream not ended
                // Store data and continue
                if rec.data.len() > 0 { 
                    self.params.push(rec.data);
                    Phase::Params
                }

                // Stream ended
                // Role is authenticaor
                else if self.role == ApplicationRole::Authenticator { Phase::Finished }

                // Stream ended
                // Some other role
                // Next read Stdin
                else { Phase::Stdin }
            },

            _ => Phase::Params
        }
    }

    fn handle_stdin(&mut self, rec: Record) -> Phase {
        match rec.header.get_type() {
            RecordType::Stdin => {
                // Stream not ended
                // Store data and continue
                if rec.data.len() > 0 { 
                    self.stdin.push(rec.data);
                    Phase::Stdin
                }

                // Stream ended
                // Role is Responder
                else if self.role == ApplicationRole::Responder { Phase::Finished }

                // Role is Filter
                // Next read Data
                else { Phase::Data }
            },

            _ => Phase::Stdin
        }
    }

    fn handle_data(&mut self, rec: Record) -> Phase {
        match rec.header.get_type() {
            RecordType::Data => {
                if rec.data.len() > 0 { 
                    self.data.push(rec.data);
                    Phase::Data
                }
                else { Phase::Finished }
            },

            _ => Phase::Data
        }
    }

    fn handle_abort(&mut self, rec: Record) -> Phase { Phase::Abort }

    pub fn complete(self) -> Request {
        Request {
            id: self.id,
            role: self.role,
            keep_conn: self.keep_conn,
            parameters: self.params,
            stdin: self.stdin,
            data: self.data
        }
    }

    //fn handle_error(&self, _: std::io::Error) {}
}

fn parse_begin_data(data: Vec<u8>) -> Option<(ApplicationRole, bool)> {
    if data.len() != 8 { return None; }

    // 0-1 bytes - role
    let role =
        match u16::from_be_bytes([data[0], data[1]]) {
            1 => ApplicationRole::Responder,
            2 => ApplicationRole::Authenticator,
            3 => ApplicationRole::Filter,
            _ => ApplicationRole::UnknownRole
        };
    
    // 2 byte - flags
    let conn_flag = data[3] & 1 > 0;

    Some((role, conn_flag))
}

pub struct SystemRequest;

impl SystemRequest {
    pub fn autoreply(socket: &mut dyn Connection, rec: Record) {
        match rec.header.get_type() {
            RecordType::GetValues => handle_get_values(socket, rec),
            RecordType::UnknownType => handle_unknown_request(socket, rec),
            // Other requests are not system
            _ => ()
        }
    }

    // record is Begin
    pub fn request_limit_reached(socket: &mut dyn Connection, rec: Record) {
        
    }
}

fn handle_get_values(socket: &mut dyn Connection, rec: Record) {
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
            b"FCGI_MAX_REQS" =>  { add_key_value(&mut reply, var, *MAX_REQ.get().unwrap()) }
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
                                        rec.header.get_id(),
                                        reply.len() as u16,
                                        0);
}

fn handle_unknown_request(socket: &mut dyn Connection, rec: Record) {
    let header = Header::create(RecordType::UnknownType,
                                        rec.header.get_id(),
                                        8,
                                        0);

    let mut reply = [0; 8];
    reply[0] = rec.data[1];
}