use std::time::{Duration, Instant};
use crate::message::Message;

#[derive(Debug, Clone)]
#[allow(dead_code)] // Will be used in UI integration
pub struct PopupNotification {
    pub message: Message,
    pub created_at: Instant,
    pub duration: Duration,
    pub id: String,
}

impl PopupNotification {
    #[allow(dead_code)] // Will be used in UI integration
    pub fn new(message: Message, duration: Duration) -> Self {
        let id = message.id.clone();
        Self {
            message,
            created_at: Instant::now(),
            duration,
            id,
        }
    }

    #[allow(dead_code)] // Will be used in UI integration
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() >= self.duration
    }

    #[allow(dead_code)] // Will be used in UI integration
    pub fn remaining_time(&self) -> Duration {
        self.duration.saturating_sub(self.created_at.elapsed())
    }
}

#[allow(dead_code)] // Will be used in UI integration
pub struct PopupManager {
    notifications: Vec<PopupNotification>,
    max_popups: usize,
    default_duration: Duration,
}

impl PopupManager {
    #[allow(dead_code)] // Will be used in UI integration
    pub fn new(max_popups: usize, default_duration: Duration) -> Self {
        Self {
            notifications: Vec::new(),
            max_popups,
            default_duration,
        }
    }

    #[allow(dead_code)] // Will be used in UI integration
    pub fn add_notification(&mut self, message: Message) {
        let popup = PopupNotification::new(message, self.default_duration);
        
        // Remove expired notifications first
        self.cleanup_expired();
        
        // Add new notification at the beginning (top of the list)
        self.notifications.insert(0, popup);
        
        // Ensure we don't exceed max_popups
        if self.notifications.len() > self.max_popups {
            self.notifications.truncate(self.max_popups);
        }
    }

    #[allow(dead_code)] // Will be used in UI integration
    pub fn remove_notification(&mut self, id: &str) -> bool {
        if let Some(pos) = self.notifications.iter().position(|n| n.id == id) {
            self.notifications.remove(pos);
            true
        } else {
            false
        }
    }

    #[allow(dead_code)] // Will be used in UI integration
    pub fn cleanup_expired(&mut self) {
        self.notifications.retain(|n| !n.is_expired());
    }

    #[allow(dead_code)] // Will be used in UI integration
    pub fn get_notifications(&mut self) -> &Vec<PopupNotification> {
        self.cleanup_expired();
        &self.notifications
    }

    #[allow(dead_code)] // Will be used in UI integration
    pub fn count(&self) -> usize {
        self.notifications.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::Message;
    use std::thread;

    #[test]
    fn test_popup_notification_creation() {
        let message = Message::new("test-user".to_string(), "Test message".to_string());
        let duration = Duration::from_secs(5);
        let popup = PopupNotification::new(message.clone(), duration);

        assert_eq!(popup.message.content, "Test message");
        assert_eq!(popup.message.sender, "test-user");
        assert_eq!(popup.id, message.id);
        assert_eq!(popup.duration, duration);
        assert!(!popup.is_expired());
    }

    #[test]
    fn test_popup_notification_expiry() {
        let message = Message::new("test-user".to_string(), "Test message".to_string());
        let duration = Duration::from_millis(10);
        let popup = PopupNotification::new(message, duration);

        assert!(!popup.is_expired());
        
        thread::sleep(Duration::from_millis(20));
        assert!(popup.is_expired());
    }

    #[test]
    fn test_popup_notification_remaining_time() {
        let message = Message::new("test-user".to_string(), "Test message".to_string());
        let duration = Duration::from_millis(100);
        let popup = PopupNotification::new(message, duration);

        let remaining = popup.remaining_time();
        assert!(remaining <= duration);
        assert!(remaining > Duration::from_millis(50));
    }

    #[test]
    fn test_popup_manager_creation() {
        let manager = PopupManager::new(5, Duration::from_secs(10));
        
        assert_eq!(manager.max_popups, 5);
        assert_eq!(manager.default_duration, Duration::from_secs(10));
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_popup_manager_add_notification() {
        let mut manager = PopupManager::new(5, Duration::from_secs(10));
        let message = Message::new("test-user".to_string(), "Test message".to_string());
        
        manager.add_notification(message);
        
        assert_eq!(manager.count(), 1);
        let notifications = manager.get_notifications();
        assert_eq!(notifications[0].message.content, "Test message");
    }

    #[test]
    fn test_popup_manager_max_popups_limit() {
        let mut manager = PopupManager::new(3, Duration::from_secs(10));
        
        // Add 5 notifications (more than max)
        for i in 1..=5 {
            let message = Message::new("user".to_string(), format!("Message {}", i));
            manager.add_notification(message);
        }
        
        // Should only keep 3 notifications (the most recent ones)
        assert_eq!(manager.count(), 3);
        let notifications = manager.get_notifications();
        assert_eq!(notifications[0].message.content, "Message 5");
        assert_eq!(notifications[1].message.content, "Message 4");
        assert_eq!(notifications[2].message.content, "Message 3");
    }

    #[test]
    fn test_popup_manager_remove_notification() {
        let mut manager = PopupManager::new(5, Duration::from_secs(10));
        let message = Message::new("test-user".to_string(), "Test message".to_string());
        let message_id = message.id.clone();
        
        manager.add_notification(message);
        assert_eq!(manager.count(), 1);
        
        let removed = manager.remove_notification(&message_id);
        assert!(removed);
        assert_eq!(manager.count(), 0);
        
        // Try to remove non-existent notification
        let not_removed = manager.remove_notification("non-existent-id");
        assert!(!not_removed);
    }

    #[test]
    fn test_popup_manager_cleanup_expired() {
        let mut manager = PopupManager::new(5, Duration::from_millis(10));
        
        // Add notification that will expire soon
        let message1 = Message::new("user1".to_string(), "Message 1".to_string());
        manager.add_notification(message1);
        
        thread::sleep(Duration::from_millis(20));
        
        // Add another notification
        let message2 = Message::new("user2".to_string(), "Message 2".to_string());
        manager.add_notification(message2);
        
        // After cleanup, only the second message should remain
        manager.cleanup_expired();
        assert_eq!(manager.count(), 1);
        let notifications = manager.get_notifications();
        assert_eq!(notifications[0].message.content, "Message 2");
    }

    #[test]
    fn test_popup_manager_auto_cleanup_on_get() {
        let mut manager = PopupManager::new(5, Duration::from_millis(10));
        
        let message = Message::new("test-user".to_string(), "Test message".to_string());
        manager.add_notification(message);
        
        // Wait for expiry
        thread::sleep(Duration::from_millis(20));
        
        // get_notifications should automatically cleanup
        let notifications = manager.get_notifications();
        assert_eq!(notifications.len(), 0);
        assert_eq!(manager.count(), 0);
    }
}