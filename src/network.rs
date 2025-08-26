use crate::message::Message;
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashSet;
use std::error::Error;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use tokio::net::UdpSocket as TokioUdpSocket;
const MULTICAST_ADDR: &str = "224.0.0.100";
const BASE_MULTICAST_PORT: u16 = 8080;

#[cfg(test)]
use std::sync::atomic::{AtomicU16, Ordering};

#[cfg(test)]
static TEST_PORT_COUNTER: AtomicU16 = AtomicU16::new(0);

#[derive(Clone)]
pub struct MulticastSender {
    socket: Arc<TokioUdpSocket>,
    _port: u16,
}

impl MulticastSender {
    pub async fn new() -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::new_with_port(BASE_MULTICAST_PORT).await
    }

    pub async fn new_with_port(port: u16) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let socket = TokioUdpSocket::bind("0.0.0.0:0").await?;
        Ok(Self {
            socket: Arc::new(socket),
            _port: port,
        })
    }

    pub async fn send_message(
        &self,
        message: &Message,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let json = message.to_json()?;
        let addr = format!("{}:{}", MULTICAST_ADDR, self._port);
        self.socket.send_to(json.as_bytes(), &addr).await?;
        Ok(())
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub async fn send_message_to_port(
        &self,
        message: &Message,
        target_port: u16,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let json = message.to_json()?;
        let addr = format!("{}:{}", MULTICAST_ADDR, target_port);
        self.socket.send_to(json.as_bytes(), &addr).await?;
        Ok(())
    }

    pub async fn send_burst(
        &self,
        message: &Message,
        count: usize,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        for _ in 0..count {
            self.send_message(message).await?;
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }
        Ok(())
    }
}

pub struct MulticastReceiver {
    socket: TokioUdpSocket,
    seen_messages: Arc<Mutex<HashSet<String>>>,
    _port: u16,
}

impl MulticastReceiver {
    pub async fn new() -> Result<Self, Box<dyn Error + Send + Sync>> {
        Self::new_with_port(BASE_MULTICAST_PORT).await
    }

    pub async fn new_with_port(port: u16) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_reuse_address(true)?;

