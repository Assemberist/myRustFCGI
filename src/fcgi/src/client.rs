use std::result::Result;
use std::io::{Write, Error};

use crate::records::{Header, ProtocolStatus, RecordType};
use crate::transport::Connection;

pub struct FcgiClient {}

impl FcgiClient {
    // id should be hide or processed on other level
    pub fn fcgi_stdout(socket: &mut dyn Connection, id: u16, data: &[u8]) -> Result<(), Error> {
        // Add while if data len > 2^16
        let head = Header::create(RecordType::Stdout,
                                          id,
                                          data.len() as u16,
                                          0);

        socket.write(&head.data[..])?;
        socket.write(data)?;

        Ok(())
    }

    pub fn fcgi_stderr(socket: &mut dyn Connection, id: u16, data: &[u8]) -> Result<(), Error> {
        // Add while if data len > 2^16
        let head = Header::create(RecordType::Stderr,
                                          id,
                                          data.len() as u16,
                                          0);

        socket.write(&head.data[..])?;
        socket.write(data)?;

        Ok(())
    }

    pub fn fcgi_end_request(socket: &mut dyn Connection, id: u16, app_status: u32, proto_status: ProtocolStatus) -> Result<(), Error> {
        let head = Header::create(RecordType::EndRequest,
                                          id,
                                          8,
                                          0);

        let mut data: [u8; 8] = [0; 8];
        let app_status_bytes = u32::to_be_bytes(app_status);

        for i in 0..3 { data[i] = app_status_bytes[i]; }
        data[4] = proto_status as u8;

        socket.write(&head.data[..])?;
        socket.write(&data[..])?;

        Ok(())
    }

}
