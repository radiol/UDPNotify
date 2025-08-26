use crate::message::Message;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

// Mock structure for GUI testing without actual GUI components
#[derive(Default)]
pub struct MockUDPNotifyApp {
    pub input: String,
    pub messages: Arc<Mutex<VecDeque<Message>>>,
    pub message_tx: Option<mpsc::UnboundedSender<String>>,
}

impl MockUDPNotifyApp {
    pub fn new() -> Self {
        let messages = Arc::new(Mutex::new(VecDeque::with_capacity(100)));
        let (message_tx, message_rx) = mpsc::unbounded_channel::<String>();
        
        // Keep the receiver alive in a task to prevent channel from closing
        tokio::spawn(async move {
            let mut rx = message_rx;
            while rx.recv().await.is_some() {
                // Just consume messages for testing
            }
        });
        
        Self {
            input: String::new(),
            messages,
            message_tx: Some(message_tx),
        }
    }
    
    pub fn add_message(&self, message: Message) {
        let mut history = self.messages.lock().unwrap();
        if history.len() >= 100 {
            history.pop_back();
        }
        history.push_front(message);
    }
    
    pub fn get_message_count(&self) -> usize {
        self.messages.lock().unwrap().len()
    }
    
    pub fn set_input(&mut self, content: String) {
        self.input = content;
    }
    
    pub fn simulate_send(&mut self) -> Result<String, String> {
        if self.input.trim().is_empty() {
            return Err("Empty message".to_string());
        }
        
        let message_content = self.input.clone();
        self.input.clear();
        
        if let Some(tx) = &self.message_tx {
            match tx.send(message_content.clone()) {
                Ok(_) => Ok(message_content),
                Err(_) => Err("Send failed".to_string()),
            }
        } else {
            Err("No message sender".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_mock_app_creation() {
        let app = MockUDPNotifyApp::new();
        assert_eq!(app.input, "");
        assert_eq!(app.get_message_count(), 0);
        assert!(app.message_tx.is_some());
    }
    
    #[tokio::test]
    async fn test_message_history_management() {
        let app = MockUDPNotifyApp::new();
        assert_eq!(app.get_message_count(), 0);
        
        let message = Message::new("test-user".to_string(), "Hello!".to_string());
        app.add_message(message);
        
        assert_eq!(app.get_message_count(), 1);
    }
    
    #[tokio::test]
    async fn test_message_history_capacity_limit() {
        let app = MockUDPNotifyApp::new();
        
        // Add 105 messages (more than capacity of 100)
        for i in 0..105 {
            let message = Message::new("test-user".to_string(), format!("Message {}", i));
            app.add_message(message);
        }
        
        // Should be limited to 100 messages
        assert_eq!(app.get_message_count(), 100);
    }
    
    #[tokio::test]
    async fn test_multiline_input_handling() {
        let mut app = MockUDPNotifyApp::new();
        
        let multiline_input = "Line 1\nLine 2\nLine 3";
        app.set_input(multiline_input.to_string());
        
        assert_eq!(app.input, multiline_input);
        assert!(app.input.contains('\n'));
        
        // Test sending multiline message
        let sent_message = app.simulate_send().unwrap();
        assert_eq!(sent_message, multiline_input);
        assert_eq!(app.input, ""); // Input should be cleared after send
    }
    
    #[tokio::test]
    async fn test_empty_message_handling() {
        let mut app = MockUDPNotifyApp::new();
        
        // Test completely empty input
        app.set_input("".to_string());
        let result = app.simulate_send();
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Empty message");
        
        // Test whitespace-only input
        app.set_input("   \n\t   ".to_string());
        let result = app.simulate_send();
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Empty message");
    }
    
    #[tokio::test]
    async fn test_japanese_input_handling() {
        let mut app = MockUDPNotifyApp::new();
        
        let japanese_input = "こんにちは\n日本語のテスト\n改行も含みます";
        app.set_input(japanese_input.to_string());
        
        let sent_message = app.simulate_send().unwrap();
        assert_eq!(sent_message, japanese_input);
    }
    
    #[tokio::test]
    async fn test_message_ordering_in_history() {
        let app = MockUDPNotifyApp::new();
        
        let msg1 = Message::new("user1".to_string(), "First message".to_string());
        let msg2 = Message::new("user2".to_string(), "Second message".to_string());
        let msg3 = Message::new("user3".to_string(), "Third message".to_string());
        
        app.add_message(msg1.clone());
        app.add_message(msg2.clone());
        app.add_message(msg3.clone());
        
        let messages = app.messages.lock().unwrap();
        
        // Messages should be in reverse order (newest first)
        assert_eq!(messages[0].content, "Third message");
        assert_eq!(messages[1].content, "Second message");
        assert_eq!(messages[2].content, "First message");
    }
    
    #[tokio::test]
    async fn test_input_state_management() {
        let mut app = MockUDPNotifyApp::new();
        
        // Test setting input
        app.set_input("Test message".to_string());
        assert_eq!(app.input, "Test message");
        
        // Test sending clears input
        let sent = app.simulate_send().unwrap();
        assert_eq!(sent, "Test message");
        assert_eq!(app.input, "");
        
        // Test setting new input after send
        app.set_input("Another message".to_string());
        assert_eq!(app.input, "Another message");
    }
}