        // Set SO_REUSEPORT for macOS/Linux compatibility
        #[cfg(any(target_os = "macos", target_os = "linux", target_os = "freebsd"))]
        {
            use std::os::unix::io::AsRawFd;
            let fd = socket.as_raw_fd();
            unsafe {
                let optval: libc::c_int = 1;
                let ret = libc::setsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    libc::SO_REUSEPORT,
                    &optval as *const _ as *const libc::c_void,
                    std::mem::size_of_val(&optval) as libc::socklen_t,
                );
                if ret != 0 {
                    return Err(std::io::Error::last_os_error().into());
                }
            }
        }

        let addr: std::net::SocketAddr = format!("0.0.0.0:{}", port).parse()?;
        socket.bind(&addr.into())?;

        let std_socket: std::net::UdpSocket = socket.into();
        std_socket
            .join_multicast_v4(&MULTICAST_ADDR.parse::<Ipv4Addr>()?, &Ipv4Addr::UNSPECIFIED)?;
        std_socket.set_nonblocking(true)?;

        let tokio_socket = TokioUdpSocket::from_std(std_socket)?;

        Ok(Self {
            socket: tokio_socket,
            seen_messages: Arc::new(Mutex::new(HashSet::new())),
            _port: port,
        })
    }

    pub async fn receive_message(
        &mut self,
    ) -> Result<Option<Message>, Box<dyn Error + Send + Sync>> {
        let mut buf = [0; 1024];

        match self.socket.recv(&mut buf).await {
            Ok(len) => {
                let json = std::str::from_utf8(&buf[..len])?;
                let message = Message::from_json(json)?;

                let mut seen = self.seen_messages.lock().unwrap();
                if seen.contains(&message.id) {
                    return Ok(None); // Duplicate message
                }
                seen.insert(message.id.clone());
                Ok(Some(message))
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(Box::new(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn test_multicast_sender_creation() {
        let sender = MulticastSender::new().await;
        assert!(sender.is_ok());
    }

    #[tokio::test]
    async fn test_multicast_receiver_creation() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let receiver = MulticastReceiver::new_with_port(port).await;
        assert!(receiver.is_ok());
    }

    #[tokio::test]
    async fn test_send_and_receive_message() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let sender = MulticastSender::new_with_port(port).await.unwrap();
        let mut receiver = MulticastReceiver::new_with_port(port).await.unwrap();

        let message = Message::new("test-sender".to_string(), "Hello, multicast!".to_string());

        // Send message
        sender.send_message(&message).await.unwrap();

        // Wait a bit and try to receive
        tokio::time::sleep(Duration::from_millis(100)).await;

        let received = receiver.receive_message().await.unwrap();
        assert!(received.is_some());

        let received_msg = received.unwrap();
        assert_eq!(received_msg.content, "Hello, multicast!");
        assert_eq!(received_msg.sender, "test-sender");
    }

    #[tokio::test]
    async fn test_duplicate_detection() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let sender = MulticastSender::new_with_port(port).await.unwrap();
        let mut receiver = MulticastReceiver::new_with_port(port).await.unwrap();

        let message = Message::new("test-sender".to_string(), "Duplicate test".to_string());

        // Send same message twice
        sender.send_message(&message).await.unwrap();
        sender.send_message(&message).await.unwrap();

        tokio::time::sleep(Duration::from_millis(100)).await;

        // Should receive only first message
        let first = receiver.receive_message().await.unwrap();
        assert!(first.is_some());

        let second = receiver.receive_message().await.unwrap();
        assert!(second.is_none()); // Should be None due to duplicate detection
    }

    #[tokio::test]
    async fn test_burst_sending() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let sender = MulticastSender::new_with_port(port).await.unwrap();
        let mut receiver = MulticastReceiver::new_with_port(port).await.unwrap();

        let message = Message::new("test-sender".to_string(), "Burst test".to_string());

        // Send burst of 3 messages
        sender.send_burst(&message, 3).await.unwrap();

        tokio::time::sleep(Duration::from_millis(100)).await;

        // Should receive only one due to duplicate detection
        let received = receiver.receive_message().await.unwrap();
        assert!(received.is_some());
        assert_eq!(received.unwrap().content, "Burst test");

        // Second attempt should return None due to duplicate detection
        let second = receiver.receive_message().await.unwrap();
        assert!(second.is_none());
    }

    #[tokio::test]
    async fn test_multiline_message_transmission() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let sender = MulticastSender::new_with_port(port).await.unwrap();
        let mut receiver = MulticastReceiver::new_with_port(port).await.unwrap();

        let multiline_content = "Line 1\nLine 2 with special chars: !@#$%\nLine 3: 日本語\n";
        let message = Message::new("test-sender".to_string(), multiline_content.to_string());

        // Send multiline message
        sender.send_message(&message).await.unwrap();

        tokio::time::sleep(Duration::from_millis(100)).await;

        let received = receiver.receive_message().await.unwrap();
        assert!(received.is_some());

        let received_msg = received.unwrap();
        assert_eq!(received_msg.content, multiline_content);
        assert!(received_msg.content.contains('\n'));
        assert!(received_msg.content.contains("日本語"));
    }

    #[tokio::test]
    async fn test_japanese_message_transmission() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let sender = MulticastSender::new_with_port(port).await.unwrap();
        let mut receiver = MulticastReceiver::new_with_port(port).await.unwrap();

        let japanese_content = "こんにちは世界！\nテストメッセージです。\n絵文字も含みます: 🌸🗾";
        let japanese_sender = "テストユーザー";
        let message = Message::new(japanese_sender.to_string(), japanese_content.to_string());

        sender.send_message(&message).await.unwrap();

        tokio::time::sleep(Duration::from_millis(100)).await;

        let received = receiver.receive_message().await.unwrap();
        assert!(received.is_some());

        let received_msg = received.unwrap();
        assert_eq!(received_msg.content, japanese_content);
        assert_eq!(received_msg.sender, japanese_sender);
    }

    #[tokio::test]
    async fn test_large_message_transmission() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let sender = MulticastSender::new_with_port(port).await.unwrap();
        let mut receiver = MulticastReceiver::new_with_port(port).await.unwrap();

        // Create a large message (but within UDP limits)
        let large_content = "A".repeat(500) + "\n" + &"B".repeat(300);
        let message = Message::new("test-sender".to_string(), large_content.clone());

        sender.send_message(&message).await.unwrap();

        tokio::time::sleep(Duration::from_millis(100)).await;

        let received = receiver.receive_message().await.unwrap();
        assert!(received.is_some());

        let received_msg = received.unwrap();
        assert_eq!(received_msg.content, large_content);
        assert_eq!(received_msg.content.len(), 801); // 500 + 1 + 300
    }

    #[tokio::test]
    async fn test_message_timestamp_preservation() {
        let port = BASE_MULTICAST_PORT + TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let sender = MulticastSender::new_with_port(port).await.unwrap();
        let mut receiver = MulticastReceiver::new_with_port(port).await.unwrap();

        let message = Message::new("test-sender".to_string(), "Timestamp test".to_string());
        let original_timestamp = message.timestamp;

        sender.send_message(&message).await.unwrap();

        tokio::time::sleep(Duration::from_millis(100)).await;

        let received = receiver.receive_message().await.unwrap();
        assert!(received.is_some());

        let received_msg = received.unwrap();
        assert_eq!(received_msg.timestamp, original_timestamp);

        // Test local timestamp conversion
        let local_time = received_msg.local_timestamp();
        assert_eq!(local_time.timestamp(), original_timestamp.timestamp());
    }
}
