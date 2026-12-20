
#[repr(u8)]
#[derive(PartialEq)]
pub enum ApplicationRole {
    Responder,
    Authenticator,
    Filter,
    UnknownRole
}

pub enum ProtocolStatus {
    FcgiRequestComplete,
    FcgiCantMpxConn,
    FcgiOverloaded,
    FcgiUnknownRole
}

#[repr(u8)]
#[derive(Debug, PartialEq)]
pub enum RecordType {
    BeginRequest    = 1,
    AbortRequest    = 2,
    EndRequest      = 3,
    Params          = 4,
    Stdin           = 5,
    Stdout          = 6,
    Stderr          = 7,
    Data            = 8,
    GetValues       = 9,
    GetValuesResult = 10,
    UnknownType     = 11
}

pub struct Header {
    pub data: [u8; 8]
}

impl Header {
	/// Creates `Vec<u8>` which contains only FCGI header (8 byte).
    pub fn create(  // version:        u8,
                    req_type:       RecordType,
                    req_id:         u16,
                    content_len:    u16,
                    padding_len:   u8)
                        -> Self
    {
		let req_id_bytes = req_id.to_be_bytes();
		let content_len_bytes = content_len.to_be_bytes();

        Header {
            data:
                [
                    1,
                    req_type as u8,
                    req_id_bytes[0],
                    req_id_bytes[1],
                    content_len_bytes[0],
                    content_len_bytes[1],
                    padding_len,
                    0
                ]
        }
    }

    pub fn get_protocol_version(&self) -> u8    { self.data[0] }
    pub fn get_type(&self) -> RecordType {
        match self.data[1] {
            1 =>  RecordType::BeginRequest,
            2 =>  RecordType::AbortRequest,
            3 =>  RecordType::EndRequest,
            4 =>  RecordType::Params,
            5 =>  RecordType::Stdin,
            6 =>  RecordType::Stdout,
            7 =>  RecordType::Stderr,
            8 =>  RecordType::Data,
            9 =>  RecordType::GetValues,
            10 => RecordType::GetValuesResult,
            _ =>  RecordType::UnknownType
        }
    }
    pub fn get_id(&self) -> u16         { u16::from_be_bytes([self.data[2], self.data[3]]) }
    pub fn get_content_length(&self) -> u16     { u16::from_be_bytes([self.data[4], self.data[5]]) }
    pub fn get_padding_length(&self) -> u8      { self.data[6] }

	pub fn set_type(&mut self, header_type: RecordType) { self.data[1] = header_type as u8; }
    pub fn set_request_id(&mut self, id: u16) {
		let bytes = id.to_be_bytes();
		self.data[2] = bytes[0];
		self.data[3] = bytes[1];
	}
    pub fn set_content_length(&mut self, length: u16) {
		let bytes = length.to_be_bytes();
		self.data[4] = bytes[0];
		self.data[5] = bytes[1];
	}
    pub fn set_padding_length(&mut self, pad: u8) { self.data[6] = pad; }
}
pub struct Record {
    pub header: Header,
    pub data: Vec<u8>
}

impl Record {
    //pub fn concat(&mut self) -> Vec<u8> { }

    pub fn void() -> Self {
        Record {
            header: Header { data: [0; 8] },
            data: Vec::new()
        }
    }
}


pub struct KeyValueList(pub Vec<u8>);

impl KeyValueList {
    pub fn iter(&self) -> KeyValueIter<'_> {
        KeyValueIter {
            pos: 0,
            data: &self.0,
        }
    }
}

pub struct KeyValueIter<'a> {
    pos: usize,
    data: &'a [u8],
}

impl<'a> Iterator for KeyValueIter<'a> {
    type Item = (&'a [u8], &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos < self.data.len() {
            let key_len = self.data[self.pos] as usize;
            let val_len = self.data[self.pos + 1] as usize;
            self.pos = self.pos + 2;

            let key = &self.data[self.pos..self.pos + key_len];
            self.pos = self.pos + key_len;

            let value = &self.data[self.pos..self.pos + val_len];
            self.pos = self.pos + val_len;

            Some((key, value))
        }
        else { None }
    }
}

pub struct Request {
    pub id: u16,
    pub role: ApplicationRole,
    pub keep_conn: bool,
    pub parameters: Vec<Vec<u8>>,
    pub stdin: Vec<Vec<u8>>,
    pub data: Vec<Vec<u8>>,
}