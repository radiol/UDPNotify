mod message;
mod network;
mod popup;

use eframe::egui;
use message::Message;
use network::{MulticastReceiver, MulticastSender};
use popup::{PopupManager};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

struct UDPNotifyApp {
    input: String,
    messages: Arc<Mutex<VecDeque<Message>>>,
    _sender: Option<Arc<MulticastSender>>,
    message_tx: Option<mpsc::UnboundedSender<String>>,
    popup_manager: PopupManager,
    hostname: String,
    last_message_count: usize,
}

impl Default for UDPNotifyApp {
    fn default() -> Self {
        Self::new()
    }
}

impl UDPNotifyApp {
    fn new() -> Self {
        let messages = Arc::new(Mutex::new(VecDeque::with_capacity(100)));
        let (message_tx, mut message_rx) = mpsc::unbounded_channel::<String>();
        let messages_clone = Arc::clone(&messages);
        let hostname = gethostname::gethostname().to_string_lossy().to_string();
        let popup_manager = PopupManager::new(5, Duration::from_secs(10));

        // Start network components in background
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                if let Ok(sender) = MulticastSender::new().await
                    && let Ok(mut receiver) = MulticastReceiver::new().await
                {
                    let sender = Arc::new(sender);
                    let hostname = gethostname::gethostname().to_string_lossy().to_string();

                    // Spawn receiver task
                    let messages_for_receiver = Arc::clone(&messages_clone);
                    let hostname_clone = hostname.clone();
                    tokio::spawn(async move {
                        loop {
                            if let Ok(Some(msg)) = receiver.receive_message().await {
                                // Don't show our own messages and filter out invalid messages
                                if msg.sender != hostname_clone && !msg.content.trim().is_empty() {
                                    let mut msgs = messages_for_receiver.lock().unwrap();
                                    if msgs.len() >= 100 {
                                        msgs.pop_back();
                                    }
                                    msgs.push_front(msg);
                                }
                            }
                            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                        }
                    });

                    // Handle outgoing messages
                    while let Some(content) = message_rx.recv().await {
                        let msg = Message::new(hostname.clone(), content);

                        // Add to our own history
                        {
                            let mut msgs = messages_clone.lock().unwrap();
                            if msgs.len() >= 100 {
                                msgs.pop_back();
                            }
                            msgs.push_front(msg.clone());
                        }

                        // Send with burst for reliability
                        if let Err(e) = sender.send_burst(&msg, 3).await {
                            eprintln!("Failed to send message: {}", e);
                        }
                    }
                }
            });
        });

        Self {
            input: String::new(),
            messages,
            _sender: None,
            message_tx: Some(message_tx),
            popup_manager,
            hostname,
            last_message_count: 0,
        }
    }
}

impl UDPNotifyApp {
    fn check_for_new_messages(&mut self) {
        let messages = self.messages.lock().unwrap();
        let current_count = messages.len();
        
        if current_count > self.last_message_count {
            // Check for new messages (they are added to the front)
            let new_message_count = current_count - self.last_message_count;
            for i in 0..new_message_count.min(messages.len()) {
                if let Some(message) = messages.get(i) {
                    // Only show popups for messages from other users
                    if message.sender != self.hostname && !message.content.trim().is_empty() {
                        self.popup_manager.add_notification(message.clone());
                    }
                }
            }
            self.last_message_count = current_count;
        }
    }

    fn render_popups(&mut self, ctx: &egui::Context) {
        let notifications = self.popup_manager.get_notifications().clone();
        let window_rect = ctx.screen_rect();
        let mut ids_to_remove = Vec::new();
        
        for (index, notification) in notifications.iter().enumerate() {
            let popup_id = format!("popup_{}", notification.id);
            let popup_width = 300.0;
            let popup_height = 80.0;
            let margin = 10.0;
            
            // Position popups in the top-right corner, stacked vertically
            let x = window_rect.right() - popup_width - margin;
            let y = margin + (index as f32) * (popup_height + margin);
            
            let popup_pos = egui::Pos2::new(x, y);
            
            // Create a window for each popup with semi-transparent background
            let mut should_remove = false;
            egui::Window::new(&popup_id)
                .id(egui::Id::new(&popup_id))
                .title_bar(false)
                .resizable(false)
                .fixed_pos(popup_pos)
                .fixed_size(egui::Vec2::new(popup_width, popup_height))
                .show(ctx, |ui| {
                    // Semi-transparent background
                    ui.painter().rect_filled(
                        ui.available_rect_before_wrap(),
                        egui::Rounding::same(8.0),
                        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 180)
                    );
                    
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(&notification.message.sender)
                                    .strong()
                                    .color(egui::Color32::WHITE)
                            );
                            ui.label(
                                egui::RichText::new(&notification.message.content)
                                    .color(egui::Color32::LIGHT_GRAY)
                            );
                        });
                        
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                            if ui.small_button("✕").clicked() {
                                should_remove = true;
                            }
                        });
                    });
                });
            
            if should_remove {
                ids_to_remove.push(notification.id.clone());
            }
        }
        
        // Remove popups that were closed
        for id in ids_to_remove {
            self.popup_manager.remove_notification(&id);
        }
    }
}

