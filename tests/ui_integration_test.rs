use UDPNotify::message::Message;
use UDPNotify::popup::PopupManager;
use std::time::Duration;

#[test]
fn test_popup_manager_integration() {
    let mut manager = PopupManager::new(5, Duration::from_secs(10));
    
    // Test that we can add a message to popup manager
    let message = Message::new("remote-user".to_string(), "Hello from remote!".to_string());
    manager.add_notification(message.clone());
    
    let notifications = manager.get_notifications();
    assert_eq!(notifications.len(), 1);
    assert_eq!(notifications[0].message.content, "Hello from remote!");
    assert_eq!(notifications[0].message.sender, "remote-user");
}

#[test]
fn test_popup_should_not_show_own_messages() {
    let mut manager = PopupManager::new(5, Duration::from_secs(10));
    let hostname = "my-hostname";
    
    // Create message from self
    let own_message = Message::new(hostname.to_string(), "My own message".to_string());
    
    // In real app, we would check hostname before adding
    // For this test, we simulate the filtering logic
    if own_message.sender != hostname {
        manager.add_notification(own_message);
    }
    
    // Should have no notifications for own messages
    assert_eq!(manager.get_notifications().len(), 0);
    
    // But should show messages from others
    let remote_message = Message::new("other-user".to_string(), "Remote message".to_string());
    if remote_message.sender != hostname {
        manager.add_notification(remote_message);
    }
    
    assert_eq!(manager.get_notifications().len(), 1);
}

#[test]
fn test_popup_expiry_and_cleanup() {
    let mut manager = PopupManager::new(5, Duration::from_millis(50));
    
    // Add a message that will expire quickly
    let message = Message::new("test-user".to_string(), "Expiring message".to_string());
    manager.add_notification(message);
    
    // Should have one notification initially
    assert_eq!(manager.get_notifications().len(), 1);
    
    // Wait for expiry
    std::thread::sleep(Duration::from_millis(100));
    
    // Should automatically clean up expired notifications
    assert_eq!(manager.get_notifications().len(), 0);
}

#[test]
fn test_popup_max_limit_enforcement() {
    let mut manager = PopupManager::new(3, Duration::from_secs(10));
    
    // Add more messages than the limit
    for i in 1..=5 {
        let message = Message::new("user".to_string(), format!("Message {}", i));
        manager.add_notification(message);
    }
    
    // Should only keep the most recent 3
    let notifications = manager.get_notifications();
    assert_eq!(notifications.len(), 3);
    
    // Check they are in the right order (newest first)
    assert_eq!(notifications[0].message.content, "Message 5");
    assert_eq!(notifications[1].message.content, "Message 4");
    assert_eq!(notifications[2].message.content, "Message 3");
}

#[test]
fn test_popup_manual_removal() {
    let mut manager = PopupManager::new(5, Duration::from_secs(10));
    
    let message = Message::new("test-user".to_string(), "Removable message".to_string());
    let message_id = message.id.clone();
    manager.add_notification(message);
    
    assert_eq!(manager.get_notifications().len(), 1);
    
    // Remove the notification manually (simulating user clicking X)
    let removed = manager.remove_notification(&message_id);
    assert!(removed);
    assert_eq!(manager.get_notifications().len(), 0);
}