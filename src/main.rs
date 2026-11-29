use std::io::Error; 
use std::net::TcpListener;
//use std::os::unix::net::UnixListener;

fn main() -> Result<(), Error> {
    /*
    fcgi::MAX_CONN.set(1);
    fcgi::MAX_REQ.set(1);
    fcgi::MPX_REQ.set(false);
    fcgi::RESPONDER_HANDLER.set(|_: fcgi::Request| { });
    fcgi::AUTHENTICATOR_HANDLER.set(|_: fcgi::Request| { });
    fcgi::FILTER_HANDLER.set(|_: fcgi::Request| { });
    }*/

    let listener = TcpListener::bind("127.0.0.1:8000")?;
    //let listener = UnixListener::bind("/tmp/fcgi");

    fcgi::run(listener);

    println!("Hello, world!");
    Ok(())
}