impl eframe::App for UDPNotifyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check for new messages and add to popups
        self.check_for_new_messages();
        
        // Render popups first (overlay on top)
        self.render_popups(ctx);
        
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("UDPNotify - LAN Chat");
            ui.separator();

            // Message input area - fixed height for consistency
            ui.vertical(|ui| {
                ui.label("Message (Ctrl+Enter to send):");

                // Calculate dynamic height for input area based on window size
                let window_height = ui.ctx().screen_rect().height();
                let input_height = (window_height * 0.15).clamp(60.0, 120.0); // 15% of window height, between 60-120px

                let response = ui.add_sized(
                    [ui.available_width(), input_height],
                    egui::TextEdit::multiline(&mut self.input)
                        .hint_text("Type your message here..."),
                );

                ui.horizontal(|ui| {
                    if ui.button("Send").clicked() && !self.input.trim().is_empty() {
                        if let Some(tx) = &self.message_tx {
                            let _ = tx.send(self.input.clone());
                        }
                        self.input.clear();
                    }

                    ui.label("Press Ctrl+Enter to send, Enter for new line");
                });

                // Handle Ctrl+Enter for sending
                if response.has_focus()
                    && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter))
                    && !self.input.trim().is_empty()
                {
                    if let Some(tx) = &self.message_tx {
                        let _ = tx.send(self.input.clone());
                    }
                    self.input.clear();
                }
            });

            ui.separator();

            // Message history
            ui.label("Message History:");

            // Calculate available height for message history
            let available_height = ui.available_height();
            let history_height = (available_height - 20.0).max(100.0); // Reserve some space and ensure minimum height

            egui::ScrollArea::vertical()
                .max_height(history_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let messages = self.messages.lock().unwrap();
                    for message in messages.iter() {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(format!(
                                    "[{}]",
                                    message.local_timestamp().format("%H:%M:%S")
                                ));
                                ui.strong(&message.sender);
                            });

                            // Display message content with proper line breaks
                            ui.add_space(4.0);
                            ui.label(&message.content);
                        });
                        ui.add_space(4.0);
                    }

                    if messages.is_empty() {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                "No messages yet...\nStart typing and press Ctrl+Enter to send!",
                            );
                        });
                    }
                });
        });

        // Request repaint to keep UI responsive
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn main() -> Result<(), eframe::Error> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() > 1 && args[1] == "--cli" {
        return run_cli_mode();
    }

    println!("UDPNotify starting...");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([700.0, 600.0]) // Larger default size
            .with_min_inner_size([500.0, 400.0]) // Larger minimum size
            .with_title("UDPNotify - LAN Chat")
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "UDPNotify",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(UDPNotifyApp::new()))
        }),
    )
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Load UDEV Gothic font for Japanese text support
    let font_data = include_bytes!("../assets/fonts/UDEVGothic-Regular.ttf");
    fonts.font_data.insert(
        "udev_gothic".to_owned(),
        egui::FontData::from_static(font_data).into(),
    );

    // Set UDEV Gothic as the preferred font for both proportional and monospace
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "udev_gothic".to_owned());

    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "udev_gothic".to_owned());

    ctx.set_fonts(fonts);
}

fn run_cli_mode() -> Result<(), eframe::Error> {
    println!("Running in CLI mode for testing...");

    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let messages = Arc::new(Mutex::new(VecDeque::with_capacity(100)));
        let (message_tx, mut message_rx) = mpsc::unbounded_channel::<String>();
        let messages_clone = Arc::clone(&messages);

        println!("Initializing network components...");
        if let Ok(sender) = MulticastSender::new().await {
            println!("MulticastSender initialized successfully");
            if let Ok(mut receiver) = MulticastReceiver::new().await {
                println!("MulticastReceiver initialized successfully");
                let sender = Arc::new(sender);
                let hostname = gethostname::gethostname().to_string_lossy().to_string();
                println!("Instance ID: {}", hostname);

                // Spawn receiver task
                let messages_for_receiver = Arc::clone(&messages_clone);
                let hostname_clone = hostname.clone();
                tokio::spawn(async move {
                    loop {
                        if let Ok(Some(msg)) = receiver.receive_message().await {
                            println!("Received message from {}: {}", msg.sender, msg.content);
                            // Don't show our own messages and filter out invalid messages
                            if msg.sender != hostname_clone && !msg.content.trim().is_empty() {
                                println!("Adding message from {} to history", msg.sender);
                                let mut msgs = messages_for_receiver.lock().unwrap();
                                if msgs.len() >= 100 {
                                    msgs.pop_back();
                                }
                                msgs.push_front(msg);
                            } else {
                                println!("Ignoring message from {} (own or invalid)", msg.sender);
                            }
                        }
                        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
                    }
                });

                // Simple CLI interface
                println!(
                    "CLI mode ready. Type messages and press Enter to send. Type 'quit' to exit."
                );
                println!("Current instance: {}", hostname);

                // Handle outgoing messages
                tokio::spawn(async move {
                    while let Some(content) = message_rx.recv().await {
                        let msg = Message::new(hostname.clone(), content);
                        println!("Sending message from {}: {}", msg.sender, msg.content);

                        // Send with burst for reliability
                        if let Err(e) = sender.send_burst(&msg, 3).await {
                            eprintln!("Failed to send message: {}", e);
                        } else {
                            println!("Message sent successfully");
                        }
                    }
                });

                // Read input from stdin
                loop {
                    let mut input = String::new();
                    if std::io::stdin().read_line(&mut input).is_ok() {
                        let input = input.trim();
                        if input == "quit" {
                            break;
                        }
                        if !input.is_empty() {
                            let _ = message_tx.send(input.to_string());
                        }

                        // Show current message history
                        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                        let msgs = messages.lock().unwrap();
                        println!("Current message history ({} messages):", msgs.len());
                        for (i, msg) in msgs.iter().enumerate() {
                            println!(
                                "  {}: [{}] {}: {}",
                                i + 1,
                                msg.local_timestamp().format("%H:%M:%S"),
                                msg.sender,
                                msg.content
                            );
                        }
                        println!();
                    }
                }
            } else {
                eprintln!("Failed to initialize MulticastReceiver");
            }
        } else {
            eprintln!("Failed to initialize MulticastSender");
        }
    });

    Ok(())
}
