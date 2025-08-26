use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub sender: String,
    pub timestamp: DateTime<Utc>, // Store as UTC for network transmission
    pub content: String,
    pub message_type: MessageType,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageType {
    Notification,
}

impl Message {
    pub fn new(sender: String, content: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            sender,
            timestamp: Utc::now(),
            content,
            message_type: MessageType::Notification,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Get timestamp in local timezone for display
    pub fn local_timestamp(&self) -> DateTime<Local> {
        self.timestamp.with_timezone(&Local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn test_message_creation() {
        let msg = Message::new("test-user".to_string(), "Hello World".to_string());
        
        assert!(!msg.id.is_empty());
        assert_eq!(msg.sender, "test-user");
        assert_eq!(msg.content, "Hello World");
        assert_eq!(msg.message_type, MessageType::Notification);
    }

    #[test]
    fn test_unique_message_ids() {
        let msg1 = Message::new("user1".to_string(), "message1".to_string());
        let msg2 = Message::new("user1".to_string(), "message1".to_string());
        
        assert_ne!(msg1.id, msg2.id);
    }

    #[test]
    fn test_message_serialization() {
        let msg = Message::new("test-user".to_string(), "Hello World".to_string());
        let json = msg.to_json().unwrap();
        let deserialized = Message::from_json(&json).unwrap();
        
        assert_eq!(msg, deserialized);
    }

    #[test]
    fn test_local_timestamp_conversion() {
        // Create a message with a known UTC timestamp
        let utc_time = Utc.with_ymd_and_hms(2025, 1, 26, 10, 30, 0).unwrap();
        let msg = Message {
            id: "test-id".to_string(),
            sender: "test-user".to_string(),
            timestamp: utc_time,
            content: "Test message".to_string(),
            message_type: MessageType::Notification,
        };
        
        // Get local timestamp
        let local_time = msg.local_timestamp();
        
        // Verify that the local time is the same moment in time as UTC
        assert_eq!(local_time.timestamp(), utc_time.timestamp());
        assert_eq!(local_time.timestamp_millis(), utc_time.timestamp_millis());
    }

    #[test]
    fn test_multiline_message_content() {
        let multiline_content = "Line 1\nLine 2\nLine 3";
        let msg = Message::new("test-user".to_string(), multiline_content.to_string());
        
        assert_eq!(msg.content, multiline_content);
        assert!(msg.content.contains('\n'));
        
        // Test serialization/deserialization preserves line breaks
        let json = msg.to_json().unwrap();
        let deserialized = Message::from_json(&json).unwrap();
        assert_eq!(deserialized.content, multiline_content);
    }

    #[test]
    fn test_empty_and_whitespace_content() {
        let empty_msg = Message::new("user".to_string(), "".to_string());
        assert_eq!(empty_msg.content, "");
        
        let whitespace_msg = Message::new("user".to_string(), "   \n\t   ".to_string());
        assert_eq!(whitespace_msg.content, "   \n\t   ");
        assert!(whitespace_msg.content.trim().is_empty());
    }

    #[test]
    fn test_japanese_content() {
        let japanese_content = "こんにちは\n日本語のテスト\n改行も含みます";
        let msg = Message::new("テストユーザー".to_string(), japanese_content.to_string());
        
        assert_eq!(msg.content, japanese_content);
        assert_eq!(msg.sender, "テストユーザー");
        
        // Test serialization works with Japanese text
        let json = msg.to_json().unwrap();
        let deserialized = Message::from_json(&json).unwrap();
        assert_eq!(deserialized.content, japanese_content);
        assert_eq!(deserialized.sender, "テストユーザー");
    }

    #[test]
    fn test_timestamp_ordering() {
        let msg1 = Message::new("user1".to_string(), "First message".to_string());
        std::thread::sleep(std::time::Duration::from_millis(10));
        let msg2 = Message::new("user2".to_string(), "Second message".to_string());
        
        // Second message should have a later timestamp
        assert!(msg2.timestamp > msg1.timestamp);
        assert!(msg2.local_timestamp() > msg1.local_timestamp());
    }
}