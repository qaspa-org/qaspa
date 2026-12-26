use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

const MAX_HEALTH_CONNECTIONS: usize = 32;
const HEALTH_IO_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) fn spawn_health_check_server(health_port: String) {
    tokio::spawn(async move {
        if let Ok(listener) = TcpListener::bind(&health_port).await {
            tracing::info!("Health check server started on {}", health_port);
            serve_health_checks(listener).await;
        }
    });
}

async fn serve_health_checks(listener: TcpListener) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = connections.join_next(), if !connections.is_empty() => {}
            accepted = listener.accept(), if connections.len() < MAX_HEALTH_CONNECTIONS => {
                match accepted {
                    Ok((stream, _)) => { connections.spawn(respond_to_probe(stream)); }
                    Err(_) => sleep(Duration::from_millis(100)).await,
                }
            }
        }
    }
}

async fn respond_to_probe(mut stream: impl AsyncRead + AsyncWrite + Unpin) {
    // One deadline covers both I/O operations. Returning drops the connection.
    let _ = timeout(HEALTH_IO_TIMEOUT, async {
        let mut buffer = [0; 1024];
        if stream.read(&mut buffer).await.is_ok() {
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await;
        }
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;
    use tokio::net::TcpStream;

    #[tokio::test]
    async fn health_probe_receives_existing_response() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(serve_health_checks(listener));
        let response = timeout(HEALTH_IO_TIMEOUT, async {
            let mut stream = TcpStream::connect(address).await.unwrap();
            stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
            let mut response = Vec::new();
            stream.read_to_end(&mut response).await.unwrap();
            response
        })
        .await
        .expect("health probe should finish promptly");
        assert_eq!(response, b"HTTP/1.1 200 OK\r\n\r\n");
        server.abort();
    }

    #[tokio::test]
    async fn health_handler_releases_streams_when_io_stalls() {
        let (_pending_input, reader) = duplex(1);
        let (mut pending_output, writer) = duplex(1);
        pending_output.write_all(b"G").await.unwrap();

        timeout(HEALTH_IO_TIMEOUT * 2, async {
            tokio::join!(respond_to_probe(reader), respond_to_probe(writer));
        })
        .await
        .expect("both read and write should have a deadline");
    }
}
