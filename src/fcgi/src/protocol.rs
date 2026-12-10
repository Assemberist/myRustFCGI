use crate::records::{
    Record,
    RecordType,
    Request,
    ApplicationRole
};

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
    pub fn get_keep_conn(&self) -> bool { self.keep_conn }

    pub fn is_finished(&self) -> bool { self.phase == Phase::Finished || self.is_aborted() }
    pub fn is_aborted(&self) -> bool { self.phase == Phase::Abort }

    pub fn update(&mut self, rec: Record) {
        // Immediatelly process Abort
        if rec.header.get_type() == RecordType::AbortRequest {
            self.phase = self.handle_abort(rec);
            return;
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
                    self.id = rec.header.get_request_id();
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






/*fn read_requests<P: Client>(socket: &mut P) {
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

            RecordType::AbortRequest => {
                ()
            }

            RecordType::BeginRequest => {
                if let Some(BeginRecordBody(role, keep_conn)) = parse_begin_data(&record) {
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
*/